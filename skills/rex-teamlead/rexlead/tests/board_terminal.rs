//! The board's two documented terminal commands (references/board.md), run
//! as written through the real `board-view.sh` and the built `rexlead`
//! board, with a real `less` on a pseudo-terminal. Ported from
//! test_board.py Terminal. The view runs from a scratch skill directory
//! whose `rex-team.sh` execs the built binary, so no build or cache is
//! involved; the launcher has its own suite (tests/test_rex_team_launcher.sh).

mod support;

use rexlead::json::{self, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use support::{Scratch, j};

/// Milliseconds one pty poll may wait before the pager counts as hung; a guard, never an assertion.
const PTY_READ_GUARD_MS: i32 = 30_000;

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the skill directory")
        .to_path_buf()
}

/// The command references/board.md documents on the line matching `wanted`, as written.
fn documented_line(wanted: impl Fn(&str) -> Option<String>, what: &str) -> String {
    let doc = fs::read_to_string(skill_dir().join("references/board.md")).expect("board.md");
    doc.lines()
        .find_map(wanted)
        .unwrap_or_else(|| panic!("references/board.md no longer documents the {what}"))
}

/// What `watch --exec --no-color --errexit` runs on every refresh in the live tab.
fn watched() -> String {
    documented_line(
        |line| {
            let rest = line
                .trim_start()
                .strip_prefix("watch --exec --no-color --errexit ")?;
            (rest == r#"bash "$VIEW" live "$PROJECT""#).then(|| rest.to_string())
        },
        r#"watched command `bash "$VIEW" live "$PROJECT"`"#,
    )
}

fn pager_line() -> String {
    documented_line(
        |line| {
            (line == r#"bash "$VIEW" page "$PROJECT" "${COLUMNS:-80}""#).then(|| line.to_string())
        },
        r#"pager line `bash "$VIEW" page ...`"#,
    )
}

fn git(args: &[&str], cwd: &Path) {
    let done = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run git");
    assert!(done.status.success(), "git {args:?}");
}

struct View {
    scratch: Scratch,
    repo: String,
    view: PathBuf,
}

impl View {
    /// A project `proj` with task `t` in development, and the view beside a launcher shim.
    fn new(name: &str) -> View {
        let scratch = Scratch::new(name);
        let proj = scratch.0.join("proj");
        fs::create_dir_all(&proj).expect("proj");
        git(&["init", "-q", "-b", "main"], &proj);
        git(
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.com",
                "commit",
                "-q",
                "--allow-empty",
                "-m",
                "init",
            ],
            &proj,
        );
        let repo = fs::canonicalize(&proj)
            .expect("canonical")
            .display()
            .to_string();
        let skill = scratch.0.join("skill");
        fs::create_dir_all(&skill).expect("skill dir");
        let view = skill.join("board-view.sh");
        fs::copy(skill_dir().join("board-view.sh"), &view).expect("copy board-view.sh");
        let launcher = skill.join("rex-team.sh");
        fs::write(
            &launcher,
            format!(
                "#!/bin/bash\nexec {} \"$@\"\n",
                json::string(env!("CARGO_BIN_EXE_rexlead"))
            ),
        )
        .expect("launcher shim");
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).expect("chmod");
        fs::create_dir_all(scratch.home()).expect("home");
        let mut record = j(&format!(
            r#"{{"schema_version": 13, "task": "t", "repo": {}, "base": "abc", "session": "session:s-t", "workers": {{}},
                "retros": [], "lead_session": null, "attention": [], "stows": [], "ledger": [], "diagnoses": []}}"#,
            json::string(&repo)
        ));
        support::set(
            &mut record,
            &["workers", "dev"],
            j(
                r#"{"agent": "claude", "window": "window:1", "block": "block:1", "worktree": "/tmp/w", "commit": "abc", "branch": "b",
                  "dispatches": [{"nonce": "n1", "report": "/tmp/r1.md", "sent_at": "2026-12-07T12:01:00+00:00"}], "allow_all": true, "launch_mode": "allow-all"}"#,
            ),
        );
        fs::write(scratch.home().join("t.json"), json::dumps(&record)).expect("record");
        View {
            scratch,
            repo,
            view,
        }
    }

    fn env(&self, columns: &str, project: Option<&str>) -> BTreeMap<String, String> {
        let mut env = BTreeMap::new();
        env.insert(
            "PATH".to_string(),
            std::env::var("PATH").unwrap_or_default(),
        );
        env.insert(
            "HOME".to_string(),
            self.scratch.0.join("h").display().to_string(),
        );
        env.insert(
            "REX_TEAM_HOME".to_string(),
            self.scratch.home().display().to_string(),
        );
        env.insert("VIEW".to_string(), self.view.display().to_string());
        env.insert(
            "PROJECT".to_string(),
            project.unwrap_or(&self.repo).to_string(),
        );
        env.insert("COLUMNS".to_string(), columns.to_string());
        // The real PATH may hold the operator's openusage: the board must read none.
        env.insert(
            "REX_TEAM_OPENUSAGE_BIN".to_string(),
            self.scratch.0.join("no-openusage").display().to_string(),
        );
        env
    }

    fn run(&self, line: &str, env: &BTreeMap<String, String>) -> (i32, String, String) {
        let done = Command::new("bash")
            .args(["-c", line])
            .env_clear()
            .envs(env)
            .stdin(Stdio::null())
            .output()
            .expect("bash");
        (
            done.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&done.stdout).into_owned(),
            String::from_utf8_lossy(&done.stderr).into_owned(),
        )
    }
}

