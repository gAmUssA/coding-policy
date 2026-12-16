//! `team check`: real `bash -c` commands in the developer's real worktree.
//! Signals go to a separate `rexlead` process, never to the
//! test process.

mod gate_support;
mod support;

use gate_support::{Round, git, quote, s, script, sh};
use rexlead::json::Value;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use support::{at, code, message};

struct Checked {
    round: Round,
    worktree: PathBuf,
    tip: String,
}

impl Checked {
    fn new(name: &str) -> Checked {
        let round = Round::new(name);
        let (worktree, tip) = round.committed();
        Checked {
            round,
            worktree,
            tip,
        }
    }

    fn check_as(
        &self,
        role: &str,
        sha: &str,
        commands: &[&str],
        timeout: Option<&str>,
    ) -> (u8, Value, Value, String) {
        let mut argv = vec!["check", "--task", "t1", "--role", role, "--candidate", sha];
        for command in commands {
            argv.extend(["--run", command]);
        }
        if let Some(timeout) = timeout {
            argv.extend(["--timeout", timeout]);
        }
        self.round.cli(&argv)
    }

    fn check(&self, commands: &[&str]) -> (u8, Value, Value, String) {
        self.check_as("dev", &self.tip, commands, None)
    }

    fn recorded(&self) -> Value {
        at(&self.round.state(), &["workers", "dev", "check"]).clone()
    }

    fn recorded_verdict(&self) -> String {
        s(&self.round.state(), &["workers", "dev", "check", "verdict"]).to_string()
    }

    fn rev(&self, rev: &str) -> String {
        git(&self.worktree, &["rev-parse", rev])
    }

    fn marker(&self) -> PathBuf {
        self.round.root().join("ran")
    }

    /// Refused with `expected` before any run: nothing ran, nothing recorded.
    fn refused_as(&self, expected: &str, role: &str, sha: &str) {
        let marker = self.marker();
        let touch = format!("touch {}", quote(&marker.display().to_string()));
        let (exit, out, err, _) = self.check_as(role, sha, &[&touch], None);
        assert_eq!((exit, code(&err)), (1, expected), "{err:?}");
        assert_eq!(out, Value::Null);
        assert!(!marker.exists());
        assert!(self.recorded().is_null());
    }

    fn refused(&self, expected: &str) {
        self.refused_as(expected, "dev", &self.tip.clone());
    }

    /// The candidate passes and the pass is recorded.
    fn accepted(&self) {
        let out = self.check(&["grep -q 'x = 2' lib.py"]).1;
        assert_eq!(
            (s(&out, &["verdict"]), self.recorded_verdict().as_str()),
            ("pass", "pass"),
            "{out:?}"
        );
    }

    /// One run classified `invalid` with `reason` in its reason, and recorded so.
    fn invalid(&self, command: &str, reason: &str, timeout: Option<&str>) -> Value {
        let (exit, out, err, _) = self.check_as("dev", &self.tip.clone(), &[command], timeout);
        assert_eq!((exit, s(&out, &["verdict"])), (0, "invalid"), "{err:?}");
        let run = at(&out, &["runs", "0"]).clone();
        assert_eq!(s(&run, &["verdict"]), "invalid");
        assert!(s(&run, &["reason"]).contains(reason), "{run:?}");
        assert_eq!(self.recorded_verdict(), "invalid");
        run
    }

    /// One run classified `fail` with exit `expected`, and recorded so.
    fn failed(&self, command: &str, expected: i64) -> Value {
        let (exit, out, err, _) = self.check(&[command]);
        assert_eq!((exit, s(&out, &["verdict"])), (0, "fail"), "{err:?}");
        let run = at(&out, &["runs", "0"]).clone();
        let reason = format!("exit {expected}");
        assert_eq!(
            (
                at(&run, &["exit"]),
                s(&run, &["verdict"]),
                s(&run, &["reason"])
            ),
            (&Value::int(expected), "fail", reason.as_str())
        );
        assert_eq!(self.recorded_verdict(), "fail");
        run
    }

    fn hide_untracked(&self) {
        git(
            &self.worktree,
            &["config", "--local", "status.showUntrackedFiles", "no"],
        );
    }

    fn plain_status(&self) -> String {
        git(&self.worktree, &["status", "--porcelain"])
    }

    fn old_status(&self) -> String {
        git(
            &self.worktree,
            &[
                "status",
                "--porcelain",
                "--untracked-files=all",
                "--ignore-submodules=none",
            ],
        )
    }
}

fn running(pid: i32) -> bool {
    let done = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps");
    done.status.success()
        && !String::from_utf8_lossy(&done.stdout)
            .trim()
            .starts_with('Z')
}

