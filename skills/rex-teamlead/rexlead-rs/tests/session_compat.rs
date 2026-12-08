//! Cross-language parity of the session commands: Python `team.main` (the
//! live implementation) and the Rust port run the same round, command by
//! command, against the same shell-script fake `rex`, in the same paths,
//! with the same clock and nonce source. Exit codes, stdout, stderr, the
//! record, the files under REX_TEAM_HOME, the worktrees and every `rex` call
//! but the timing-dependent `events` and status re-reads must match.
//!
//! Needs Python 3.11+ as `tests/compat.rs` does (`$REXLEAD_TEST_PYTHON`, else
//! `python3`); a missing interpreter fails with the fix, never skips. Rust
//! runs through `examples/driver.rs`. No real Rex or agent is started.

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use support::Scratch;

const NOW: &str = "2026-12-07T14:32:05+00:00";
/// A status stamp before and after NOW, in Rex's local-time form.
const BEFORE: &str = "2026-12-07T09:31:00.004211-05:00";
const AFTER: &str = "2026-12-07T09:32:06.250117-05:00";

/// `team.main` with the driver's fixed clock and counting nonces (first 0xA11CF).
const PY_CLI: &str = "import sys, itertools, datetime as dt\nfrom rexlead import team\nnow = dt.datetime.fromisoformat(sys.argv[1])\nn = itertools.count(0xA11CF)\nsys.exit(team.main(sys.argv[2:], now=lambda: now, nonce=lambda: '{:016x}'.format(next(n))))\n";

/// The fake `rex`: one session, launched blocks `block:b<n>`, and the status in `rex-state/{state,at}`.
const FAKE_REX: &str = r#"#!/bin/sh
root=$(cd "$(dirname "$0")/.." && pwd)
s="$root/rex-state"
printf '%s\n' "$*" >> "$s/calls"
case "$1" in
  ls) printf '%s' '{"sessions": [{"session_id": "session:s1", "label": "team"}]}' ;;
  new) printf '%s' '{"session_id": "session:s1", "initial_windows": [{"window_id": "window:shell", "block_ids": ["block:lead"]}]}' ;;
  run)
    n=$(( $(cat "$s/next" 2>/dev/null || echo 0) + 1 ))
    echo "$n" > "$s/next"
    printf '{"window_id": "window:w%s", "block_ids": ["block:b%s"], "revision": 2}' "$n" "$n" ;;
  do)
    case "$5" in
      *set_window_label*) printf '%s' '[{"revision":3}]' ;;
      *list_blocks*)
        n=$(cat "$s/next" 2>/dev/null || echo 0); out='{"blocks": [{"block_id": "block:lead"}'; i=1
        while [ "$i" -le "$n" ]; do out="$out, {\"block_id\": \"block:b$i\"}"; i=$((i + 1)); done
        printf '%s]}' "$out" ;;
      *) printf '{"records": [{"app": "claude-code", "state": "%s", "updated_at": "%s"}]}' "$(cat "$s/state")" "$(cat "$s/at")" ;;
    esac ;;
  events) exec sleep 5 ;;
  capture) printf 'welcome\n' ;;
  api|send-key|block) ;;
  *) exit 9 ;;
esac
"#;

fn python() -> PathBuf {
    let candidate = std::env::var_os("REXLEAD_TEST_PYTHON")
        .map_or_else(|| PathBuf::from("python3"), PathBuf::from);
    // The interpreter's own absolute path: the commands run with a PATH that may name another python3.
    let probe = Command::new(&candidate)
        .args([
            "-c",
            "import sys; print(sys.executable if sys.version_info >= (3, 11) else '')",
        ])
        .output();
    match probe {
        Ok(out) if !String::from_utf8_lossy(&out.stdout).trim().is_empty() => {
            PathBuf::from(String::from_utf8_lossy(&out.stdout).trim())
        }
        _ => panic!(
            "the session compatibility suite needs Python 3.11+: set REXLEAD_TEST_PYTHON to one, or run through `uv run --no-project --python '>=3.11'` so python3 is it"
        ),
    }
}