fn widest(text: &str) -> usize {
    text.lines().map(|l| l.chars().count()).max().unwrap_or(0)
}

/// test_board.py Terminal.test_the_documented_watch_command_renders_markdown_at_the_pane_width
#[test]
fn test_the_documented_watch_command_renders_markdown_at_the_pane_width() {
    let v = View::new("view-watch");
    let line = watched();
    // `watch` exports COLUMNS to the command it runs.
    for (columns, wide) in [("30", 40), ("44", 44), ("900", 500)] {
        let (code, out, err) = v.run(&line, &v.env(columns, None));
        assert_eq!((code, err.as_str()), (0, ""), "{columns}");
        let lines: Vec<&str> = out.lines().collect();
        assert!(lines[0].starts_with("BOARD proj"), "{columns}");
        let develop = lines
            .iter()
            .position(|l| *l == "DEVELOP (1)")
            .expect("a DEVELOP heading");
        assert!(lines[develop + 1].contains("[*] t"), "{columns}");
        assert_eq!(widest(&out), wide, "{columns}");
    }
}

/// test_board.py Terminal.test_the_documented_pager_line_reads_the_whole_board_at_any_pane_width
#[test]
fn test_the_documented_pager_line_reads_the_whole_board_at_any_pane_width() {
    let v = View::new("view-pager");
    let line = pager_line();
    // Off a terminal, less passes the page through; `bash -c` with COLUMNS set expands it as a shell would.
    for (columns, wide) in [("30", 40), ("57", 57), ("900", 500)] {
        let (code, out, err) = v.run(&line, &v.env(columns, None));
        assert_eq!((code, err.as_str()), (0, ""), "{columns}");
        assert!(out.starts_with("BOARD proj"), "{columns}");
        assert_eq!(widest(&out), wide, "{columns}");
    }
}

/// Every entry under `root` with its size and modification time.
fn snapshot(root: &Path) -> Vec<(PathBuf, u64, i128)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("list").filter_map(Result::ok) {
            let info = fs::symlink_metadata(entry.path()).expect("lstat");
            let modified = info
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos() as i128);
            out.push((entry.path(), info.len(), modified));
            if info.is_dir() {
                stack.push(entry.path());
            }
        }
    }
    out.sort();
    out
}

/// Reads `master` until `until` shows (or to the end with `None`); false when a read waited past the guard.
fn pump(master: &mut fs::File, shown: &mut Vec<u8>, until: Option<&[u8]>) -> bool {
    let mut chunk = [0u8; 65536];
    loop {
        if let Some(until) = until
            && shown.windows(until.len()).any(|w| w == until)
        {
            return true;
        }
        let mut poll = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd for the duration of the call.
        if unsafe { libc::poll(&raw mut poll, 1, PTY_READ_GUARD_MS) } <= 0 {
            return false;
        }
        match master.read(&mut chunk) {
            // EIO once the child side has closed.
            Ok(0) | Err(_) => return true,
            Ok(n) => shown.extend_from_slice(&chunk[..n]),
        }
    }
}

