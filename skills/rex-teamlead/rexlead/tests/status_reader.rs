//! The session-start team status end to end: the real
//! `hooks/rex-team-status.sh` in an installed plugin, the real
//! `build-rexlead.sh --locate --path` finding this build's `rexlead` in a warm
//! cache ([`support::installed_plugin`]), `rexlead --session-start-status`
//! reading task records as a non-owner, and a fake `rex` that logs each call.
//! Also the record boundary with the records' owner: a record `team up` and
//! `team spawn` write is read, never skipped as an older or unknown version.
//! Runs on macOS on Apple Silicon only, the one platform the bootstrap serves.

mod fake_rex;
mod support;

use fake_rex::{FakeRex, Fixture};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::Scratch;

const PREFIX: &str = "{\"additionalContext\": \"Session-start status — rex team: ";

/// A fake `rex` answering like the harness's: sessions `a` and `mute` exist,
/// `mute` cannot list its tabs, `a` lists dev, rev, tst and the caller's own
/// pane; dev is working after its assignment, rev finished before it.
const REX: &str = r#"
if [[ "$1" == ls ]]; then
  echo '{"sessions":[{"session_id":"session:a"},{"session_id":"session:mute"}]}'
elif [[ "$3" == session:mute ]]; then
  exit 1
elif [[ "$5" == *list_blocks* ]]; then
  echo '{"blocks":[{"block_id":"block:dev"},{"block_id":"block:rev"},{"block_id":"block:tst"},{"block_id":"block:me"}]}'
elif [[ "$5" == *block:dev* ]]; then
  echo '{"records":[{"state":"working","updated_at":"2026-01-01T07:00:00-05:00"}]}'
elif [[ "$5" == *block:rev* ]]; then
  echo '{"records":[{"state":"done","updated_at":"2026-01-01T11:00:00+00:00"}]}'
else
  exit 1
fi
"#;

struct Hook {
    scratch: Scratch,
    plugin: PathBuf,
    home: PathBuf,
    rex: PathBuf,
    log: PathBuf,
}

impl Hook {
    fn new(name: &str) -> Hook {
        let scratch = Scratch::new(name);
        let home = scratch.0.join("home");
        let plugin = support::installed_plugin(&scratch.0, &home, &["rex-team-status.sh"]);
        fs::create_dir_all(scratch.home()).expect("records directory");
        let rex = scratch.0.join("rex");
        let log = scratch.0.join("rex.log");
        let hook = Hook {
            scratch,
            plugin,
            home,
            rex,
            log,
        };
        hook.answer(REX);
        hook
    }

    /// Makes the fake `rex` log each argv, one line, then run `body`.
    fn answer(&self, body: &str) {
        let script = format!(
            "#!/bin/bash\nset -euo pipefail\nprintf '%s\\n' \"$*\" >> {}\n{body}",
            shell_quote(&self.log)
        );
        support::install_script(&self.rex, &script);
    }

    fn put(&self, name: &str, text: &str) {
        fs::write(self.scratch.home().join(name), text).expect("write a record");
    }