/// The newest modification time under `dir`.
fn newest(dir: &Path) -> std::time::SystemTime {
    let mut latest = std::time::SystemTime::UNIX_EPOCH;
    for entry in fs::read_dir(dir).expect("source dir") {
        let path = entry.expect("entry").path();
        let stamp = if path.is_dir() {
            newest(&path)
        } else {
            fs::metadata(&path)
                .and_then(|m| m.modified())
                .expect("mtime")
        };
        latest = latest.max(stamp);
    }
    latest
}

/// `examples/driver`, refused when older than the library: `cargo test --test <name>` does not rebuild examples,
/// and a stale driver would compare Python against old Rust.
fn driver() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable");
    let driver = exe
        .ancestors()
        .map(|dir| dir.join("examples").join("driver"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!(
                "examples/driver is not built near {} — run `cargo test` (it builds the examples)",
                exe.display()
            )
        });
    let built = fs::metadata(&driver)
        .and_then(|m| m.modified())
        .expect("driver mtime");
    let source = newest(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src")).max(newest(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("examples"),
    ));
    assert!(
        built >= source,
        "examples/driver is older than the sources — run `cargo build --locked --examples`, or the whole `cargo test --locked`, then again"
    );
    driver
}

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits in the skill")
        .to_path_buf()
}

fn sh(cwd: &Path, argv: &[&str]) {
    let done = Command::new(argv[0])
        .args(&argv[1..])
        .current_dir(cwd)
        .output()
        .expect("run");
    assert!(
        done.status.success(),
        "{argv:?}: {}",
        String::from_utf8_lossy(&done.stderr)
    );
}

/// The world of one run, rebuilt identically before each language's turn.
struct World {
    root: PathBuf,
    path: String,
}

impl World {
    fn build(root: &Path) -> World {
        if root.exists() {
            fs::remove_dir_all(root).expect("clear the previous run");
        }
        let repo = root.join("repo");
        fs::create_dir_all(&repo).expect("repo");
        fs::create_dir_all(root.join("rex-state")).expect("rex state");
        let bin = root.join("bin");
        fs::create_dir_all(&bin).expect("bin");
        let rex = bin.join("rex");
        fs::write(&rex, FAKE_REX).expect("fake rex");
        fs::set_permissions(&rex, fs::Permissions::from_mode(0o755)).expect("chmod");
        for agent in ["claude", "codex", "grok"] {
            let path = bin.join(agent);
            fs::write(&path, "#!/bin/sh\nexit 0\n").expect("agent");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        }
        // Fixed identities and dates: both runs make the same commit, so every sha matches.
        let dated = [
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            "init",
        ];
        sh(&repo, &["git", "init", "-q", "-b", "main"]);
        fs::write(repo.join("lib.py"), "x = 1\n").expect("lib.py");
        sh(&repo, &["git", "add", "-A"]);
        let done = Command::new("git")
            .args(dated)
            .current_dir(&repo)
            .env("GIT_AUTHOR_DATE", "2026-12-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-12-01T00:00:00Z")
            .output()
            .expect("commit");
        assert!(done.status.success());
        fs::write(root.join("brief.md"), "# Brief\n\nAdd a function.\n").expect("brief");
        let git_dir = Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("git path");
        let git_dir = Path::new(String::from_utf8_lossy(&git_dir.stdout).trim())
            .parent()
            .expect("git dir")
            .display()
            .to_string();
        let world = World {
            root: root.to_path_buf(),
            path: format!("{}:{git_dir}:/usr/bin:/bin", bin.display()),
        };
        world.status("idle", BEFORE);
        world
    }

    fn status(&self, state: &str, at: &str) {
        fs::write(self.root.join("rex-state").join("state"), state).expect("state");
        fs::write(self.root.join("rex-state").join("at"), at).expect("at");
    }

    fn command(&self, program: &Path, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command
            .args(args)
            .env_clear()
            .env("PATH", &self.path)
            .env("HOME", self.root.join("home"))
            .env("REX_TEAM_HOME", self.root.join("state"))
            .env("REX_SESSION", "session:lead-1")
            .env("PYTHONPATH", skill_dir())
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("LC_ALL", "C.UTF-8")
            .current_dir(&self.root);
        command
    }
}

