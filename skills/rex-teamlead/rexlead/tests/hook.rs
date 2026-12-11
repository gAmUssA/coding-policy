//! The lead's Stop gate (`rexlead::hook`). Records are built in a temporary
//! REX_TEAM_HOME; no Rex, no agent and no clock are involved.

mod support;

use rexlead::context::Env;
use rexlead::hook;
use rexlead::json::{self, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use support::{Scratch, at, j};

const LEAD: &str = "session:01a1b968-0000-7000-8000-000000000001";
const EARLY: &str = "2026-11-07T12:00:00+00:00";
const LATE: &str = "2026-11-07T13:00:00+00:00";

struct Gate {
    scratch: Scratch,
}

impl Gate {
    fn new(name: &str) -> Gate {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.home()).expect("home");
        Gate { scratch }
    }

    fn home(&self) -> PathBuf {
        self.scratch.home()
    }

    fn mark(&self, session: &str) {
        fs::create_dir_all(self.home().join("leads")).expect("leads");
        let bare = session.strip_prefix("session:").unwrap_or(session);
        fs::write(self.home().join("leads").join(bare), "schema_version: 1\n").expect("marker");
    }

    fn write(&self, rec: &Value) {
        let task = at(rec, &["task"]).as_str().expect("task").to_string();
        fs::write(self.home().join(format!("{task}.json")), json::dumps(rec)).expect("record");
    }

    fn raw(&self, name: &str, text: &[u8]) {
        fs::write(self.home().join(name), text).expect("file");
    }

    fn delivered(&self, nonce: &str) -> PathBuf {
        self.scratch.file(
            &format!("done-{nonce}.md"),
            format!("task-nonce: {nonce}\n\nbody\n").as_bytes(),
        )
    }

    fn undelivered(&self) -> PathBuf {
        self.scratch.0.join("missing.md")
    }

    fn note(&self, at_: &str) -> Value {
        let path = self.scratch.file("note.md", b"handoff\n");
        j(&format!(
            r#"{{"id": "s1", "path": {}, "sha256": "{}", "at": "{at_}"}}"#,
            json::string(&path.display().to_string()),
            support::sha256(b"handoff\n")
        ))
    }

    fn env(&self, session: Option<&str>, extra: &[(&str, &str)]) -> Env {
        let mut pairs: Vec<(String, String)> =
            vec![("REX_TEAM_HOME".into(), self.home().display().to_string())];
        if let Some(session) = session {
            pairs.push(("REX_SESSION".into(), session.into()));
        }
        pairs.extend(extra.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        Env::of(pairs)
    }

    /// (stdout as JSON or Null, stderr).
    fn run(&self, session: Option<&str>, stdin: &[u8], extra: &[(&str, &str)]) -> (Value, String) {
        let verdict = hook::run(stdin, &self.env(session, extra));
        let out = if verdict.stdout.is_empty() {
            Value::Null
        } else {
            json::loads(&verdict.stdout, json::Options::default()).expect("one JSON line")
        };
        (out, verdict.stderr)
    }

    fn gate(&self) -> Value {
        self.run(Some(LEAD), b"{}", &[]).0
    }
}

fn record(
    task: &str,
    lead: Option<&str>,
    dispatches: Vec<Value>,
    attention: Vec<Value>,
    stows: Vec<Value>,
) -> Value {
    let mut rec = j(&format!(
        r#"{{"schema_version": 7, "task": "{task}", "repo": "/r", "base": "b", "session": "session:team",
            "workers": {{"dev": {{"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c", "dispatches": []}}}},
            "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": null}}"#
    ));
    support::set(
        &mut rec,
        &["workers", "dev", "dispatches"],
        Value::Array(dispatches),
    );
    support::set(&mut rec, &["attention"], Value::Array(attention));
    support::set(&mut rec, &["stows"], Value::Array(stows));
    support::set(&mut rec, &["lead_session"], Value::from(lead));
    rec
}

fn bound(dispatches: Vec<Value>) -> Value {
    record("t1", Some(LEAD), dispatches, vec![], vec![])
}

fn dispatch(report: &Path, sent: &str) -> Value {
    j(&format!(
        r#"{{"nonce": "n1", "report": {}, "sent_at": "{sent}"}}"#,
        json::string(&report.display().to_string())
    ))
}

fn obligation(at_: &str) -> Value {
    j(&format!(
        r#"{{"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{at_}", "resolved_at": null, "resolution": null}}"#
    ))
}

fn decision(out: &Value) -> &str {
    at(out, &["decision"]).as_str().unwrap_or_default()
}