    /// The hook in a Rex lead's terminal (own pane `block:me`), its records under `state`.
    fn run_in(&self, state: &Path, extra: &[(&str, &str)]) -> Output {
        let _fork = fake_rex::spawning();
        let mut command = Command::new("bash");
        command
            .arg(self.plugin.join("hooks/rex-team-status.sh"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("REX_BLOCK", "block:me")
            .env("REX_TEAM_HOME", state)
            .env("REX_TEAM_REX_BIN", &self.rex);
        for (name, value) in extra {
            command.env(name, value);
        }
        command
            .stdin(Stdio::null())
            .output()
            .expect("run the status hook")
    }

    fn run(&self) -> Output {
        self.run_in(&self.scratch.home(), &[])
    }

    /// Each `rex` call: its subcommand, session and whether it asked for program status.
    fn calls(&self) -> Vec<String> {
        let Ok(text) = fs::read_to_string(&self.log) else {
            return Vec::new();
        };
        text.lines().map(str::to_string).collect()
    }
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
}

fn worker(agent: &str, block: &str) -> String {
    format!(
        r#"{{"agent":"{agent}","block":"{block}","dispatches":[{{"sent_at":"2026-01-01T11:30:00+00:00"}}]}}"#
    )
}

/// The harness's records: a mixed team, a dead session, a newer, an older,
/// a session Rex cannot list, and a broken file.
fn put_team(hook: &Hook) {
    hook.put(
        "alpha.json",
        &format!(
            r#"{{"schema_version":15,"session":"session:a","workers":{{"dev":{},"review":{},"test":{},"gone":{},"self":{}}}}}"#,
            worker("claude", "block:dev"),
            worker("codex", "block:rev"),
            worker("grok", "block:tst"),
            worker("codex", "block:gone"),
            worker("claude", "block:me"),
        ),
    );
    let one = |version: &str, session: &str| {
        format!(
            r#"{{"schema_version":{version},"session":"{session}","workers":{{"dev":{}}}}}"#,
            worker("claude", "block:dev")
        )
    };
    hook.put("dead.json", &one("15", "session:dead"));
    hook.put("newer.json", &one("99", "session:a"));
    hook.put("older.json", &one("11", "session:a"));
    hook.put("mute.json", &one("15", "session:mute"));
    hook.put("broken.json", "not json\n");
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("utf-8")
}

fn warnings(output: &Output) -> Vec<String> {
    text(&output.stderr).lines().map(str::to_string).collect()
}

/// Every path under `root` with its bytes, for a before/after comparison.
fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(root).expect("list") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            out.push((path.clone(), Vec::new()));
            out.extend(snapshot(&path));
        } else {
            out.push((path.clone(), fs::read(&path).expect("read")));
        }
    }
    out.sort();
    out
}

#[test]
fn a_record_the_owner_writes_is_read_by_the_session_start_reader_and_left_as_it_was() {
    let f = Fixture::new("status-reader");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let hook = Hook::new("status-owner");
    hook.answer("exit 1\n");
    let mut older = rexlead::json::loads(
        &fs::read_to_string(f.home().join("t1.json")).expect("the owner's record"),
        rexlead::json::Options { strict: false },
    )
    .expect("json");
    older = support::as_version(&older, 11);
    fs::write(f.home().join("old.json"), rexlead::json::dumps(&older)).expect("older record");
    let before = snapshot(&f.home());
    let output = hook.run_in(&f.home(), &[]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        warnings(&output),
        [
            "rex-team-status: old.json is an older record — run `team status --task old` to migrate it"
        ],
        "the reader warned about the owner's record"
    );
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}state unknown, `rex ls` gave no answer (1 recorded workers)\"}}\n")
    );
    assert_eq!(
        snapshot(&f.home()),
        before,
        "the reader wrote, locked or migrated"
    );
}

#[test]
fn the_roster_names_each_live_worker_once_rex_lists_its_tab() {
    let hook = Hook::new("status-roster");
    put_team(&hook);
    let output = hook.run();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!(
            "{PREFIX}alpha/dev (claude) working, alpha/review (codex) unknown, alpha/test (grok) unknown, \
             1 recorded worker(s) unknown, Rex did not list their tabs\"}}\n"
        )
    );
    assert_eq!(
        warnings(&output),
        [
            "rex-team-status: could not read broken.json (JSONDecodeError) — run `team status --task broken`",
            "rex-team-status: newer.json has an unknown schema_version — update coding-policy to list it",
            "rex-team-status: older.json is an older record — run `team status --task older` to migrate it",
        ]
    );
    let status = |block: &str| {
        format!(
            "do -s session:a -e return rex.block.call('com.superlogical.terminal', 'program_status', {{block_id = '{block}'}})"
        )
    };
    assert_eq!(
        hook.calls(),
        [
            "ls --json".to_string(),
            "do -s session:a -e return rex.session.list_blocks{}".to_string(),
            status("block:dev"),
            status("block:rev"),
            status("block:tst"),
            "do -s session:mute -e return rex.session.list_blocks{}".to_string(),
        ],
        "one ls, one tab list per session, one status per listed worker but the caller"
    );
}