fn gone_within(pids: &[i32], limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while pids.iter().any(|&p| running(p)) {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

/// test_team.py CheckTest.test_a_passing_run_keeps_no_output_and_records_the_check
#[test]
fn test_a_passing_run_keeps_no_output_and_records_the_check() {
    let c = Checked::new("pass");
    let (exit, out, err, stderr) = c.check(&[
        "grep -q 'x = 2' lib.py && printf 'out-%s\\n' line && printf 'err-%s\\n' line >&2",
    ]);
    assert_eq!(
        (exit, s(&out, &["candidate"]), s(&out, &["verdict"])),
        (0, c.tip.as_str(), "pass"),
        "{err:?}"
    );
    let run = at(&out, &["runs", "0"]);
    assert_eq!(
        (
            at(run, &["exit"]),
            s(run, &["verdict"]),
            s(run, &["reason"])
        ),
        (&Value::int(0), "pass", "exit 0")
    );
    assert!(at(run, &["log"]).is_null());
    assert!(!rexlead::json::dumps(&out).contains("out-line") && !stderr.contains("out-line"));
    for entry in walk(&c.round.home()) {
        assert!(
            !fs::read(&entry)
                .unwrap_or_default()
                .windows(8)
                .any(|w| w == b"out-line"),
            "{}",
            entry.display()
        );
    }
    assert!(!c.round.home().join("t1").join("checks").exists());
    let recorded = support::j(&format!(
        r#"{{"candidate": "{}", "verdict": "pass", "checked_at": "2026-11-07T12:00:00+00:00"}}"#,
        c.tip
    ));
    assert_eq!(c.recorded(), recorded);
    assert_eq!(s(&out, &["tab_label"]), "dev · claude · checks pass");
}

fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// test_team.py CheckTest.test_the_command_reads_no_stdin
#[test]
fn test_the_command_reads_no_stdin() {
    let c = Checked::new("stdin");
    let out = c.check(&["read -r line"]).1;
    assert_eq!(
        (s(&out, &["verdict"]), at(&out, &["runs", "0", "exit"])),
        ("fail", &Value::int(1))
    );
}

/// test_team.py CheckTest.test_exit_1_is_a_fail_and_every_command_runs
#[test]
fn test_exit_1_is_a_fail_and_every_command_runs() {
    let c = Checked::new("exit1");
    let (exit, out, _, _) = c.check(&["echo broken; exit 1", "true"]);
    let verdicts: Vec<&str> = (0..2)
        .map(|i| s(&out, &["runs", &i.to_string(), "verdict"]))
        .collect();
    assert_eq!(
        (exit, s(&out, &["verdict"]), verdicts),
        (0, "fail", vec!["fail", "pass"])
    );
    assert_eq!(s(&out, &["runs", "0", "reason"]), "exit 1");
    assert_eq!(c.recorded_verdict(), "fail");
}

#[test]
fn fail_fast_stops_at_the_first_non_pass_and_records_the_verdict() {
    let c = Checked::new("fail-fast");
    let touch = format!("touch {}", quote(&c.marker().display().to_string()));
    for (first, expected) in [
        ("false", "fail"),
        ("kill -TERM $$", "invalid"),
        ("true", "pass"),
    ] {
        let (exit, out, err, _) = c.round.cli(&[
            "check",
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            &c.tip,
            "--fail-fast",
            "--run",
            first,
            "--run",
            &touch,
        ]);
        assert_eq!(exit, 0, "{err:?}");
        assert_eq!(s(&out, &["verdict"]), expected);
        assert_eq!(c.recorded_verdict(), expected);
        assert_eq!(c.marker().exists(), expected == "pass");
        let Value::Array(runs) = at(&out, &["runs"]) else {
            panic!("missing runs")
        };
        assert_eq!(runs.len(), if expected == "pass" { 2 } else { 1 });
    }
}

/// test_team.py CheckTest.test_exit_2_is_a_fail
#[test]
fn test_exit_2_is_a_fail() {
    Checked::new("exit2").failed("exit 2", 2);
}

/// test_team.py CheckTest.test_a_runners_own_failure_exit_is_a_fail
#[test]
fn test_a_runners_own_failure_exit_is_a_fail() {
    Checked::new("exit101").failed("exit 101", 101);
}

/// test_team.py CheckTest.test_a_command_not_found_is_a_fail
#[test]
fn test_a_command_not_found_is_a_fail() {
    Checked::new("not-found").failed("no-such-check-command-xyz", 127);
}

/// test_team.py CheckTest.test_a_command_that_cannot_execute_is_a_fail
#[test]
fn test_a_command_that_cannot_execute_is_a_fail() {
    Checked::new("cannot-exec").failed("/dev/null", 126);
}

fn ran_then_exited(code: i64) {
    let c = Checked::new(&format!("ran-{code}"));
    let marker = c.round.root().join(format!("ran-{code}"));
    let run = c.failed(
        &format!(
            "touch {}; exit {code}",
            quote(&marker.display().to_string())
        ),
        code,
    );
    assert!(marker.exists());
    for claim in ["could not", "not found", "not executable", "never"] {
        assert!(!s(&run, &["reason"]).contains(claim));
    }
}

/// test_team.py CheckTest.test_a_command_that_ran_then_exited_126_is_a_fail_and_not_called_unrun
#[test]
fn test_a_command_that_ran_then_exited_126_is_a_fail_and_not_called_unrun() {
    ran_then_exited(126);
}

/// test_team.py CheckTest.test_a_command_that_ran_then_exited_127_is_a_fail_and_not_called_unrun
#[test]
fn test_a_command_that_ran_then_exited_127_is_a_fail_and_not_called_unrun() {
    ran_then_exited(127);
}

/// test_team.py CheckTest.test_a_file_left_under_hidden_untracked_files_is_still_invalid
#[test]
fn test_a_file_left_under_hidden_untracked_files_is_still_invalid() {
    let c = Checked::new("hidden-left");
    c.hide_untracked();
    let run = c.invalid("echo x > hidden.txt", "hidden.txt", None);
    assert!(s(&run, &["reason"]).contains("untracked"));
}

/// test_team.py CheckTest.test_a_command_killed_by_a_signal_is_invalid
#[test]
fn test_a_command_killed_by_a_signal_is_invalid() {
    let run = Checked::new("signal").invalid("kill -TERM $$", "SIGTERM", None);
    assert!(at(&run, &["exit"]).is_null());
}

/// The run deadline under test, and the upper bound on the check: four times the deadline plus fixed slack for the git reads.
const RUN_DEADLINE_SEC: u64 = 1;
const TIMEOUT_BOUND: Duration = Duration::from_secs(4 * RUN_DEADLINE_SEC + 10);

/// test_team.py CheckTest.test_a_command_past_its_timeout_is_killed_and_invalid
#[test]
fn test_a_command_past_its_timeout_is_killed_and_invalid() {
    let started = Instant::now();
    let deadline = RUN_DEADLINE_SEC.to_string();
    let run = Checked::new("timeout").invalid("sleep 30", "timed out after 1s", Some(&deadline));
    assert!(at(&run, &["exit"]).is_null());
    assert!(started.elapsed() < TIMEOUT_BOUND);
}

/// test_team.py CheckTest.test_a_command_that_commits_is_invalid
#[test]
fn test_a_command_that_commits_is_invalid() {
    let run = Checked::new("commits").invalid(
        "git -c user.email=t@t -c user.name=t -c commit.gpgsign=false commit -q --allow-empty -m sneak && exit 0",
        "moved HEAD",
        None,
    );
    assert_eq!(at(&run, &["exit"]), &Value::int(0));
}

/// test_team.py CheckTest.test_a_command_that_leaves_a_file_is_invalid
#[test]
fn test_a_command_that_leaves_a_file_is_invalid() {
    let run = Checked::new("leaves").invalid("echo x > left.txt", "untracked", None);
    assert!(s(&run, &["reason"]).contains("left.txt"));
}

/// test_team.py CheckTest.test_a_command_that_leaves_a_background_process_passes_and_it_is_killed
#[test]
fn test_a_command_that_leaves_a_background_process_passes_and_it_is_killed() {
    let c = Checked::new("background");
    let pidfile = c.round.root().join("background.pid");
    let marker = c.marker();
    let (exit, out, err, _) = c.check(&[
        &format!(
            "sleep 30 & echo $! > {}",
            quote(&pidfile.display().to_string())
        ),
        &format!("touch {}", quote(&marker.display().to_string())),
    ]);
    let pid: i32 = fs::read_to_string(&pidfile)
        .expect("pid")
        .trim()
        .parse()
        .expect("a pid");
    let gone = gone_within(&[pid], Duration::from_secs(5));
    if !gone {
        // SAFETY: kill has no memory preconditions; the pid is the test's own background sleep.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert_eq!((exit, s(&out, &["verdict"])), (0, "pass"), "{err:?}");
    let runs: Vec<(&Value, &str)> = (0..2)
        .map(|i| {
            (
                at(&out, &["runs", &i.to_string(), "exit"]),
                s(&out, &["runs", &i.to_string(), "verdict"]),
            )
        })
        .collect();
    assert_eq!(
        runs,
        vec![(&Value::int(0), "pass"), (&Value::int(0), "pass")]
    );
    assert!(marker.exists());
    assert!(gone, "the background process survived the check");
}

/// test_team.py CheckTest.test_a_command_that_waits_for_its_own_background_job_passes
#[test]
fn test_a_command_that_waits_for_its_own_background_job_passes() {
    let out = Checked::new("wait-job").check(&["sleep 0.2 & wait"]).1;
    assert_eq!(
        (s(&out, &["verdict"]), s(&out, &["runs", "0", "reason"])),
        ("pass", "exit 0")
    );
}

/// test_team.py CheckTest.test_invalid_outranks_fail_and_a_changed_worktree_stops_the_rest
#[test]
fn test_invalid_outranks_fail_and_a_changed_worktree_stops_the_rest() {
    let c = Checked::new("outranks");
    let marker = c.marker();
    let out = c
        .check(&[
            "exit 1",
            "touch stray.txt",
            &format!("touch {}", quote(&marker.display().to_string())),
        ])
        .1;
    let verdicts: Vec<&str> = (0..3)
        .map(|i| s(&out, &["runs", &i.to_string(), "verdict"]))
        .collect();
    assert_eq!(
        (s(&out, &["verdict"]), verdicts),
        ("invalid", vec!["fail", "invalid", "invalid"])
    );
    assert_eq!(
        (
            at(&out, &["runs", "2", "exit"]),
            s(&out, &["runs", "2", "reason"]),
            at(&out, &["runs", "2", "seconds"])
        ),
        (
            &Value::Null,
            "not run: an earlier run changed the worktree",
            &Value::Float(0.0)
        )
    );
    assert!(!marker.exists());
}

/// test_team.py CheckTest.test_a_candidate_that_is_not_the_branch_tip_is_refused
#[test]
fn test_a_candidate_that_is_not_the_branch_tip_is_refused() {
    let c = Checked::new("not-tip");
    for sha in [c.round.base.clone(), "not-a-sha".to_string()] {
        c.refused_as("check_mismatch", "dev", &sha);
    }
    assert_eq!(s(&c.check(&["true"]).1, &["verdict"]), "pass");
}

/// test_team.py CheckTest.test_a_worktree_whose_head_is_not_the_candidate_is_refused
#[test]
fn test_a_worktree_whose_head_is_not_the_candidate_is_refused() {
    let c = Checked::new("head-moved");
    git(&c.worktree, &["checkout", "-q", "--detach", "HEAD~1"]);
    c.refused("check_mismatch");
    git(&c.worktree, &["checkout", "-q", "team/t1-dev"]);
    assert_eq!(s(&c.check(&["true"]).1, &["candidate"]), c.tip);
}

/// test_team.py CheckTest.test_a_read_only_worker_is_refused
#[test]
fn test_a_read_only_worker_is_refused() {
    let c = Checked::new("read-only");
    c.round.reader("review", "codex", &c.tip);
    c.refused_as("check_mismatch", "review", &c.tip.clone());
}

/// test_team.py CheckTest.test_a_stray_file_under_hidden_untracked_files_is_refused_and_a_clean_tree_runs
#[test]
fn test_a_stray_file_under_hidden_untracked_files_is_refused_and_a_clean_tree_runs() {
    let c = Checked::new("stray-hidden");
    c.hide_untracked();
    fs::write(c.worktree.join("stray.txt"), "not in the candidate\n").expect("stray");
    c.refused("check_dirty");
    fs::remove_file(c.worktree.join("stray.txt")).expect("unlink");
    assert_eq!(s(&c.check(&["true"]).1, &["verdict"]), "pass");
    assert_eq!(c.recorded_verdict(), "pass");
}

fn source_repo(c: &Checked, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let source = c.round.root().join(name);
    fs::create_dir_all(&source).expect("source");
    git(&source, &["init", "-q", "-b", "main"]);
    for (file, text) in files {
        fs::write(source.join(file), text).expect("file");
    }
    git(&source, &["add", "-A"]);
    git(&source, &["commit", "-qm", name]);
    source
}

/// A candidate holding submodule `sub`, optionally ignored in `ignore`, optionally with a nested submodule.
fn with_submodule(name: &str, ignore: Option<&str>, nested: bool) -> Checked {
    let mut c = Checked::new(name);
    let source = source_repo(&c, "sub-source", &[("tracked.txt", "original\n")]);
    if nested {
        let inner = source_repo(&c, "nest-source", &[("n.txt", "nested\n")]);
        git(
            &source,
            &[
                "submodule",
                "add",
                "-q",
                &inner.display().to_string(),
                "nest",
            ],
        );
        git(&source, &["commit", "-qm", "nest"]);
    }
    git(
        &c.worktree,
        &[
            "submodule",
            "add",
            "-q",
            &source.display().to_string(),
            "sub",
        ],
    );
    if nested {
        git(
            &c.worktree,
            &["submodule", "update", "-q", "--init", "--recursive"],
        );
    }
    match ignore {
        Some(".gitmodules") => {
            git(
                &c.worktree,
                &["config", "-f", ".gitmodules", "submodule.sub.ignore", "all"],
            );
            git(&c.worktree, &["add", ".gitmodules"]);
        }
        Some("config") => {
            git(
                &c.worktree,
                &["config", "--local", "submodule.sub.ignore", "all"],
            );
        }
        _ => {}
    }
    git(&c.worktree, &["commit", "-qm", "add sub"]);
    c.tip = c.rev("HEAD");
    c
}

fn unsupported_submodule(c: &Checked) {
    c.refused("check_unsupported");
    let message = message(&c.check(&["true"]).2).to_string();
    assert!(message.contains("submodules at sub"), "{message}");
    assert!(message.contains(
        "the check does not support submodules — stop and report this to the operator for a decision"
    ));
}

/// test_team.py CheckTest.test_a_candidate_with_a_submodule_is_unsupported_and_one_without_passes
#[test]
fn test_a_candidate_with_a_submodule_is_unsupported_and_one_without_passes() {
    let mut c = with_submodule("sub", None, false);
    unsupported_submodule(&c);
    git(&c.worktree, &["rm", "-q", "-f", "sub"]);
    git(&c.worktree, &["rm", "-q", "-f", ".gitmodules"]);
    git(&c.worktree, &["commit", "-qm", "drop sub"]);
    c.tip = c.rev("HEAD");
    c.accepted();
}

/// test_team.py CheckTest.test_a_submodule_ignored_in_gitmodules_is_unsupported
#[test]
fn test_a_submodule_ignored_in_gitmodules_is_unsupported() {
    unsupported_submodule(&with_submodule(
        "sub-gitmodules",
        Some(".gitmodules"),
        false,
    ));
}

/// test_team.py CheckTest.test_a_submodule_ignored_in_repo_config_is_unsupported
#[test]
fn test_a_submodule_ignored_in_repo_config_is_unsupported() {
    unsupported_submodule(&with_submodule("sub-config", Some("config"), false));
}

/// test_team.py CheckTest.test_a_candidate_with_nested_submodules_is_unsupported
#[test]
fn test_a_candidate_with_nested_submodules_is_unsupported() {
    unsupported_submodule(&with_submodule("sub-nested", None, true));
}

/// test_team.py CheckTest.test_a_deinitialized_submodule_is_unsupported
#[test]
fn test_a_deinitialized_submodule_is_unsupported() {
    let c = with_submodule("sub-deinit", None, false);
    git(&c.worktree, &["submodule", "deinit", "-q", "-f", "sub"]);
    git(&c.worktree, &["update-index", "--skip-worktree", "sub"]);
    unsupported_submodule(&c);
}

/// test_team.py CheckTest.test_a_regular_file_at_the_submodule_path_is_unsupported
#[test]
fn test_a_regular_file_at_the_submodule_path_is_unsupported() {
    let c = with_submodule("sub-file", None, false);
    git(&c.worktree, &["submodule", "deinit", "-q", "-f", "sub"]);
    fs::remove_dir(c.worktree.join("sub")).expect("rmdir");
    fs::write(c.worktree.join("sub"), "replacement\n").expect("file");
    unsupported_submodule(&c);
}

/// test_team.py CheckTest.test_a_dangling_symlink_at_the_submodule_path_is_unsupported
#[test]
fn test_a_dangling_symlink_at_the_submodule_path_is_unsupported() {
    let c = with_submodule("sub-link", None, false);
    git(&c.worktree, &["submodule", "deinit", "-q", "-f", "sub"]);
    fs::remove_dir(c.worktree.join("sub")).expect("rmdir");
    std::os::unix::fs::symlink("missing-target", c.worktree.join("sub")).expect("link");
    unsupported_submodule(&c);
}

fn nested_repository_run_is_invalid(name: &str, command: &str) {
    let c = Checked::new(name);
    let source = source_repo(&c, "clone-source", &[("f.txt", "f\n")]);
    let command = command.replace("{source}", &quote(&source.display().to_string()));
    c.invalid(&command, "A nested/ (nested repository)", None);
}

/// test_team.py CheckTest.test_a_run_that_inits_a_nested_repository_is_invalid
#[test]
fn test_a_run_that_inits_a_nested_repository_is_invalid() {
    nested_repository_run_is_invalid("nested-init", "git init -q nested");
}

/// test_team.py CheckTest.test_a_run_that_clones_a_repository_into_the_worktree_is_invalid
#[test]
fn test_a_run_that_clones_a_repository_into_the_worktree_is_invalid() {
    nested_repository_run_is_invalid("nested-clone", "git clone -q {source} nested");
}

/// test_team.py CheckTest.test_a_nested_repository_before_the_run_is_refused_and_its_removal_passes
#[test]
fn test_a_nested_repository_before_the_run_is_refused_and_its_removal_passes() {
    let c = Checked::new("nested-before");
    git(&c.worktree, &["init", "-q", "nested"]);
    c.refused("check_dirty");
    assert!(message(&c.check(&["true"]).2).contains("A nested/ (nested repository)"));
    fs::remove_dir_all(c.worktree.join("nested")).expect("rm nested");
    c.accepted();
}

/// test_team.py CheckTest.test_an_fsmonitor_that_reports_nothing_changed_is_not_trusted
#[test]
fn test_an_fsmonitor_that_reports_nothing_changed_is_not_trusted() {
    let c = Checked::new("fsmonitor");
    let liar = c.round.root().join("fsmonitor-liar.sh");
    script(&liar, "#!/bin/sh\nprintf 'token\\0'\n");
    git(
        &c.worktree,
        &[
            "config",
            "--local",
            "core.fsmonitor",
            &liar.display().to_string(),
        ],
    );
    git(&c.worktree, &["update-index", "--fsmonitor"]);
    // A status refresh can skip its optional index write under contention.
    git(
        &c.worktree,
        &["update-index", "--fsmonitor-valid", "lib.py"],
    );
    fs::write(c.worktree.join("lib.py"), "x = 9\n").expect("rewrite");
    assert_eq!(
        c.old_status(),
        "",
        "the fsmonitor hook must hide the change"
    );
    c.refused("check_dirty");
    fs::write(c.worktree.join("lib.py"), "x = 2\n").expect("restore");
    assert_eq!(
        s(&c.check(&["grep -q 'x = 2' lib.py"]).1, &["verdict"]),
        "pass"
    );
}

/// test_team.py CheckTest.test_an_executable_bit_change_under_filemode_false_is_invalid
#[test]
fn test_an_executable_bit_change_under_filemode_false_is_invalid() {
    let c = Checked::new("filemode");
    git(
        &c.worktree,
        &["config", "--local", "core.fileMode", "false"],
    );
    assert_eq!(s(&c.check(&["test -f lib.py"]).1, &["verdict"]), "pass");
    let out = c.check(&["chmod +x lib.py"]).1;
    assert_eq!(
        c.old_status(),
        "",
        "core.fileMode=false must hide the mode change"
    );
    assert_eq!(
        (s(&out, &["verdict"]), c.recorded_verdict().as_str()),
        ("invalid", "invalid")
    );
}

/// A same-size rewrite of lib.py that puts back its primed mtime.
const REWRITE: &str = "printf 'x = 3\\n' > lib.py && touch -t 202001010000 lib.py";

fn primed(name: &str) -> Checked {
    let c = Checked::new(name);
    git(
        &c.worktree,
        &["config", "--local", "core.trustctime", "false"],
    );
    sh(&c.worktree, "touch -t 202001010000 lib.py");
    git(&c.worktree, &["update-index", "--refresh"]);
    c
}

/// test_team.py CheckTest.test_a_rewrite_the_stat_cache_misses_is_refused_before_the_run
#[test]
fn test_a_rewrite_the_stat_cache_misses_is_refused_before_the_run() {
    let c = primed("stat-before");
    sh(&c.worktree, REWRITE);
    assert_eq!(
        c.plain_status(),
        "",
        "the primed stat data must hide the rewrite"
    );
    c.refused("check_dirty");
    fs::write(c.worktree.join("lib.py"), "x = 2\n").expect("restore");
    c.accepted();
}

/// test_team.py CheckTest.test_a_rewrite_the_stat_cache_misses_is_invalid_after_the_run
#[test]
fn test_a_rewrite_the_stat_cache_misses_is_invalid_after_the_run() {
    let c = primed("stat-after");
    let out = c.check(&[REWRITE]).1;
    assert_eq!(
        c.plain_status(),
        "",
        "the primed stat data must hide the rewrite"
    );
    assert_eq!(
        (s(&out, &["verdict"]), c.recorded_verdict().as_str()),
        ("invalid", "invalid")
    );
    assert!(s(&out, &["runs", "0", "reason"]).contains("M lib.py"));
}

/// test_team.py CheckTest.test_clean_content_under_assume_unchanged_is_accepted
#[test]
fn test_clean_content_under_assume_unchanged_is_accepted() {
    let c = Checked::new("assume-unchanged");
    git(
        &c.worktree,
        &["update-index", "--assume-unchanged", "lib.py"],
    );
    c.accepted();
}

/// test_team.py CheckTest.test_clean_content_under_skip_worktree_is_accepted
#[test]
fn test_clean_content_under_skip_worktree_is_accepted() {
    let c = Checked::new("skip-worktree");
    git(&c.worktree, &["update-index", "--skip-worktree", "lib.py"]);
    c.accepted();
}

/// test_team.py CheckTest.test_clean_content_under_core_ignorestat_is_accepted
#[test]
fn test_clean_content_under_core_ignorestat_is_accepted() {
    let c = Checked::new("ignorestat");
    git(
        &c.worktree,
        &["config", "--local", "core.ignoreStat", "true"],
    );
    git(&c.worktree, &["update-index", "--really-refresh"]);
    assert_eq!(
        git(&c.worktree, &["ls-files", "-v", "lib.py"]),
        "h lib.py",
        "core.ignoreStat must set the assume-unchanged bit"
    );
    c.accepted();
}

fn flagged_change(name: &str, command: &str, before: bool) {
    let c = Checked::new(name);
    git(&c.worktree, &["update-index", "--skip-worktree", "lib.py"]);
    let target = c.round.root().join("lib-target.txt");
    fs::write(&target, "x = 2\n").expect("target");
    let command = command.replace("lib-target.txt", &quote(&target.display().to_string()));
    if before {
        sh(&c.worktree, &command);
        assert_eq!(c.plain_status(), "", "skip-worktree must hide the change");
        c.refused("check_dirty");
        return;
    }
    let out = c.check(&[&command]).1;
    assert_eq!(c.plain_status(), "", "skip-worktree must hide the change");
    assert_eq!(
        (s(&out, &["verdict"]), c.recorded_verdict().as_str()),
        ("invalid", "invalid")
    );
    assert!(s(&out, &["runs", "0", "reason"]).contains("lib.py"));
}

const DANGLING: &str = "rm lib.py && ln -s missing-target lib.py";
const MODIFIED: &str = "printf 'x = 9\\n' > lib.py";
const TYPE_CHANGE: &str = "rm lib.py && ln -s lib-target.txt lib.py";

/// test_team.py CheckTest.test_a_dangling_symlink_under_skip_worktree_is_refused_before_the_run
#[test]
fn test_a_dangling_symlink_under_skip_worktree_is_refused_before_the_run() {
    flagged_change("dangling-before", DANGLING, true);
}

/// test_team.py CheckTest.test_a_dangling_symlink_under_skip_worktree_is_invalid_after_the_run
#[test]
fn test_a_dangling_symlink_under_skip_worktree_is_invalid_after_the_run() {
    flagged_change("dangling-after", DANGLING, false);
}

/// test_team.py CheckTest.test_a_modified_file_under_skip_worktree_is_refused_before_the_run
#[test]
fn test_a_modified_file_under_skip_worktree_is_refused_before_the_run() {
    flagged_change("modified-before", MODIFIED, true);
}

/// test_team.py CheckTest.test_a_modified_file_under_skip_worktree_is_invalid_after_the_run
#[test]
fn test_a_modified_file_under_skip_worktree_is_invalid_after_the_run() {
    flagged_change("modified-after", MODIFIED, false);
}

/// test_team.py CheckTest.test_a_type_change_under_skip_worktree_is_refused_before_the_run
#[test]
fn test_a_type_change_under_skip_worktree_is_refused_before_the_run() {
    flagged_change("type-before", TYPE_CHANGE, true);
}

/// test_team.py CheckTest.test_a_type_change_under_skip_worktree_is_invalid_after_the_run
#[test]
fn test_a_type_change_under_skip_worktree_is_invalid_after_the_run() {
    flagged_change("type-after", TYPE_CHANGE, false);
}

/// test_team.py CheckTest.test_a_sparse_checkout_is_refused_with_its_reason
#[test]
fn test_a_sparse_checkout_is_refused_with_its_reason() {
    let c = Checked::new("sparse");
    git(
        &c.worktree,
        &["sparse-checkout", "set", "--no-cone", "/lib.py"],
    );
    c.refused("check_unsupported");
    let text = message(&c.check(&["true"]).2).to_string();
    assert!(text.contains("sparse checkout: the check cannot see the candidate's full tree"));
    assert!(text.contains("stop and report this to the operator for a decision"));
    git(&c.worktree, &["sparse-checkout", "disable"]);
    c.accepted();
}

/// A PATH holding a `git` that replays a failure for `trigger` (stderr carrying a token) and runs the real git otherwise.
fn git_shim(c: &Checked, trigger: &str, token: &str) -> OsString {
    let bin = c.round.root().join("shim");
    fs::create_dir_all(&bin).expect("shim dir");
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("sh")
            .stdout,
    )
    .expect("utf-8")
    .trim()
    .to_string();
    script(
        &bin.join("git"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in\n*{}*) echo {} >&2; exit 128;;\nesac\nexec {} \"$@\"\n",
            quote(trigger),
            quote(&format!("fatal: bad boolean config value '{token}'")),
            quote(&real)
        ),
    );
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    path
}

/// test_team.py CheckTest.test_sparse_checkout_git_failure_withholds_stderr
#[test]
fn test_sparse_checkout_git_failure_withholds_stderr() {
    let c = Checked::new("sparse-fails");
    let token = format!("ghp_{}", "0".repeat(36)); // Synthetic token; never a credential.
    let path = git_shim(&c, "config --type=bool --get core.sparseCheckout", &token);
    let marker = c.marker();
    let touch = format!("touch {}", quote(&marker.display().to_string()));
    let done = c
        .round
        .binary(
            &[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip,
                "--run",
                &touch,
            ],
            &[("PATH", &path)],
        )
        .output()
        .expect("rexlead");
    let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
    let err = support::j(stderr.lines().last().unwrap_or("{}"));
    assert_eq!(
        (done.status.code(), done.stdout.is_empty(), code(&err)),
        (Some(1), true, "git_failed"),
        "{stderr}"
    );
    assert!(!stderr.contains(&token));
    let shown = format!(
        "`git config core.sparseCheckout` failed in {}",
        c.worktree.display()
    );
    assert!(message(&err).contains(&shown), "{}", message(&err));
    assert!(message(&err).contains(
        "check repository permissions and the core.sparseCheckout boolean setting, then retry"
    ));
    assert!(!marker.exists());
    assert!(c.recorded().is_null());
}

/// test_team.py CheckTest.test_a_run_that_makes_the_checkout_sparse_is_invalid
#[test]
fn test_a_run_that_makes_the_checkout_sparse_is_invalid() {
    Checked::new("sparse-run").invalid(
        "git sparse-checkout set --no-cone /lib.py",
        "sparse checkout",
        None,
    );
}

/// test_team.py CheckTest.test_a_check_never_writes_the_real_index
#[test]
fn test_a_check_never_writes_the_real_index() {
    let c = Checked::new("real-index");
    git(
        &c.worktree,
        &["update-index", "--assume-unchanged", "lib.py"],
    );
    fs::write(c.worktree.join("stray.txt"), "untracked\n").expect("stray");
    let index = git(
        &c.worktree,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    let snapshot = || {
        (
            fs::read(&index).expect("index"),
            git(&c.worktree, &["ls-files", "-v", "-s"]),
        )
    };
    let before = snapshot();
    assert_eq!(code(&c.check(&["true"]).2), "check_dirty");
    fs::remove_file(c.worktree.join("stray.txt")).expect("unlink");
    assert_eq!(s(&c.check(&["true"]).1, &["verdict"]), "pass");
    assert_eq!(snapshot(), before);
}

/// test_team.py CheckTest.test_a_clean_filter_keeps_a_filtered_candidate_clean
#[test]
fn test_a_clean_filter_keeps_a_filtered_candidate_clean() {
    let mut c = Checked::new("clean-filter");
    git(
        &c.worktree,
        &["config", "--local", "filter.upper.clean", "tr a-z A-Z"],
    );
    fs::write(c.worktree.join(".gitattributes"), "*.dat filter=upper\n").expect("attributes");
    fs::write(c.worktree.join("data.dat"), "hello\n").expect("data");
    git(&c.worktree, &["add", "-A"]);
    git(&c.worktree, &["commit", "-qm", "filtered"]);
    c.tip = c.rev("HEAD");
    assert_eq!(git(&c.worktree, &["show", "HEAD:data.dat"]), "HELLO");
    assert_eq!(
        s(&c.check(&["grep -q hello data.dat"]).1, &["verdict"]),
        "pass"
    );
    fs::write(c.worktree.join("data.dat"), "world\n").expect("change");
    assert_eq!(code(&c.check(&["true"]).2), "check_dirty");
}

/// test_team.py CheckTest.test_clean_filter_git_failure_withholds_stderr
#[test]
fn test_clean_filter_git_failure_withholds_stderr() {
    let c = Checked::new("leaky-filter");
    let token = format!("ghp_{}", "0".repeat(36)); // Synthetic token; never a credential.
    git(
        &c.worktree,
        &[
            "config",
            "--local",
            "filter.leaky.clean",
            &format!("echo {token} >&2; exit 1"),
        ],
    );
    git(
        &c.worktree,
        &["config", "--local", "filter.leaky.required", "true"],
    );
    fs::write(c.worktree.join(".gitattributes"), "*.dat filter=leaky\n").expect("attributes");
    fs::write(c.worktree.join("data.dat"), "hello\n").expect("data");
    let leaked = gate_support::git_command(&c.worktree)
        .args(["hash-object", "--path=data.dat", "data.dat"])
        .output()
        .expect("git");
    assert!(!leaked.status.success() && String::from_utf8_lossy(&leaked.stderr).contains(&token));
    let marker = c.marker();
    let touch = format!("touch {}", quote(&marker.display().to_string()));
    let (exit, out, err, stderr) = c.check(&[&touch]);
    assert_eq!((exit, &out, code(&err)), (1, &Value::Null, "git_failed"));
    assert!(!stderr.contains(&token));
    assert!(message(&err).contains(&format!("`git add -A` failed in {}", c.worktree.display())));
    assert!(
        message(&err)
            .contains("check repository permissions and clean-filter configuration, then retry")
    );
    assert!(!marker.exists());
    assert!(c.recorded().is_null());
}

/// test_team.py CheckTest.test_ignored_build_output_is_not_a_change
#[test]
fn test_ignored_build_output_is_not_a_change() {
    let mut c = Checked::new("ignored");
    fs::write(c.worktree.join(".gitignore"), "build/\n").expect("gitignore");
    git(&c.worktree, &["add", ".gitignore"]);
    git(&c.worktree, &["commit", "-qm", "ignore"]);
    c.tip = c.rev("HEAD");
    assert_eq!(
        s(
            &c.check(&["mkdir -p build && echo out > build/artifact"]).1,
            &["verdict"]
        ),
        "pass"
    );
    assert!(c.worktree.join("build").join("artifact").exists());
}

/// test_team.py CheckTest.test_a_dirty_worktree_is_refused_and_a_clean_one_runs
#[test]
fn test_a_dirty_worktree_is_refused_and_a_clean_one_runs() {
    let c = Checked::new("dirty");
    fs::write(c.worktree.join("new.txt"), "dirty\n").expect("new");
    c.refused("check_dirty");
    fs::remove_file(c.worktree.join("new.txt")).expect("unlink");
    fs::write(c.worktree.join("lib.py"), "dirty\n").expect("modify");
    c.refused("check_dirty");
    git(&c.worktree, &["checkout", "--", "lib.py"]);
    assert_eq!(s(&c.check(&["true"]).1, &["verdict"]), "pass");
}

/// test_team.py CheckTest.test_the_tab_names_the_dispatch_and_the_check_verdict
#[test]
fn test_the_tab_names_the_dispatch_and_the_check_verdict() {
    let round = Round::new("tab");
    let worktree = round.writer("dev", "claude");
    let tip = git(&worktree, &["rev-parse", "HEAD"]);
    let check = |command: &str| {
        round
            .cli(&[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &tip,
                "--run",
                command,
            ])
            .1
    };
    assert_eq!(
        s(&check("true"), &["tab_label"]),
        "dev · claude · checks pass"
    );
    round.dispatch("dev", None, support::SENT, false);
    assert_eq!(
        s(&check("exit 1"), &["tab_label"]),
        "dev · claude · #1 checks fail"
    );
    let calls = round.rex_calls();
    let last = calls.lines().last().expect("a rex call");
    assert!(last.starts_with(&format!("do -s {} -e return {{rex.session.set_window_label{{window_id = rex.json.decode([[\"window:dev\"]]), label = rex.json.decode([[\"dev \\u00b7 claude \\u00b7 #1 checks fail\"]])}}}}", support::SESSION)), "{last}");
}

#[test]
fn a_label_rex_refuses_is_reported_and_the_check_still_answers() {
    let c = Checked::new("label-refused");
    c.round.fake_rex(true);
    let (exit, out, _, stderr) = c.check(&["true"]);
    assert_eq!(
        (exit, s(&out, &["verdict"]), at(&out, &["tab_label"])),
        (0, "pass", &Value::Null)
    );
    assert!(s(&out, &["tab_label_error"]).contains("`rex do` exited 1"));
    assert!(
        !s(&out, &["tab_label_error"]).contains("window not found")
            && !stderr.contains("window not found")
    );
    assert_eq!(c.recorded_verdict(), "pass");
}

/// test_team.py CheckTest.test_no_command_and_a_zero_timeout_are_usage_errors
#[test]
fn test_no_command_and_a_zero_timeout_are_usage_errors() {
    let c = Checked::new("usage");
    assert_eq!(
        c.round
            .cli(&[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip
            ])
            .0,
        2
    );
    assert_eq!(c.check_as("dev", &c.tip.clone(), &["true"], Some("0")).0, 2);
    assert!(c.recorded().is_null());
}

/// test_team.py EntryPointTest.test_check_through_python_m_rexlead_exits_0_with_its_verdict
#[test]
fn test_check_through_the_built_binary_exits_0_with_its_verdict() {
    let c = Checked::new("binary-verdict");
    for (command, verdict) in [
        ("true", "pass"),
        ("exit 3", "fail"),
        ("kill -TERM $$", "invalid"),
    ] {
        let done = c.round.run_binary(&[
            "--rex",
            "/nonexistent/rex",
            "check",
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            &c.tip,
            "--run",
            command,
        ]);
        assert_eq!(
            (
                done.status.code(),
                String::from_utf8_lossy(&done.stderr).into_owned()
            ),
            (Some(0), String::new())
        );
        let out = support::j(&String::from_utf8_lossy(&done.stdout));
        assert_eq!(s(&out, &["verdict"]), verdict);
        assert!(s(&out, &["tab_label_error"]).contains("`/nonexistent/rex` not found"));
    }
}

/// test_team.py EntryPointTest.test_check_keeps_its_temporary_index_out_of_the_worktree_whatever_tmpdir_says
#[test]
fn test_check_keeps_its_temporary_index_out_of_the_worktree_whatever_tmpdir_says() {
    let c = Checked::new("tmpdir");
    let git_dir = PathBuf::from(git(&c.worktree, &["rev-parse", "--absolute-git-dir"]));
    for tmpdir in [
        c.worktree.join("scratch"),
        c.round.root().join("tmp-outside"),
    ] {
        fs::create_dir_all(&tmpdir).expect("tmpdir");
        let value = tmpdir.clone().into_os_string();
        let done = c
            .round
            .binary(
                &[
                    "--rex",
                    "/nonexistent/rex",
                    "check",
                    "--task",
                    "t1",
                    "--role",
                    "dev",
                    "--candidate",
                    &c.tip,
                    "--run",
                    "true",
                ],
                &[("TMPDIR", &value)],
            )
            .output()
            .expect("rexlead");
        assert_eq!(
            (
                done.status.code(),
                String::from_utf8_lossy(&done.stderr).into_owned()
            ),
            (Some(0), String::new())
        );
        assert_eq!(
            s(
                &support::j(&String::from_utf8_lossy(&done.stdout)),
                &["verdict"]
            ),
            "pass"
        );
        assert_eq!(fs::read_dir(&tmpdir).expect("tmpdir").count(), 0);
        let left = fs::read_dir(&git_dir)
            .expect("git dir")
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with("rex-team-index-")
            })
            .count();
        assert_eq!(left, 0);
        fs::remove_dir(&tmpdir).expect("rmdir");
    }
}