fn reason(out: &Value) -> String {
    at(out, &["reason"])
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// test_supervision_hook.py Gate.test_a_worker_with_no_delivered_report_blocks_the_bound_lead
#[test]
fn test_a_worker_with_no_delivered_report_blocks_the_bound_lead() {
    let g = Gate::new("g1");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    let out = g.gate();
    assert_eq!(decision(&out), "block");
    assert!(reason(&out).contains("task t1: no delivered report from dev"));
}

/// test_supervision_hook.py Gate.test_a_delivered_report_and_nothing_open_lets_the_lead_stop
#[test]
fn test_a_delivered_report_and_nothing_open_lets_the_lead_stop() {
    let g = Gate::new("g2");
    g.write(&bound(vec![dispatch(&g.delivered("n1"), EARLY)]));
    assert_eq!(g.gate(), Value::Null);
}

/// test_supervision_hook.py Gate.test_an_open_obligation_blocks_and_names_the_command_that_lists_it
#[test]
fn test_an_open_obligation_blocks_and_names_the_command_that_lists_it() {
    let g = Gate::new("g3");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.delivered("n1"), EARLY)],
        vec![obligation(EARLY)],
        vec![],
    ));
    assert!(reason(&g.gate()).contains("1 open obligation(s) in `team attention --task t1`"));
}

/// test_supervision_hook.py Gate.test_a_resolved_obligation_does_not_block
#[test]
fn test_a_resolved_obligation_does_not_block() {
    let g = Gate::new("g4");
    let mut done = obligation(EARLY);
    support::set(&mut done, &["resolved_at"], Value::str(LATE));
    support::set(&mut done, &["resolution"], Value::str("recovered"));
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.delivered("n1"), EARLY)],
        vec![done],
        vec![],
    ));
    assert_eq!(g.gate(), Value::Null);
}

/// test_supervision_hook.py Gate.test_a_stowed_note_newer_than_everything_open_releases_the_lead
#[test]
fn test_a_stowed_note_newer_than_everything_open_releases_the_lead() {
    let g = Gate::new("g5");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![obligation(EARLY)],
        vec![g.note(LATE)],
    ));
    assert_eq!(g.gate(), Value::Null);
}

/// test_supervision_hook.py Gate.test_a_stowed_note_that_changed_or_vanished_releases_nothing
#[test]
fn test_a_stowed_note_that_changed_or_vanished_releases_nothing() {
    let g = Gate::new("g6");
    let stow = g.note(LATE);
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![stow.clone()],
    ));
    let path = PathBuf::from(at(&stow, &["path"]).as_str().expect("path"));
    fs::write(&path, "edited\n").expect("edit");
    assert_eq!(decision(&g.gate()), "block");
    fs::remove_file(&path).expect("remove");
    assert_eq!(decision(&g.gate()), "block");
}

/// test_supervision_hook.py Gate.test_every_version_from_the_first_the_gate_reads_up_to_the_current_one_is_gated
#[test]
fn test_every_version_from_the_first_the_gate_reads_up_to_the_current_one_is_gated() {
    let g = Gate::new("g7");
    for version in hook::FIRST_VERSION..=rexlead::schema::SCHEMA_VERSION {
        let mut rec = bound(vec![dispatch(&g.undelivered(), EARLY)]);
        support::set(&mut rec, &["schema_version"], Value::int(version));
        g.write(&rec);
        assert_eq!(decision(&g.gate()), "block", "{version}");
    }
}

/// test_supervision_hook.py Gate.test_a_record_of_another_version_is_no_usable_state
#[test]
fn test_a_record_of_another_version_is_no_usable_state() {
    let g = Gate::new("g8");
    for version in [3, 6, 16] {
        let mut rec = bound(vec![dispatch(&g.undelivered(), EARLY)]);
        support::set(&mut rec, &["schema_version"], Value::int(version));
        g.write(&rec);
        let (out, err) = g.run(Some(LEAD), b"{}", &[]);
        assert_eq!(out, Value::Null, "{version}");
        assert_eq!(err.contains("newer plugin"), version == 16, "{version}");
    }
}

/// test_supervision_hook.py Gate.test_a_stowed_note_older_than_an_open_assignment_does_not_release
#[test]
fn test_a_stowed_note_older_than_an_open_assignment_does_not_release() {
    let g = Gate::new("g9");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), LATE)],
        vec![],
        vec![g.note(EARLY)],
    ));
    assert_eq!(decision(&g.gate()), "block");
}

/// test_supervision_hook.py Gate.test_a_session_that_is_not_the_bound_lead_is_never_gated
#[test]
fn test_a_session_that_is_not_the_bound_lead_is_never_gated() {
    let g = Gate::new("g10");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    assert_eq!(
        g.run(Some("session:someone-else"), b"{}", &[]).0,
        Value::Null
    );
    assert_eq!(g.run(None, b"{}", &[]).0, Value::Null);
}