#[test]
fn no_records_is_silent_and_asks_rex_nothing() {
    let hook = Hook::new("status-empty");
    hook.put("notes.txt", "not a record");
    let output = hook.run();
    assert_eq!(
        (output.status.code(), text(&output.stdout)),
        (Some(0), String::new())
    );
    assert_eq!(text(&output.stderr), "");
    let absent = hook.run_in(&hook.scratch.0.join("absent"), &[]);
    assert_eq!(text(&absent.stdout), "");
    assert!(hook.calls().is_empty());
}

#[test]
fn an_unreachable_rex_counts_every_accepted_worker() {
    let hook = Hook::new("status-down");
    put_team(&hook);
    hook.answer("exit 1\n");
    let output = hook.run();
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}state unknown, `rex ls` gave no answer (7 recorded workers)\"}}\n")
    );
    assert_eq!(hook.calls(), ["ls --json"]);
}

#[test]
fn a_symlink_fifo_or_directory_record_is_refused_and_the_rest_still_read() {
    let hook = Hook::new("status-refused");
    put_team(&hook);
    let state = hook.scratch.home();
    std::os::unix::fs::symlink(state.join("alpha.json"), state.join("link.json")).expect("link");
    fs::create_dir(state.join("dir.json")).expect("dir");
    let fifo = std::ffi::CString::new(state.join("fifo.json").as_os_str().as_encoded_bytes())
        .expect("path");
    // SAFETY: mkfifo reads a NUL-terminated path this test owns.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0, "mkfifo");
    let output = hook.run();
    assert!(
        text(&output.stdout).starts_with(&format!("{PREFIX}alpha/dev (claude) working, ")),
        "{}",
        text(&output.stdout)
    );
    let refused: Vec<String> = warnings(&output)
        .into_iter()
        .filter(|w| w.contains("dir.json") || w.contains("fifo.json") || w.contains("link.json"))
        .collect();
    assert_eq!(
        refused,
        [
            "rex-team-status: could not read dir.json (not a regular file) — run `team status --task dir`",
            "rex-team-status: could not read fifo.json (not a regular file) — run `team status --task fifo`",
            "rex-team-status: could not read link.json (a symbolic link, never followed) — run `team status --task link`",
        ]
    );
}

#[test]
fn no_record_or_rex_text_beyond_names_and_states_reaches_the_session() {
    let hook = Hook::new("status-inject");
    hook.put(
        "inject.json",
        &format!(
            r#"{{"schema_version":15,"session":"session:a","workers":{{"Dev":{},"ok":{},"odd":{},"zz":{}}}}}"#,
            worker("claude", "block:dev"),
            worker("x'y", "block:dev"),
            worker("codex", "block:x'); os.exit() --"),
            worker("grok", "block:rev"),
        ),
    );
    hook.put(
        "evil name;rm.json",
        &format!(
            r#"{{"schema_version":11,"session":"session:a","workers":{{"dev":{}}}}}"#,
            worker("claude", "block:dev")
        ),
    );
    hook.answer(
        r#"
if [[ "$1" == ls ]]; then
  echo '{"sessions":[{"session_id":"session:a"}]}'
elif [[ "$5" == *list_blocks* ]]; then
  echo '{"blocks":[{"block_id":"block:x'"'"'); os.exit() --"},{"block_id":"block:rev"}]}'
else
  echo '{"records":[{"state":"pwned \"text\"","updated_at":"2026-01-01T12:00:00+00:00"}]}'
fi
"#,
    );
    let output = hook.run();
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}inject/odd (codex) unknown, inject/zz (grok) unknown\"}}\n")
    );
    assert_eq!(
        warnings(&output),
        [
            "rex-team-status: evil name;rm.json is an older record — its name is no task name, so inspect or remove it by hand",
            "rex-team-status: inject.json names a task, role or agent that does not match [a-z][a-z0-9-]{0,40} — skipped; correct that name in the record, or remove the record if it is stale",
            "rex-team-status: inject.json names a task, role or agent that does not match [a-z][a-z0-9-]{0,40} — skipped; correct that name in the record, or remove the record if it is stale",
        ]
    );
    assert!(
        hook.calls().iter().all(|call| !call.contains("os.exit")),
        "a disallowed block id reached Lua: {:?}",
        hook.calls()
    );
    assert_eq!(hook.calls().len(), 3, "{:?}", hook.calls());
}