/// Every file under `dir`, relative, with its bytes; directories as names.
fn tree(dir: &Path, base: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.map(|e| e.expect("entry").path()).collect();
    entries.sort();
    for path in entries {
        let name = path
            .strip_prefix(base)
            .expect("under base")
            .display()
            .to_string();
        if path.is_dir() {
            out.push((format!("{name}/"), Vec::new()));
            tree(&path, base, out);
        } else if !name.ends_with(".lock") {
            out.push((name, fs::read(&path).expect("file")));
        }
    }
}

/// One step of the round: the argv, and the Rex status set before it runs.
type Step = (
    &'static [&'static str],
    Option<(&'static str, &'static str)>,
);

fn run_round(
    world: &World,
    language: &str,
    python: &Path,
    driver: &Path,
    steps: &[Step],
) -> Vec<Output> {
    let rex = world.root.join("bin").join("rex").display().to_string();
    let repo = world.root.join("repo").display().to_string();
    let brief = world.root.join("brief.md").display().to_string();
    let mut outputs = Vec::new();
    for (argv, status) in steps {
        if let Some((state, at)) = status {
            world.status(state, at);
        }
        let mut args: Vec<&str> = vec!["--rex", &rex];
        for arg in *argv {
            args.push(match *arg {
                "<repo>" => repo.as_str(),
                "<brief>" => brief.as_str(),
                other => other,
            });
        }
        let output = if language == "python" {
            let mut full = vec!["-P", "-c", PY_CLI, NOW];
            full.extend(args);
            world.command(python, &full).output().expect("run python")
        } else {
            let mut full = vec!["cli", NOW];
            full.extend(args);
            world
                .command(driver, &full)
                .output()
                .expect("run the driver")
        };
        outputs.push(output);
    }
    outputs
}