/// test_supervision_hook.py Gate.test_the_binding_ignores_the_session_prefix
#[test]
fn test_the_binding_ignores_the_session_prefix() {
    let g = Gate::new("g11");
    let bare = LEAD.strip_prefix("session:").expect("prefix");
    g.write(&record(
        "t1",
        Some(bare),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![],
    ));
    assert_eq!(decision(&g.gate()), "block");
}

/// test_supervision_hook.py Gate.test_an_unbound_record_is_never_gated
#[test]
fn test_an_unbound_record_is_never_gated() {
    let g = Gate::new("g12");
    g.write(&record(
        "t1",
        None,
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![],
    ));
    assert_eq!(g.gate(), Value::Null);
}

/// test_supervision_hook.py Gate.test_the_gate_blocks_once_per_handoff_chain
#[test]
fn test_the_gate_blocks_once_per_handoff_chain() {
    let g = Gate::new("g13");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    assert_eq!(
        g.run(Some(LEAD), br#"{"stop_hook_active": true}"#, &[]).0,
        Value::Null
    );
}

/// test_supervision_hook.py Gate.test_two_bound_tasks_are_both_named
#[test]
fn test_two_bound_tasks_are_both_named() {
    let g = Gate::new("g14");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![],
    ));
    g.write(&record(
        "t2",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![],
    ));
    let text = reason(&g.gate());
    assert!(
        text.contains("task t1") && text.contains("task t2"),
        "{text}"
    );
}

/// test_supervision_hook.py Gate.test_an_unreadable_record_holds_a_lead_in_rex_once_and_names_it
#[test]
fn test_an_unreadable_record_holds_a_lead_in_rex_once_and_names_it() {
    let g = Gate::new("g15");
    g.mark(LEAD);
    g.raw("broken.json", b"{not json");
    g.write(&bound(vec![dispatch(&g.delivered("n1"), EARLY)]));
    let out = g.gate();
    assert_eq!(decision(&out), "block");
    assert!(reason(&out).contains("could not read broken"));
    assert_eq!(
        g.run(Some(LEAD), br#"{"stop_hook_active": true}"#, &[]).0,
        Value::Null
    );
}

/// A record that repeats a key is unreadable, never read by its last value; without the repeat it is read.
#[test]
fn a_record_with_a_duplicate_key_is_unreadable() {
    let g = Gate::new("duplicate");
    g.mark(LEAD);
    let text = json::dumps(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    g.raw("t1.json", text.as_bytes());
    assert!(reason(&g.gate()).contains("no delivered report from dev"));
    let repeated = text.replacen('{', r#"{"lead_session": "session:other", "#, 1);
    g.raw("t1.json", repeated.as_bytes());
    let out = g.gate();
    assert_eq!(decision(&out), "block");
    assert!(reason(&out).contains("could not read t1"), "{out:?}");
    assert!(!reason(&out).contains("no delivered report"), "{out:?}");
}

/// test_supervision_hook.py Gate.test_an_unreadable_record_never_holds_a_terminal_outside_rex
#[test]
fn test_an_unreadable_record_never_holds_a_terminal_outside_rex() {
    let g = Gate::new("g16");
    g.raw("broken.json", b"{not json");
    assert_eq!(g.run(None, b"{}", &[]).0, Value::Null);
}

/// test_supervision_hook.py Gate.test_a_report_path_that_is_a_directory_holds_only_that_task_and_the_rest_still_gate
#[test]
fn test_a_report_path_that_is_a_directory_holds_only_that_task_and_the_rest_still_gate() {
    let g = Gate::new("g17");
    g.mark(LEAD);
    let folder = g.scratch.0.join("adir");
    fs::create_dir_all(&folder).expect("dir");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&folder, EARLY)],
        vec![],
        vec![],
    ));
    g.write(&record(
        "t2",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![],
    ));
    let text = reason(&g.gate());
    assert!(
        text.contains("task t2: no delivered report from dev")
            && text.contains("could not read t1"),
        "{text}"
    );
}

/// test_supervision_hook.py Gate.test_a_dispatch_of_the_wrong_shape_is_unreadable_not_a_crash
#[test]
fn test_a_dispatch_of_the_wrong_shape_is_unreadable_not_a_crash() {
    let g = Gate::new("g18");
    g.mark(LEAD);
    g.write(&bound(vec![Value::str("not a dispatch")]));
    assert!(reason(&g.gate()).contains("could not read t1"));
}