#[test]
fn every_rex_call_shares_one_budget_and_none_starts_once_it_is_spent() {
    let hook = Hook::new("status-budget");
    let one = |session: &str| {
        format!(
            r#"{{"schema_version":15,"session":"{session}","workers":{{"dev":{}}}}}"#,
            worker("claude", "block:dev")
        )
    };
    hook.put("first.json", &one("session:a"));
    hook.put("second.json", &one("session:b"));
    hook.answer(
        r#"
if [[ "$1" == ls ]]; then
  echo '{"sessions":[{"session_id":"session:a"},{"session_id":"session:b"}]}'
else
  exec sleep 30
fi
"#,
    );
    // A 6-second host deadline leaves the minimum one-second budget for every call together.
    let output = hook.run_in(
        &hook.scratch.home(),
        &[("SESSION_START_CHILD_DEADLINE_SEC", "6")],
    );
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}2 recorded worker(s) unknown, Rex did not list their tabs\"}}\n")
    );
    assert_eq!(
        hook.calls(),
        [
            "ls --json",
            "do -s session:a -e return rex.session.list_blocks{}"
        ],
        "a call started after the shared budget was spent"
    );
}

#[test]
fn python_reader_quirks_hold() {
    let hook = Hook::new("status-quirks");
    // A float 15.0 is the current version; a worker read before a failing one stays listed.
    hook.put(
        "quirks.json",
        r#"{"schema_version":15.0,"session":"session:a","workers":{
            "a-ok":{"agent":"claude","block":"block:dev","dispatches":[]},
            "b-bad":{"agent":"codex","block":"block:rev"}}}"#,
    );
    let output = hook.run();
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}quirks/a-ok (claude) working\"}}\n")
    );
    assert_eq!(
        warnings(&output),
        [
            "rex-team-status: could not read quirks.json (KeyError) — run `team status --task quirks`"
        ]
    );
}

#[test]
fn a_record_that_repeats_a_key_or_holds_nan_is_not_read_and_its_twin_is() {
    let hook = Hook::new("status-strict");
    let record = |session: &str, extra: &str| {
        format!(
            r#"{{"schema_version":15,{session}"session":"session:a",{extra}"workers":{{"dev":{}}}}}"#,
            worker("claude", "block:dev")
        )
    };
    hook.put("dup.json", &record(r#""session":"session:dead","#, ""));
    hook.put("nan.json", &record("", r#""x":NaN,"#));
    hook.put("twin.json", &record("", ""));
    let output = hook.run();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("{PREFIX}twin/dev (claude) working\"}}\n")
    );
    assert_eq!(
        warnings(&output),
        [
            "rex-team-status: could not read dup.json (ValueError) — run `team status --task dup`",
            "rex-team-status: could not read nan.json (ValueError) — run `team status --task nan`",
        ]
    );
}

#[test]
fn a_records_directory_that_cannot_be_listed_is_an_unknown_state() {
    let hook = Hook::new("status-locked");
    put_team(&hook);
    let state = hook.scratch.home();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o000)).expect("lock");
    let output = hook.run();
    fs::set_permissions(&state, fs::Permissions::from_mode(0o700)).expect("unlock");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!(
            "{PREFIX}state unknown, the task records could not be listed — check the permissions of the task records directory\"}}\n"
        )
    );
    assert_eq!(warnings(&output).len(), 1, "{:?}", warnings(&output));
    assert!(hook.calls().is_empty());
}

/// The cold status line: no rexlead is built for this plugin version.
const COLD: &str = "state unknown, no usable rexlead for this plugin version — run any `rex-team.sh` command once to build it, then start a new session";

