//! The gate suites' round: a real git repository, real worktrees for the
//! workers, and the task record `team up`, `spawn` and `assign` would have
//! written, built directly (those commands belong to the session port).
//! `rex` and `gh` are fake scripts at the process boundary: no test reaches
//! a real Rex server or GitHub. The clock is fixed.

use crate::support::{SENT, SESSION, Scratch, at, j, set};
use rexlead::context::Env;
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Git for fixtures: the user's global and system configuration never apply.
pub fn git_command(cwd: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "-c",
            "protocol.file.allow=always",
        ]);
    command
}

/// Runs git in `cwd` and fails the test on a non-zero exit.
pub fn git(cwd: &Path, args: &[&str]) -> String {
    let out = git_command(cwd).args(args).output().expect("git starts");
    assert!(
        out.status.success(),
        "git {args:?} in {}: {}",
        cwd.display(),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn sh(cwd: &Path, script: &str) {
    let out = Command::new("bash")
        .args(["-c", script])
        .current_dir(cwd)
        .output()
        .expect("bash");
    assert!(
        out.status.success(),
        "{script}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A shell script at `path`, executable.
pub fn script(path: &Path, body: &str) {
    fs::write(path, body).expect("write a fake");
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("chmod");
}

/// Single-quoted for sh.
pub fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

pub struct Round {
    pub scratch: Scratch,
    pub repo: PathBuf,
    pub base: String,
    pub extra: Vec<(String, OsString)>,
    #[allow(dead_code)] // not every suite that mounts this module uses it
    nonces: std::cell::Cell<u64>,
}

impl Round {
    /// `team up --task t1` on a one-commit repository, with fake `rex` and `gh`.
    pub fn new(name: &str) -> Round {
        let scratch = Scratch::new(name);
        let repo = scratch.0.join("repo");
        fs::create_dir_all(&repo).expect("repo");
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join("lib.py"), "x = 1\n").expect("lib.py");
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-qm", "init"]);
        let base = git(&repo, &["rev-parse", "HEAD"]);
        let round = Round {
            scratch,
            repo,
            base,
            extra: Vec::new(),
            nonces: std::cell::Cell::new(0xB0B0),
        };
        round.fake_rex(false);
        round.fake_gh("*) printf 'unexpected gh call: %s' \"$*\" >&2; exit 99;;\n");
        let record = j(&format!(
            r#"{{"schema_version": 16, "prior_fixes": null, "task": "t1", "repo": {}, "base": "{}", "session": "{SESSION}", "workers": {{}},
                "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": null, "retros": [], "title": null}}"#,
            json::string(&round.repo.display().to_string()),
            round.base
        ));
        round.put(&record);
        round
    }

    pub fn root(&self) -> &Path {
        &self.scratch.0
    }

    pub fn home(&self) -> PathBuf {
        self.scratch.home()
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn rex_calls(&self) -> String {
        fs::read_to_string(self.root().join("rex-calls")).unwrap_or_default()
    }

    /// A `rex` that records each call and answers 0, or exits 1 when `fail`.
    pub fn fake_rex(&self, fail: bool) {
        let calls = self.root().join("rex-calls");
        script(
            &self.root().join("fake-rex"),
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> {}\n{}printf '[{{\"revision\":3}}]\\n'\n",
                quote(&calls.display().to_string()),
                if fail {
                    "echo 'Error: window not found' >&2; exit 1\n"
                } else {
                    ""
                }
            ),
        );
    }

    /// A `gh` answering from `cases`, `case "$*"` arms; anything else is an unexpected call.
    pub fn fake_gh(&self, cases: &str) {
        script(
            &self.root().join("fake-gh"),
            &format!(
                "#!/bin/sh\ncase \"$*\" in\n{cases}*) printf 'unexpected gh call: %s' \"$*\" >&2; exit 99;;\nesac\n"
            ),
        );
    }

    pub fn env(&self) -> Env {
        Env::of(self.env_pairs())
    }

    pub fn env_pairs(&self) -> Vec<(String, OsString)> {
        let mut pairs: Vec<(String, OsString)> = vec![
            ("REX_TEAM_HOME".into(), self.home().into_os_string()),
            ("HOME".into(), self.root().join("home").into_os_string()),
            (
                "REX_TEAM_REX_BIN".into(),
                self.root().join("fake-rex").into_os_string(),
            ),
            (
                "REX_TEAM_GH_BIN".into(),
                self.root().join("fake-gh").into_os_string(),
            ),
        ];
        for (k, v) in &self.extra {
            pairs.retain(|(name, _)| name != k);
            pairs.push((k.clone(), v.clone()));
        }
        pairs
    }

    /// The CLI in-process at the fixed clock: (exit, stdout JSON or Null, stderr envelope or Null, stderr text).
    pub fn cli(&self, argv: &[&str]) -> (u8, Value, Value, String) {
        let now = Stamp::parse(SENT).expect("fixed clock");
        let argv: Vec<OsString> = argv.iter().map(OsString::from).collect();
        let mut counter = 0xA11CE_u64;
        let outcome = rexlead::run_with(
            &argv,
            &self.env(),
            Box::new(move || now),
            Box::new(move || {
                counter += 1;
                format!("{counter:016x}")
            }),
        );
        let out = if outcome.stdout.is_empty() {
            Value::Null
        } else {
            json::loads(&outcome.stdout, json::Options::default()).expect("stdout is JSON")
        };
        let last = outcome.stderr.lines().last().unwrap_or_default();
        let err = if last.starts_with('{') {
            json::loads(last, json::Options::default()).expect("the envelope is JSON")
        } else {
            Value::Null
        };
        (outcome.code, out, err, outcome.stderr)
    }

    /// The built `rexlead` binary as a separate process (wall clock), with this round's environment.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn binary(&self, argv: &[&str], extra_env: &[(&str, &OsString)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rexlead"));
        command.args(argv).env_clear();
        command.env("PATH", std::env::var_os("PATH").unwrap_or_default());
        for (k, v) in self.env_pairs() {
            command.env(k, v);
        }
        for (k, v) in extra_env {
            command.env(k, v);
        }
        command
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn run_binary(&self, argv: &[&str]) -> Output {
        self.binary(argv, &[]).output().expect("rexlead runs")
    }

    pub fn state(&self) -> Value {
        self.scratch.state("t1")
    }

    pub fn put(&self, record: &Value) {
        fs::create_dir_all(self.home()).expect("home");
        fs::write(
            self.scratch.record_path("t1"),
            json::dumps_indent(record) + "\n",
        )
        .expect("record");
    }

    /// Edits the record on disk.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn edit(&self, change: impl FnOnce(&mut Value)) {
        let mut record = self.state();
        change(&mut record);
        self.put(&record);
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    fn worktree_path(&self, role: &str) -> PathBuf {
        self.root()
            .join("home")
            .join(".worktrees")
            .join("repo")
            .join(format!("t1-{role}"))
    }

    /// A writer as `spawn --role <role> --agent <agent>` records it: a worktree on `team/t1-<role>` at the base.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn writer(&self, role: &str, agent: &str) -> PathBuf {
        let path = self.worktree_path(role);
        fs::create_dir_all(path.parent().expect("parent")).expect("worktrees");
        let branch = format!("team/t1-{role}");
        git(
            &self.repo,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                &branch,
                &path.display().to_string(),
                &self.base,
            ],
        );
        self.seat(role, agent, &path, Some(&branch), &self.base.clone());
        path
    }

    /// A read-only worker as `spawn --read-only --ref <commit>` records it: a detached checkout.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn reader(&self, role: &str, agent: &str, commit: &str) -> PathBuf {
        let path = self.worktree_path(role);
        fs::create_dir_all(path.parent().expect("parent")).expect("worktrees");
        git(
            &self.repo,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                &path.display().to_string(),
                commit,
            ],
        );
        self.seat(role, agent, &path, None, commit);
        path
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    fn seat(&self, role: &str, agent: &str, path: &Path, branch: Option<&str>, commit: &str) {
        let worker = j(&format!(
            r#"{{"agent": "{agent}", "model": null, "effort": null, "allow_all": true, "launch_mode": "allow-all", "window": "window:{role}",
                "block": "block:{role}", "worktree": {}, "branch": {}, "commit": "{commit}", "dispatches": [], "check": null}}"#,
            json::string(&path.display().to_string()),
            branch.map_or_else(|| "null".to_string(), json::string)
        ));
        self.edit(|r| set(r, &["workers", role], worker));
    }

    /// The developer, with one commit `x = 2` on its branch: the candidate.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn committed(&self) -> (PathBuf, String) {
        let worktree = self.writer("dev", "claude");
        fs::write(worktree.join("lib.py"), "x = 2\n").expect("lib.py");
        git(&worktree, &["commit", "-qam", "change"]);
        let tip = git(&worktree, &["rev-parse", "HEAD"]);
        (worktree, tip)
    }

    /// An `assign` of `role`: a dispatch sent at `sent_at`; its report holds the nonce line and `body` when given.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn dispatch(
        &self,
        role: &str,
        body: Option<&str>,
        sent_at: &str,
        fix: bool,
    ) -> (String, PathBuf) {
        let n = self.nonces.get() + 1;
        self.nonces.set(n);
        let nonce = format!("{n:016x}");
        let state = self.state();
        let count = at(&state, &["workers", role, "dispatches"])
            .as_array()
            .map_or(0, Vec::len);
        let reports = self.home().join("t1").join("reports");
        fs::create_dir_all(&reports).expect("reports");
        let report = reports.join(format!("{role}-{}-{}.md", count + 1, &nonce[8..]));
        if let Some(body) = body {
            fs::write(&report, format!("task-nonce: {nonce}\n\n{body}")).expect("report");
        }
        let worktree = at(&state, &["workers", role, "worktree"])
            .as_str()
            .expect("worktree")
            .to_string();
        let head = git(Path::new(&worktree), &["rev-parse", "HEAD"]);
        let mut dispatch = j(&format!(
            r#"{{"nonce": "{nonce}", "report": {}, "sent_at": "{sent_at}", "head": "{head}"}}"#,
            json::string(&report.display().to_string())
        ));
        if fix {
            set(&mut dispatch, &["fix"], Value::Bool(true));
        }
        self.edit(|r| {
            if let Some(list) = r
                .as_object_mut()
                .and_then(|o| o.get_mut("workers"))
                .and_then(Value::as_object_mut)
                .and_then(|w| w.get_mut(role))
                .and_then(Value::as_object_mut)
                .and_then(|w| w.get_mut("dispatches"))
                .and_then(Value::as_array_mut)
            {
                list.push(dispatch);
            }
        });
        (nonce, report)
    }

    /// A note file the lead wrote.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn note(&self, name: &str, text: &[u8]) -> String {
        let path = self.root().join(name);
        fs::write(&path, text).expect("note");
        path.display().to_string()
    }

    /// The ledger's entries.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn ledger(&self) -> Vec<Value> {
        at(&self.state(), &["ledger"])
            .as_array()
            .cloned()
            .unwrap_or_default()
    }
}

/// The value at `path` as a string, or "".
pub fn s<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    at(value, path).as_str().unwrap_or_default()
}