/// test_supervision_hook.py Gate.test_a_failure_inside_the_gate_holds_a_marked_lead_once_and_nobody_else
/// Python fails the read of a closed stream (ValueError); here undecodable Stop input fails inside the gate (UnicodeDecodeError).
#[test]
fn test_a_failure_inside_the_gate_holds_a_marked_lead_once_and_nobody_else() {
    let g = Gate::new("g19");
    g.mark(LEAD);
    let (out, err) = g.run(Some(LEAD), b"\xff", &[]);
    assert_eq!(decision(&out), "block");
    assert!(reason(&out).contains("UnicodeDecodeError") && err.contains("UnicodeDecodeError"));
    assert_eq!(g.run(None, b"\xff", &[]).0, Value::Null);
    assert_eq!(
        g.run(Some(LEAD), b"\xff", &[("REX_TEAM_ROLE", "dev")]).0,
        Value::Null
    );
}

/// test_supervision_hook.py Gate.test_a_rex_terminal_no_up_marked_is_never_held_by_an_unreadable_record_or_a_failure
#[test]
fn test_a_rex_terminal_no_up_marked_is_never_held_by_an_unreadable_record_or_a_failure() {
    let g = Gate::new("g20");
    g.raw("broken.json", b"{not json");
    g.write(&bound(vec![dispatch(&g.delivered("n1"), EARLY)]));
    assert_eq!(g.gate(), Value::Null);
    g.raw("deep.json", "[".repeat(100_000).as_bytes());
    assert_eq!(g.gate(), Value::Null);
}

/// test_supervision_hook.py Gate.test_a_marker_that_is_empty_of_another_version_or_not_text_marks_nothing
#[test]
fn test_a_marker_that_is_empty_of_another_version_or_not_text_marks_nothing() {
    let g = Gate::new("g21");
    g.raw("broken.json", b"{not json");
    fs::create_dir_all(g.home().join("leads")).expect("leads");
    let marker = g
        .home()
        .join("leads")
        .join(LEAD.strip_prefix("session:").expect("prefix"));
    for content in [
        &b""[..],
        b"schema_version: 2\n",
        b"schema_version: 1",
        b"\xff\xfe",
        b"leader\n",
    ] {
        fs::write(&marker, content).expect("marker");
        assert_eq!(g.gate(), Value::Null, "{content:?}");
    }
    fs::write(&marker, "schema_version: 1\n").expect("marker");
    assert_eq!(decision(&g.gate()), "block");
}

/// test_supervision_hook.py Gate.test_a_marker_for_another_terminal_marks_nothing_and_an_odd_session_id_has_no_marker
#[test]
fn test_a_marker_for_another_terminal_marks_nothing_and_an_odd_session_id_has_no_marker() {
    let g = Gate::new("g22");
    g.mark("session:somebody-else");
    g.raw("broken.json", b"{not json");
    assert_eq!(g.gate(), Value::Null);
    for odd in ["session:../etc", "session:a b", "session:"] {
        assert!(
            !rexlead::markers::marked_lead(&g.env(Some(odd), &[])),
            "{odd}"
        );
    }
}

/// test_supervision_hook.py Gate.test_a_rex_worker_is_never_held_by_an_unreadable_record_or_an_open_round
#[test]
fn test_a_rex_worker_is_never_held_by_an_unreadable_record_or_an_open_round() {
    let g = Gate::new("g23");
    g.mark(LEAD);
    g.raw("broken.json", b"{not json");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    let worker = [("REX_TEAM_ROLE", "dev"), ("REX_TEAM_TASK", "t1")];
    assert_eq!(g.run(Some(LEAD), b"{}", &worker).0, Value::Null);
    assert_eq!(g.run(Some(LEAD), b"\xff", &worker).0, Value::Null);
}

/// test_supervision_hook.py Gate.test_a_stowed_note_with_the_same_instant_as_the_blocker_does_not_release
#[test]
fn test_a_stowed_note_with_the_same_instant_as_the_blocker_does_not_release() {
    let g = Gate::new("g24");
    g.write(&record(
        "t1",
        Some(LEAD),
        vec![dispatch(&g.undelivered(), EARLY)],
        vec![],
        vec![g.note(EARLY)],
    ));
    assert_eq!(decision(&g.gate()), "block");
}

/// test_supervision_hook.py Gate.test_garbage_stdin_or_an_empty_home_allow_the_stop
#[test]
fn test_garbage_stdin_or_an_empty_home_allow_the_stop() {
    let g = Gate::new("g25");
    assert_eq!(g.run(Some(LEAD), b"not json", &[]).0, Value::Null);
    let empty = Env::of([
        ("REX_SESSION", LEAD.to_string()),
        (
            "REX_TEAM_HOME",
            g.scratch.0.join("none").display().to_string(),
        ),
    ]);
    assert_eq!(hook::run(b"{}", &empty).stdout, "");
}