/// The hook with an empty cache `HOME` and a `cargo` sentinel first on `PATH`:
/// its output, the sentinel's marker and the cache home.
fn run_cold(hook: &Hook) -> (Output, PathBuf, PathBuf) {
    let cold_home = hook.scratch.0.join("cold home");
    fs::create_dir_all(&cold_home).expect("cold home");
    let sentinel = hook.scratch.0.join("sentinel bin");
    fs::create_dir_all(&sentinel).expect("sentinel dir");
    let marker = hook.scratch.0.join("cargo-ran");
    support::install_script(
        &sentinel.join("cargo"),
        &format!(
            "#!/bin/bash\nset -euo pipefail\ntouch {}\nexit 1\n",
            shell_quote(&marker)
        ),
    );
    let path = format!("{}:/usr/bin:/bin", sentinel.display());
    let output = hook.run_in(
        &hook.scratch.home(),
        &[("HOME", &cold_home.display().to_string()), ("PATH", &path)],
    );
    (output, marker, cold_home)
}

#[test]
fn with_no_rexlead_built_a_terminal_with_records_sees_an_unknown_state_and_nothing_builds() {
    let hook = Hook::new("status-cold");
    put_team(&hook);
    let (output, marker, cold_home) = run_cold(&hook);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), format!("{PREFIX}{COLD}\"}}\n"));
    let quoted = Command::new("bash")
        .args(["-c", r#"printf 'bash %q --locate' "$1""#, "_"])
        .arg(hook.plugin.join("skills/rex-teamlead/build-rexlead.sh"))
        .output()
        .expect("bash");
    let diagnose = text(&quoted.stdout);
    assert!(diagnose.contains("installed\\ plugin"), "{diagnose}");
    assert_eq!(
        warnings(&output),
        [format!(
            "rex-team-status: no usable rexlead is built for this plugin version — run `{diagnose}` to see why"
        )],
        "the diagnostic is one copyable command for the spaced install path"
    );
    assert!(!marker.exists(), "the session-start path ran cargo");
    assert!(hook.calls().is_empty(), "the cold path asked Rex");
    assert_eq!(
        fs::read_dir(&cold_home).expect("list").count(),
        0,
        "the cold path created a cache"
    );
}

#[test]
fn a_record_whose_metadata_is_denied_still_counts_on_the_cold_path() {
    let hook = Hook::new("status-cold-acl");
    let record = hook.scratch.home().join("alpha.json");
    hook.put(
        "alpha.json",
        &format!(
            r#"{{"schema_version":15,"session":"session:a","workers":{{"dev":{}}}}}"#,
            worker("codex", "block:dev")
        ),
    );
    let user = text(&Command::new("id").arg("-un").output().expect("id").stdout);
    let acl = format!("{} deny readattr", user.trim());
    let chmod = |args: &[&str]| {
        let done = Command::new("/bin/chmod")
            .args(args)
            .arg(&record)
            .status()
            .expect("chmod");
        assert!(done.success(), "chmod {args:?}");
    };
    // A file ACL hides the record's metadata from stat while its name stays listed.
    chmod(&["+a", &acl]);
    let hidden = fs::symlink_metadata(&record).is_err();
    let (output, marker, _) = run_cold(&hook);
    chmod(&["-N"]);
    assert!(hidden, "the ACL did not hide the record's metadata");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), format!("{PREFIX}{COLD}\"}}\n"));
    assert!(!marker.exists(), "the session-start path ran cargo");
    assert!(hook.calls().is_empty(), "the cold path asked Rex");
}

#[test]
#[cfg(debug_assertions)]
fn a_panic_in_the_status_mode_prints_no_dump_and_reads_as_an_unknown_state() {
    let hook = Hook::new("status-panic");
    put_team(&hook);
    let output = hook.run_in(&hook.scratch.home(), &[("REXLEAD_TEST_STATUS_PANIC", "1")]);
    let stderr = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        text(&output.stdout).contains("state unknown"),
        "{}",
        text(&output.stdout)
    );
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        stderr
            .lines()
            .all(|line| line.starts_with("rex-team-status:")),
        "{stderr}"
    );
}