#[test]
fn a_round_of_session_commands_answers_and_records_as_python_does() {
    let steps: &[Step] = &[
        (&["up", "--task", "t1", "--repo", "<repo>"], None),
        (&["up", "--task", "t1", "--repo", "<repo>"], None),
        (
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "claude", "--model", "haiku",
            ],
            None,
        ),
        (
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "claude", "--model", "haiku",
            ],
            None,
        ),
        (
            &["spawn", "--task", "t1", "--role", "dev", "--agent", "codex"],
            None,
        ),
        (
            &[
                "spawn",
                "--task",
                "t1",
                "--role",
                "review",
                "--agent",
                "claude",
                "--read-only",
            ],
            None,
        ),
        (
            &[
                "spawn", "--task", "t1", "--role", "judge", "--agent", "codex", "--effort", "low",
            ],
            None,
        ),
        (
            &[
                "spawn", "--task", "t1", "--role", "Dev", "--agent", "claude",
            ],
            None,
        ),
        (&["status", "--task", "t1"], None),
        (&["suggest", "--task", "t1", "--role", "review"], None),
        (
            &[
                "suggest", "--task", "t1", "--role", "dev", "--avoid", "grok",
            ],
            None,
        ),
        (&["wait", "--task", "t1", "--role", "dev"], None),
        // A fresh worker still `working` gets the settle wait, which the fake's stream ends after 5 s.
        (
            &[
                "assign", "--task", "t1", "--role", "dev", "--brief", "<brief>", "--fix",
            ],
            Some(("working", BEFORE)),
        ),
        (
            &[
                "assign", "--task", "t1", "--role", "dev", "--brief", "<brief>", "--fix",
            ],
            Some(("idle", BEFORE)),
        ),
        // A worker with a dispatch that is `working` is refused at once, with no settle wait.
        (
            &[
                "assign", "--task", "t1", "--role", "dev", "--brief", "<brief>",
            ],
            Some(("working", BEFORE)),
        ),
        (
            &["wait", "--task", "t1", "--role", "dev", "--timeout", "5"],
            Some(("done", AFTER)),
        ),
        (&["status", "--task", "t1"], None),
        (&["standup", "--task", "t1"], None),
        (
            &["standup", "--task", "t1", "--ask", "--timeout", "2"],
            None,
        ),
        (&["down", "--task", "t1"], None),
        (
            &[
                "spawn",
                "--task",
                "t1",
                "--role",
                "review",
                "--agent",
                "codex",
                "--read-only",
            ],
            Some(("idle", BEFORE)),
        ),
        (&["down", "--task", "t1", "--role", "review"], None),
        (&["down", "--task", "t1", "--role", "nobody"], None),
        (&["attention", "--task", "t1"], None),
    ];
    // What each step must answer, as Python does: the exit code and the error code of a failure.
    let expected: [(i32, &str); 24] = [
        (0, ""),
        (0, ""),
        (0, ""),
        (0, ""),
        (1, "role_taken"),
        (1, "not_independent"),
        (2, "usage_error"),
        (2, "usage_error"),
        (0, ""),
        (0, ""),
        (0, ""),
        (1, "not_dispatched"),
        (1, "rex_failed"),
        (0, ""),
        (1, "worker_busy"),
        (0, ""),
        (0, ""),
        (0, ""),
        (0, ""),
        (1, "retro_required"),
        (0, ""),
        (0, ""),
        (1, "no_worker"),
        (0, ""),
    ];
    let scratch = Scratch::new("session-compat");
    let (python, driver) = (python(), driver());
    let root = scratch.0.join("round");
    let mut runs = Vec::new();
    for language in ["python", "rust"] {
        let world = World::build(&root);
        let outputs = run_round(&world, language, &python, &driver, steps);
        let mut files = Vec::new();
        tree(&root.join("state"), &root, &mut files);
        let calls = fs::read_to_string(root.join("rex-state").join("calls")).unwrap_or_default();
        let worktrees = Command::new("git")
            .args(["worktree", "list", "--porcelain"])
            .current_dir(root.join("repo"))
            .output()
            .expect("worktrees");
        runs.push((
            outputs,
            files,
            calls,
            String::from_utf8_lossy(&worktrees.stdout).into_owned(),
        ));
    }
    let (py, rs) = (&runs[0], &runs[1]);
    for (i, ((step, _), (p, r))) in steps.iter().zip(py.0.iter().zip(&rs.0)).enumerate() {
        let shown = |o: &Output| {
            (
                o.status.code(),
                String::from_utf8_lossy(&o.stdout).into_owned(),
                String::from_utf8_lossy(&o.stderr).into_owned(),
            )
        };
        assert_eq!(shown(r), shown(p), "step {i}: {step:?}");
    }
    let names =
        |files: &[(String, Vec<u8>)]| files.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    assert_eq!(names(&rs.1), names(&py.1), "the files under REX_TEAM_HOME");
    for ((name, rust), (_, python)) in rs.1.iter().zip(&py.1) {
        assert_eq!(
            String::from_utf8_lossy(rust),
            String::from_utf8_lossy(python),
            "{name}"
        );
    }
    // `rex events` logs from a child that races the next call, and a timed wait re-reads the status once per
    // quiet second: those two kinds are timing-dependent. Every other call must match in order.
    let fixed = |calls: &str| {
        calls
            .lines()
            .filter(|l| !l.starts_with("events ") && !l.contains("'program_status'"))
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(fixed(&rs.2), fixed(&py.2), "the rex calls, in order");
    assert!(rs.2.contains("'program_status'") && rs.2.contains("events -s session:s1 --json"));
    assert_eq!(rs.3, py.3, "the worktrees git lists");
    // Both sides agreeing on a wrong path must not pass: every step answers as this round was built to.
    for (i, (output, (code, error))) in py.0.iter().zip(expected).enumerate() {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let envelope = stderr
            .lines()
            .last()
            .filter(|l| l.starts_with('{'))
            .map(support::j);
        let found = envelope.as_ref().map_or("", |e| support::code(e));
        assert_eq!(
            (output.status.code(), found),
            (Some(code), error),
            "step {i}: {:?}",
            steps[i].0
        );
    }
}