/// test_supervision_hook.py Gate.test_the_gate_never_writes_to_the_records
#[test]
fn test_the_gate_never_writes_to_the_records() {
    let g = Gate::new("g26");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    let before = fs::read(g.home().join("t1.json")).expect("read");
    g.gate();
    assert_eq!(fs::read(g.home().join("t1.json")).expect("read"), before);
    let names: Vec<String> = fs::read_dir(g.home())
        .expect("home")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["t1.json"]);
}

/// The `rexlead-stop` binary exits 0 and writes the verdict line on stdout.
#[test]
fn the_stop_binary_answers_on_stdout_and_exits_zero() {
    let g = Gate::new("g27");
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rexlead-stop"))
        .env_clear()
        .env("REX_TEAM_HOME", g.home())
        .env("REX_SESSION", LEAD)
        .stdin(std::process::Stdio::null())
        .output()
        .expect("run rexlead-stop");
    assert_eq!(output.status.code(), Some(0));
    let out = json::loads(
        String::from_utf8_lossy(&output.stdout).trim_end(),
        json::Options::default(),
    )
    .expect("JSON");
    assert_eq!(decision(&out), "block");
}

/// A Stop input the binary cannot read is no verdict (exit 70), never an empty allow.
#[test]
fn the_stop_binary_answers_no_verdict_when_its_stdin_cannot_be_read() {
    let g = Gate::new("unreadable-stdin");
    g.mark(LEAD);
    g.write(&bound(vec![dispatch(&g.undelivered(), EARLY)]));
    // A directory opens for reading but every read fails with EISDIR.
    let stdin = fs::File::open(g.home()).expect("open the home directory");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_rexlead-stop"))
        .env_clear()
        .env("REX_TEAM_HOME", g.home())
        .env("REX_SESSION", LEAD)
        .stdin(stdin)
        .output()
        .expect("run rexlead-stop");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        (output.status.code(), output.stdout.as_slice()),
        (Some(70), b"".as_slice()),
        "{stderr}"
    );
    assert!(
        stderr.contains("the Stop input could not be read"),
        "{stderr}"
    );
}

#[test]
fn a_task_directory_that_cannot_be_listed_holds_a_marked_lead_and_a_missing_one_is_empty() {
    let g = Gate::new("unlistable");
    g.mark(LEAD);
    g.write(&record("t1", Some(LEAD), vec![], vec![], vec![]));
    // Write and search, no read: the marker stays reachable while the listing fails.
    fs::set_permissions(g.home(), fs::Permissions::from_mode(0o300)).expect("chmod");
    let (out, stderr) = g.run(Some(LEAD), b"{}", &[]);
    let active = g.run(Some(LEAD), br#"{"stop_hook_active": true}"#, &[]).0;
    fs::set_permissions(g.home(), fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(at(&out, &["decision"]).as_str(), Some("block"), "{stderr}");
    assert!(stderr.contains("could not evaluate (OSError)"), "{stderr}");
    assert_eq!(active, Value::Null);

    let missing = Gate::new("missing-home");
    fs::remove_dir_all(missing.home()).expect("remove home");
    let (out, stderr) = missing.run(Some(LEAD), b"{}", &[]);
    assert_eq!((out, stderr.as_str()), (Value::Null, ""));
}

#[test]
fn a_marker_that_exists_but_cannot_be_read_still_marks_a_lead() {
    let g = Gate::new("unreadable-marker");
    g.mark(LEAD);
    g.raw("t1.json", b"{not json");
    let marker = g
        .home()
        .join("leads")
        .join(LEAD.trim_start_matches("session:"));
    fs::set_permissions(&marker, fs::Permissions::from_mode(0o000)).expect("chmod");
    let out = g.gate();
    fs::set_permissions(&marker, fs::Permissions::from_mode(0o644)).expect("chmod back");
    assert_eq!(at(&out, &["decision"]).as_str(), Some("block"));
}

#[test]
fn a_worker_that_is_not_an_object_holds_a_marked_lead() {
    let g = Gate::new("worker-shape");
    g.mark(LEAD);
    let mut rec = record("t1", Some(LEAD), vec![], vec![], vec![]);
    support::set(&mut rec, &["workers"], j(r#"{"dev": "not a worker"}"#));
    g.write(&rec);
    assert_eq!(at(&g.gate(), &["decision"]).as_str(), Some("block"));
}