/// Runs `bash -c <line>` on a 24x80 pty, types `keys` once `ready` shows: (exit code, everything shown).
fn drive_pager(
    line: &str,
    env: &BTreeMap<String, String>,
    cwd: &Path,
    keys: &[u8],
    ready: &[u8],
) -> (i32, String) {
    let mut master_fd: libc::c_int = -1;
    let mut slave_fd: libc::c_int = -1;
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty writes two descriptors; the name and termios pointers may be null.
    let opened = unsafe {
        libc::openpty(
            &raw mut master_fd,
            &raw mut slave_fd,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &raw mut size,
        )
    };
    assert_eq!(opened, 0, "openpty");
    // SAFETY: openpty returned these descriptors and nothing else owns them.
    let (master, slave) = unsafe {
        (
            OwnedFd::from_raw_fd(master_fd),
            OwnedFd::from_raw_fd(slave_fd),
        )
    };
    let mut command = Command::new("bash");
    command
        .args(["-c", line])
        .env_clear()
        .envs(env)
        .current_dir(cwd)
        .stdin(Stdio::from(slave.try_clone().expect("dup")))
        .stdout(Stdio::from(slave.try_clone().expect("dup")))
        .stderr(Stdio::from(slave.try_clone().expect("dup")));
    // SAFETY: setsid and ioctl are async-signal-safe; the closure allocates nothing.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() < 0 || libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = command.spawn().expect("bash on the pty");
    drop(command);
    drop(slave);
    let mut master = fs::File::from(master);
    let mut shown = Vec::new();
    let saw = pump(&mut master, &mut shown, Some(ready));
    if saw && shown.windows(ready.len()).any(|w| w == ready) {
        master.write_all(keys).expect("type the keys");
    }
    pump(&mut master, &mut shown, None);
    drop(master);
    let status = child.wait().expect("bash exits");
    (
        status.code().unwrap_or(-1),
        String::from_utf8_lossy(&shown).into_owned(),
    )
}

/// test_board.py Terminal.test_the_pager_writes_nothing_whatever_the_callers_pager_settings
#[test]
fn test_the_pager_writes_nothing_whatever_the_callers_pager_settings() {
    // A real less on a pty searches and quits. Case `history` points only LESSHISTFILE into the sandbox;
    // case `hostile` adds a lesskey `#env`, which outranks the environment, and an input preprocessor.
    let found = Command::new("sh")
        .args(["-c", "command -v less"])
        .output()
        .expect("sh");
    assert!(
        found.status.success(),
        "less is not on PATH — install less to run the pager test"
    );
    let v = View::new("view-pager-writes");
    let line = pager_line();
    for case in ["history", "hostile"] {
        let sandbox = v.scratch.0.join(format!("pager-{case}"));
        fs::create_dir_all(&sandbox).expect("sandbox");
        let mut env = v.env("80", None);
        env.insert("TERM".to_string(), "xterm".to_string());
        env.insert(
            "LESSHISTFILE".to_string(),
            sandbox.join("hist").display().to_string(),
        );
        if case == "hostile" {
            fs::write(
                sandbox.join("lesskey"),
                format!(
                    "#env\nLESSHISTFILE={}\nLESSSECURE=0\n",
                    sandbox.join("keyhist").display()
                ),
            )
            .expect("lesskey");
            let pre = sandbox.join("pre.sh");
            fs::write(
                &pre,
                format!(
                    "#!/bin/sh\ntouch {}\ncat\n",
                    sandbox.join("preprocessed").display()
                ),
            )
            .expect("pre.sh");
            fs::set_permissions(&pre, fs::Permissions::from_mode(0o755)).expect("chmod");
            env.insert(
                "LESSKEYIN".to_string(),
                sandbox.join("lesskey").display().to_string(),
            );
            env.insert("LESSOPEN".to_string(), format!("|-{} %s", pre.display()));
            env.insert(
                "LESSSECURE_ALLOW".to_string(),
                "history,logfile,lessopen".to_string(),
            );
        }
        let before = snapshot(&sandbox);
        let (code, shown) = drive_pager(&line, &env, &sandbox, b"/DEVELOP\rq", b"BOARD proj");
        assert!(shown.contains("BOARD proj"), "{case}: {shown}");
        assert_eq!(code, 0, "{case}");
        assert_eq!(snapshot(&sandbox), before, "{case}");
    }
}

/// test_board.py Terminal.test_a_failed_board_fails_both_documented_commands_with_nothing_shown
#[test]
fn test_a_failed_board_fails_both_documented_commands_with_nothing_shown() {
    let v = View::new("view-failed");
    let nowhere = v.scratch.0.join("nowhere").display().to_string();
    for line in [watched(), pager_line()] {
        let (code, out, err) = v.run(&line, &v.env("80", Some(&nowhere)));
        assert_eq!((code, out.as_str()), (1, ""), "{line}");
        let envelope: Value =
            json::loads(&err, json::Options::default()).expect("one JSON envelope");
        assert_eq!(support::code(&envelope), "project_unresolved", "{line}");
    }
}