/// test_team.py EntryPointTest.test_interrupting_check_kills_its_command_and_background_process
#[test]
fn test_interrupting_check_kills_its_command_and_background_process() {
    use std::os::unix::process::CommandExt;
    let c = Checked::new("interrupt");
    for (signal, name) in [
        (libc::SIGINT, "SIGINT"),
        (libc::SIGTERM, "SIGTERM"),
        (libc::SIGHUP, "SIGHUP"),
    ] {
        let pidfile = c.round.root().join(format!("{name}.pid"));
        let command = format!(
            "sleep 300 & printf '%s %s\\n' \"$$\" \"$!\" > {}; wait",
            quote(&pidfile.display().to_string())
        );
        let mut binary = c.round.binary(
            &[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip,
                "--run",
                &command,
            ],
            &[],
        );
        // SAFETY: signal is async-signal-safe and touches only this child's own state.
        // Default dispositions: a test run under `nohup` or as a background job would otherwise ignore the signal.
        unsafe {
            binary.pre_exec(move || {
                if libc::signal(signal, libc::SIG_DFL) == libc::SIG_ERR {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = binary
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("rexlead");
        // Wait for the command to publish both PIDs before interrupting its supervisor.
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut pids: Vec<i32> = Vec::new();
        while Instant::now() < deadline && pids.len() != 2 {
            pids = fs::read_to_string(&pidfile)
                .unwrap_or_default()
                .split_whitespace()
                .filter_map(|p| p.parse().ok())
                .collect();
            std::thread::sleep(Duration::from_millis(50));
        }
        let cleanup = |pids: &[i32]| {
            for &pid in pids {
                if running(pid) {
                    // SAFETY: kill has no memory preconditions; these are this test's own processes.
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
            }
        };
        if pids.len() != 2 {
            let _killed = child.kill();
            panic!("{name}: the check command did not publish its PIDs");
        }
        assert!(pids.iter().all(|&p| running(p)), "{name}");
        let pid = i32::try_from(child.id()).expect("pid");
        // SAFETY: kill has no memory preconditions; the target is the rexlead child this test spawned.
        unsafe { libc::kill(pid, signal) };
        let done = child.wait_with_output().expect("rexlead exits");
        let gone = gone_within(&pids, Duration::from_secs(5));
        cleanup(&pids);
        assert!(
            gone,
            "{name}: the interrupted check left its command running"
        );
        let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
        let err = support::j(stderr.lines().last().unwrap_or("{}"));
        assert_eq!(
            (done.status.code(), done.stdout.is_empty(), code(&err)),
            (Some(1), true, "check_interrupted"),
            "{name}: {stderr}"
        );
        assert!(c.recorded().is_null(), "{name}");
    }
}

#[test]
fn a_check_keeps_what_another_command_saved_during_its_runs() {
    let c = Checked::new("concurrent-save");
    let note = c.round.note("stow.md", b"saved while the check ran\n");
    let stow = format!(
        "REX_TEAM_HOME={} {} stow --task t1 --note {}",
        quote(&c.round.home().display().to_string()),
        quote(env!("CARGO_BIN_EXE_rexlead")),
        quote(&note)
    );
    let (exit, out, err, _) = c.check(&[&stow]);
    assert_eq!((exit, s(&out, &["verdict"])), (0, "pass"), "{err:?}");
    let record = c.round.state();
    assert_eq!(
        at(&record, &["stows"]).as_array().map(Vec::len),
        Some(1),
        "the stow saved during the run was dropped"
    );
    assert_eq!(s(&record, &["workers", "dev", "check", "verdict"]), "pass");
}

/// How long an interrupted check may take to answer: its git child is killed at once.
const INTERRUPT_BOUND: Duration = Duration::from_secs(15);

#[test]
fn an_interrupt_while_git_hangs_kills_git_and_records_nothing() {
    let c = Checked::new("interrupt-git");
    let bin = c.round.root().join("hang-shim");
    fs::create_dir_all(&bin).expect("shim dir");
    let marker = c.round.root().join("git-hangs.pid");
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("sh")
            .stdout,
    )
    .expect("utf-8")
    .trim()
    .to_string();
    // `git add -A` (the content read before any run) hangs, as a slow clean filter or fsmonitor would.
    script(
        &bin.join("git"),
        &format!(
            "#!/bin/sh\ncase \"$*\" in\n*' add -A '*) echo $$ > {}; exec sleep 300;;\nesac\nexec {} \"$@\"\n",
            quote(&marker.display().to_string()),
            quote(&real)
        ),
    );
    let mut path = bin.into_os_string();
    path.push(":");
    path.push(std::env::var_os("PATH").unwrap_or_default());
    let ran = c.marker();
    let touch = format!("touch {}", quote(&ran.display().to_string()));
    let mut child = c
        .round
        .binary(
            &[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip,
                "--run",
                &touch,
            ],
            &[("PATH", &path)],
        )
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("rexlead");
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut hung: Option<i32> = None;
    while Instant::now() < deadline && hung.is_none() {
        hung = fs::read_to_string(&marker)
            .ok()
            .and_then(|p| p.trim().parse().ok());
        std::thread::sleep(Duration::from_millis(50));
    }
    let Some(hung) = hung else {
        let _killed = child.kill();
        panic!("the shim never saw `git add -A`");
    };
    let pid = i32::try_from(child.id()).expect("pid");
    let signalled = Instant::now();
    // SAFETY: kill has no memory preconditions; the target is the rexlead child this test spawned.
    unsafe { libc::kill(pid, libc::SIGTERM) };
    let answered = loop {
        if let Ok(Some(_)) = child.try_wait() {
            break true;
        }
        if signalled.elapsed() > INTERRUPT_BOUND {
            break false;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !answered {
        let _killed = child.kill();
    }
    let gone = gone_within(&[hung], Duration::from_secs(5));
    if !gone {
        // SAFETY: kill has no memory preconditions; this is the test's own hanging shim.
        unsafe { libc::kill(hung, libc::SIGKILL) };
    }
    let done = child.wait_with_output().expect("rexlead exits");
    assert!(answered, "the check ignored SIGTERM while git hung");
    assert!(gone, "the hanging git outlived the interrupted check");
    let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
    let err = support::j(stderr.lines().last().unwrap_or("{}"));
    assert_eq!(
        (done.status.code(), done.stdout.is_empty(), code(&err)),
        (Some(1), true, "check_interrupted"),
        "{stderr}"
    );
    assert!(!ran.exists());
    assert!(c.recorded().is_null());
}

#[test]
fn a_rex_that_cannot_start_keeps_the_verdict_and_names_the_label_failure() {
    let c = Checked::new("label-eacces");
    let rex = c.round.root().join("fake-rex");
    fs::write(&rex, "#!/bin/sh\nexit 0\n").expect("fake rex");
    // Readable but not executable: spawning it fails with EACCES.
    fs::set_permissions(&rex, std::os::unix::fs::PermissionsExt::from_mode(0o644)).expect("chmod");
    let (exit, out, _, stderr) = c.check(&["true"]);
    assert_eq!(
        (exit, s(&out, &["verdict"]), at(&out, &["tab_label"])),
        (0, "pass", &Value::Null),
        "{stderr}"
    );
    assert!(
        s(&out, &["tab_label_error"]).contains("could not be started (PermissionError)"),
        "{out:?}"
    );
    assert_eq!(s(&c.recorded(), &["verdict"]), "pass");
}

#[test]
fn an_interrupt_while_the_tab_label_hangs_kills_rex_and_answers_check_interrupted() {
    let c = Checked::new("interrupt-label");
    let marker = c.round.root().join("rex-hangs.pid");
    script(
        &c.round.root().join("fake-rex"),
        &format!(
            "#!/bin/sh\necho $$ > {}\nexec sleep 300\n",
            quote(&marker.display().to_string())
        ),
    );
    let mut child = c
        .round
        .binary(
            &[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip,
                "--run",
                "true",
            ],
            &[],
        )
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("rexlead");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut hung: Option<i32> = None;
    while Instant::now() < deadline && hung.is_none() {
        hung = fs::read_to_string(&marker)
            .ok()
            .and_then(|p| p.trim().parse().ok());
        std::thread::sleep(Duration::from_millis(50));
    }
    let Some(hung) = hung else {
        let _killed = child.kill();
        panic!("the label's rex call never started");
    };
    let pid = i32::try_from(child.id()).expect("pid");
    let signalled = Instant::now();
    // SAFETY: kill has no memory preconditions; the target is the rexlead child this test spawned.
    unsafe { libc::kill(pid, libc::SIGTERM) };
    let answered = loop {
        if let Ok(Some(_)) = child.try_wait() {
            break true;
        }
        if signalled.elapsed() > INTERRUPT_BOUND {
            break false;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !answered {
        let _killed = child.kill();
    }
    let gone = gone_within(&[hung], Duration::from_secs(5));
    if !gone {
        // SAFETY: kill has no memory preconditions; this is the test's own hanging fake rex.
        unsafe { libc::kill(hung, libc::SIGKILL) };
    }
    let done = child.wait_with_output().expect("rexlead exits");
    assert!(
        answered,
        "the check ignored SIGTERM while its tab label hung"
    );
    assert!(gone, "the hanging rex outlived the interrupted check");
    let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
    let err = support::j(stderr.lines().last().unwrap_or("{}"));
    assert_eq!(
        (done.status.code(), done.stdout.is_empty(), code(&err)),
        (Some(1), true, "check_interrupted"),
        "{stderr}"
    );
    // The verdict is saved before the label is set, as team.py does.
    assert_eq!(c.recorded_verdict(), "pass");
}

#[test]
fn an_interrupt_while_a_descendant_of_the_label_call_holds_its_output_answers_check_interrupted() {
    let c = Checked::new("interrupt-label-descendant");
    let marker = c.round.root().join("rex-descendant.pid");
    // `rex` exits at once; the background sleep it started keeps its stdout open.
    script(
        &c.round.root().join("fake-rex"),
        &format!(
            "#!/bin/sh\nsleep 300 & echo $! > {}\nexit 0\n",
            quote(&marker.display().to_string())
        ),
    );
    let mut child = c
        .round
        .binary(
            &[
                "check",
                "--task",
                "t1",
                "--role",
                "dev",
                "--candidate",
                &c.tip,
                "--run",
                "true",
            ],
            &[],
        )
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("rexlead");
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut holder: Option<i32> = None;
    while Instant::now() < deadline && holder.is_none() {
        holder = fs::read_to_string(&marker)
            .ok()
            .and_then(|p| p.trim().parse().ok());
        std::thread::sleep(Duration::from_millis(50));
    }
    let Some(holder) = holder else {
        let _killed = child.kill();
        panic!("the label's rex call never started");
    };
    let pid = i32::try_from(child.id()).expect("pid");
    let signalled = Instant::now();
    // SAFETY: kill has no memory preconditions; the target is the rexlead child this test spawned.
    unsafe { libc::kill(pid, libc::SIGTERM) };
    let answered = loop {
        if let Ok(Some(_)) = child.try_wait() {
            break true;
        }
        if signalled.elapsed() > INTERRUPT_BOUND {
            break false;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    if !answered {
        let _killed = child.kill();
    }
    // SAFETY: kill has no memory preconditions; this is the test's own background sleep.
    unsafe { libc::kill(holder, libc::SIGKILL) };
    let done = child.wait_with_output().expect("rexlead exits");
    assert!(
        answered,
        "the check ignored SIGTERM while a descendant held its tab label call's output"
    );
    let stderr = String::from_utf8_lossy(&done.stderr).into_owned();
    let err = support::j(stderr.lines().last().unwrap_or("{}"));
    assert_eq!(
        (done.status.code(), done.stdout.is_empty(), code(&err)),
        (Some(1), true, "check_interrupted"),
        "{stderr}"
    );
    assert_eq!(c.recorded_verdict(), "pass");
}

#[test]
fn a_check_timeout_beyond_the_clock_never_expires_and_the_check_answers() {
    let c = Checked::new("huge-timeout");
    let (exit, out, err, stderr) =
        c.check_as("dev", &c.tip, &["true"], Some("99999999999999999999"));
    assert_eq!(
        (exit, s(&out, &["verdict"])),
        (0, "pass"),
        "{err:?} {stderr}"
    );
}

#[test]
fn round_evidence_is_bounded_private_and_candidate_specific() {
    let c = Checked::new("board_evidence");
    let report = |sha: &str, kind: &str, result: &str, pr: &str| {
        c.round
            .cli(&[
                "evidence",
                "--task",
                "t1",
                "--candidate",
                sha,
                "--kind",
                kind,
                "--result",
                result,
                "--pr",
                pr,
            ])
            .0
    };
    assert_ne!(report(&c.tip, "release", "pending", "42"), 0);
    assert_eq!(
        c.check(&["git status --short -- private-name", "true"]).0,
        0
    );
    assert_ne!(report("other", "release", "merged", "42"), 0);
    assert_ne!(report(&c.tip, "release", "pending", "0"), 0);
    assert_ne!(report(&c.tip, "release", "bad", "42"), 0);
    assert_ne!(report(&c.tip, "liquid", "same", "42"), 0);
    for n in 1..=17 {
        assert_eq!(report(&c.tip, "release", "pending", &n.to_string()), 0);
    }
    let mut state = c.round.state();
    let record = state.as_object_mut().unwrap();
    record.remove("workers");
    let view = rexlead::round_view::snapshot(record);
    let runs = at(&view, &["checks"]).as_array().unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(at(&runs[0], &["tool"]).as_str(), Some("git"));
    assert_eq!(at(&runs[1], &["tool"]).as_str(), Some("check"));
    assert!(!rexlead::json::dumps(&view).contains("private-name"));
    let obs = at(&view, &["observations"]).as_array().unwrap();
    assert_eq!(obs.len(), 16);
    assert_eq!(at(&obs[0], &["pr"]), &Value::int(17));
    assert_eq!(c.check(&["true"]).0, 0);
    let again = rexlead::round_view::snapshot(c.round.state().as_object().unwrap());
    assert!(at(&again, &["observations"]).as_array().unwrap().is_empty());
}
