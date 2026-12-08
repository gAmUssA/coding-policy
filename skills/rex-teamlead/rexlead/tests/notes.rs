//! The lead's records: `resolve`, `stow` and `retro`. Ported from
//! test_team.py AttentionTest (resolving), MemoryTest (stowing), RetroTest
//! and the cross-process ConcurrencyTest; obligations and dispatches that
//! `wait` and `assign` would write are seeded in the record.

mod gate_support;
mod support;

use gate_support::{Round, s};
use rexlead::json::Value;
use std::fs;
use support::{SENT, at, code, j, set, sha256};

fn obligation(id: &str, kind: &str, resolved: bool) -> Value {
    let (at_, resolution) = if resolved {
        (format!("\"{SENT}\""), "\"ok\"".to_string())
    } else {
        ("null".to_string(), "null".to_string())
    };
    j(&format!(
        r#"{{"id": "{id}", "kind": "{kind}", "role": "dev", "detail": "d", "opened_at": "{SENT}", "resolved_at": {at_}, "resolution": {resolution}}}"#
    ))
}

fn with_attention(round: &Round, entries: Vec<Value>) {
    round.edit(|r| set(r, &["attention"], Value::Array(entries)));
}

fn open_ids(round: &Round) -> Vec<String> {
    let out = round.cli(&["attention", "--task", "t1"]).1;
    at(&out, &["entries"])
        .as_array()
        .map(|e| e.iter().map(|x| s(x, &["id"]).to_string()).collect())
        .unwrap_or_default()
}

/// test_team.py AttentionTest.test_resolving_closes_an_obligation_and_a_new_one_may_open
#[test]
fn test_resolving_closes_an_obligation_and_a_new_one_may_open() {
    let round = Round::new("resolve");
    round.writer("dev", "claude");
    with_attention(&round, vec![obligation("a1", "blocked", false)]);
    let (exit, out, _, _) = round.cli(&[
        "resolve",
        "--task",
        "t1",
        "--id",
        "a1",
        "--resolution",
        "operator approved the prompt in the tab",
    ]);
    assert_eq!(
        (exit, at(&out, &["open"]), s(&out, &["resolved_at"])),
        (0, &Value::int(0), SENT)
    );
    assert!(open_ids(&round).is_empty());
    let everything = round.cli(&["attention", "--task", "t1", "--all"]).1;
    assert_eq!(
        (
            s(&everything, &["entries", "0", "resolution"]),
            s(&everything, &["entries", "0", "resolved_at"])
        ),
        ("operator approved the prompt in the tab", SENT)
    );
    // `wait` opens the next obligation of the same kind beside the resolved one.
    round.edit(|r| {
        let mut list = at(r, &["attention"])
            .as_array()
            .cloned()
            .unwrap_or_default();
        list.push(obligation("a2", "blocked", false));
        set(r, &["attention"], Value::Array(list));
    });
    assert_eq!(open_ids(&round), ["a2"]);
}

/// test_team.py AttentionTest.test_resolving_refuses_an_unknown_a_resolved_and_an_empty_or_long_one
#[test]
fn test_resolving_refuses_an_unknown_a_resolved_and_an_empty_or_long_one() {
    let round = Round::new("resolve-refused");
    round.writer("dev", "claude");
    with_attention(&round, vec![obligation("a1", "error", false)]);
    let resolve = |id: &str, text: &str| {
        round.cli(&["resolve", "--task", "t1", "--id", id, "--resolution", text])
    };
    assert_eq!(code(&resolve("a9", "x").2), "no_attention");
    for bad in ["", "  ", &"x".repeat(501)] {
        assert_eq!(code(&resolve("a1", bad).2), "usage_error", "{bad:?}");
    }
    assert_eq!(
        resolve("a1", &"é".repeat(500)).0,
        0,
        "500 characters, more bytes, is in bounds"
    );
    let (exit, _, err, _) = resolve("a1", "again");
    assert_eq!((exit, code(&err)), (1, "already_resolved"));
    assert!(support::message(&err).contains(&format!("a1 was resolved at {SENT}: ")));
}

/// test_team.py MemoryTest.test_a_note_that_cannot_be_read_names_the_note
#[test]
fn test_a_note_that_cannot_be_read_names_the_note() {
    let round = Round::new("stow-missing");
    let missing = round.root().join("missing.md").display().to_string();
    let (exit, _, err, _) = round.cli(&["stow", "--task", "t1", "--note", &missing]);
    assert_eq!((exit, code(&err)), (1, "note_unreadable"));
    assert!(support::message(&err).contains("missing.md"));
    assert!(support::message(&err).contains("(FileNotFoundError)"));
    assert!(!support::message(&err).contains("REX_TEAM_HOME"));
}

/// test_team.py MemoryTest.test_an_empty_or_oversized_note_is_a_usage_error
#[test]
fn test_an_empty_or_oversized_note_is_a_usage_error() {
    let round = Round::new("stow-size");
    for text in [&b""[..], b"   \n", &[b'x'; 20001]] {
        let note = round.note("note.md", text);
        assert_eq!(
            code(&round.cli(&["stow", "--task", "t1", "--note", &note]).2),
            "usage_error"
        );
    }
    assert_eq!(at(&round.state(), &["stows"]), &j("[]"));
}

#[test]
fn a_stowed_note_is_saved_with_its_hash_and_read_back_by_resume() {
    let round = Round::new("stow");
    let note = round.note("note.md", b"lead notes: dev is on round 2\n");
    let (exit, out, err, _) = round.cli(&["stow", "--task", "t1", "--note", &note]);
    assert_eq!(
        (exit, s(&out, &["id"]), at(&out, &["stows"])),
        (0, "s1", &Value::int(1)),
        "{err:?}"
    );
    let path = round.home().join("t1").join("memory").join("s1.md");
    assert_eq!(s(&out, &["path"]), path.display().to_string());
    let entry = at(&round.state(), &["stows", "0"]).clone();
    assert_eq!(
        (
            s(&entry, &["path"]),
            s(&entry, &["sha256"]),
            s(&entry, &["at"])
        ),
        (
            path.display().to_string().as_str(),
            sha256(b"lead notes: dev is on round 2\n").as_str(),
            SENT
        )
    );
    assert_eq!(
        s(&round.cli(&["resume", "--task", "t1"]).1, &["note"]),
        "lead notes: dev is on round 2\n"
    );
}

#[test]
fn a_symlinked_memory_directory_is_refused_and_nothing_is_written_through_it() {
    let round = Round::new("stow-symlink");
    let elsewhere = round.root().join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("elsewhere");
    fs::create_dir_all(round.home().join("t1")).expect("task dir");
    std::os::unix::fs::symlink(&elsewhere, round.home().join("t1").join("memory")).expect("link");
    let note = round.note("note.md", b"handoff\n");
    let (exit, _, err, _) = round.cli(&["stow", "--task", "t1", "--note", &note]);
    assert_eq!((exit, code(&err)), (1, "unsafe_path"));
    assert_eq!(fs::read_dir(&elsewhere).expect("elsewhere").count(), 0);
    assert_eq!(at(&round.state(), &["stows"]), &j("[]"));
}

fn retro(round: &Round, text: &[u8]) -> (u8, Value, Value, String) {
    let note = round.note("retro.md", text);
    round.cli(&["retro", "--task", "t1", "--note", &note])
}

const NOTE: &[u8] = b"What held up the round: the review loop.\n";

/// test_team.py RetroTest.test_a_retrospective_is_saved_with_a_digest_the_lead_did_not_write
#[test]
fn test_a_retrospective_is_saved_with_a_digest_the_lead_did_not_write() {
    let round = Round::new("retro");
    round.writer("dev", "claude");
    let out = retro(&round, NOTE).1;
    assert_eq!(
        (
            s(&out, &["id"]),
            at(&out, &["covers"]),
            at(&out, &["retros"])
        ),
        (
            "r1",
            &j(r#"{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 1}"#),
            &Value::int(1)
        )
    );
    let text = fs::read_to_string(s(&out, &["path"])).expect("the retrospective");
    assert!(text.contains("## Digest (computed from the task record)"));
    assert!(text.contains("- worker `dev` (claude): 0 assignment(s), 0 fix round(s)"));
    assert!(text.contains("- ledger: empty"));
    assert!(
        text.trim_end()
            .ends_with("What held up the round: the review loop.")
    );
    let expected = format!(
        "schema_version: 1\n\n# Retrospective r1 — task t1\n\n## Digest (computed from the task record)\n\n- base `{}`\n- worker `dev` (claude): 0 assignment(s), 0 fix round(s)\n- ledger: empty\n- obligations: 0 opened, 0 resolved\n\n## Lead's conclusions\n\nWhat held up the round: the review loop.\n",
        round.base
    );
    assert_eq!(text, expected);
}

/// test_team.py RetroTest.test_the_digest_counts_what_the_record_held_at_that_time
#[test]
fn test_the_digest_counts_what_the_record_held_at_that_time() {
    let round = Round::new("digest");
    round.writer("dev", "claude");
    for _ in 0..2 {
        round.dispatch("dev", None, SENT, true);
    }
    round.edit(|r| {
        set(r, &["ledger"], j(&format!(r#"[{{"event": "package", "at": "{SENT}", "candidate": "c", "package": "/p"}}]"#)));
        set(r, &["diagnoses"], j(&format!(
            r#"[{{"judge": "judge", "nonce": "n", "remedy": "continue", "bound": 2, "candidate": "c", "assessment": "/r", "report": "/j", "report_sha256": "{}", "recorded_at": "{SENT}"}}]"#,
            "0".repeat(64)
        )));
        set(r, &["attention"], Value::Array(vec![obligation("a1", "stall", true)]));
    });
    let out = retro(&round, NOTE).1;
    let text = fs::read_to_string(s(&out, &["path"])).expect("the retrospective");
    for line in [
        "2 assignment(s), 2 fix round(s)",
        "ledger: 1 package",
        "diagnosis 1: `continue` (bound 2)",
        "obligations: 1 opened, 1 resolved",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert_eq!(
        at(&out, &["covers"]),
        &j(r#"{"ledger": 1, "diagnoses": 1, "attention": 1, "stows": 0, "workers": 1}"#)
    );
}

/// test_team.py RetroTest.test_the_file_is_utf_8_with_a_format_version_and_hashes_to_its_record_whatever_the_locale
#[test]
fn test_the_file_is_utf_8_with_a_format_version_and_hashes_to_its_record_whatever_the_locale() {
    let round = Round::new("utf8");
    round.writer("dev", "claude");
    let out = retro(
        &round,
        "Learned: the review loop — résumé of the 2 rounds.\n".as_bytes(),
    )
    .1;
    let data = fs::read(s(&out, &["path"])).expect("the retrospective");
    assert!(data.starts_with(b"schema_version: 1\n"));
    assert_eq!(sha256(&data), s(&round.state(), &["retros", "0", "sha256"]));
    assert!(
        s(
            &round.cli(&["retros", "--task", "t1", "--id", "r1"]).1,
            &["text"]
        )
        .contains("résumé")
    );
}

/// test_team.py RetroTest.test_the_digest_keeps_its_workers_when_the_retrospective_runs_before_the_workers_close
#[test]
fn test_the_digest_keeps_its_workers_when_the_retrospective_runs_before_the_workers_close() {
    let round = Round::new("keeps-workers");
    round.writer("dev", "claude");
    let out = retro(&round, NOTE).1;
    assert_eq!(at(&out, &["covers", "workers"]), &Value::int(1));
    // `down` forgets the worker; the saved digest keeps it.
    round.edit(|r| set(r, &["workers"], j("{}")));
    assert!(
        s(
            &round.cli(&["retros", "--task", "t1", "--id", "r1"]).1,
            &["text"]
        )
        .contains("- worker `dev`")
    );
}

/// test_team.py RetroTest.test_a_second_retrospective_is_a_new_note_and_the_first_is_untouched
#[test]
fn test_a_second_retrospective_is_a_new_note_and_the_first_is_untouched() {
    let round = Round::new("second");
    round.writer("dev", "claude");
    let first = retro(&round, b"first\n").1;
    let before = fs::read(s(&first, &["path"])).expect("first");
    let second = retro(&round, b"second\n").1;
    assert_eq!(
        (
            s(&second, &["id"]),
            fs::read(s(&first, &["path"])).expect("first")
        ),
        ("r2", before)
    );
}

/// test_team.py RetroTest.test_a_note_that_cannot_be_read_or_is_empty_or_too_long_saves_nothing
#[test]
fn test_a_note_that_cannot_be_read_or_is_empty_or_too_long_saves_nothing() {
    let round = Round::new("retro-refused");
    round.writer("dev", "claude");
    let none = round.root().join("none.md").display().to_string();
    assert_eq!(
        code(&round.cli(&["retro", "--task", "t1", "--note", &none]).2),
        "note_unreadable"
    );
    let binary = round.note("bin", b"\xff\xfe\x00");
    let (_, _, err, _) = round.cli(&["retro", "--task", "t1", "--note", &binary]);
    assert_eq!(code(&err), "note_unreadable");
    assert!(support::message(&err).contains("could not be read as text (UnicodeDecodeError)"));
    for text in [&b""[..], b"  \n", &[b'x'; 20001]] {
        assert_eq!(code(&retro(&round, text).2), "usage_error");
    }
    assert_eq!(at(&round.state(), &["retros"]), &j("[]"));
}

/// test_team.py RetroTest.test_a_retrospective_file_already_on_disk_is_never_overwritten
#[test]
fn test_a_retrospective_file_already_on_disk_is_never_overwritten() {
    let round = Round::new("retro-exists");
    round.writer("dev", "claude");
    let directory = round.home().join("t1").join("retros");
    fs::create_dir_all(&directory).expect("retros");
    fs::write(directory.join("r1.md"), "someone else's\n").expect("r1");
    assert_eq!(code(&retro(&round, NOTE).2), "retro_exists");
    assert_eq!(
        fs::read_to_string(directory.join("r1.md")).expect("r1"),
        "someone else's\n"
    );
    assert_eq!(at(&round.state(), &["retros"]), &j("[]"));
}

#[test]
fn a_symlink_at_the_next_retrospective_path_is_never_written_through() {
    let round = Round::new("retro-symlink");
    round.writer("dev", "claude");
    let directory = round.home().join("t1").join("retros");
    fs::create_dir_all(&directory).expect("retros");
    let target = round.root().join("target.md");
    std::os::unix::fs::symlink(&target, directory.join("r1.md")).expect("link");
    assert_eq!(code(&retro(&round, NOTE).2), "retro_exists");
    assert!(!target.exists());
}

/// test_team.py ConcurrencyTest.test_public_commands_in_separate_processes_keep_every_fact_each_one_wrote
#[test]
fn test_public_commands_in_separate_processes_keep_every_fact_each_one_wrote() {
    let round = Round::new("concurrency");
    let (_, tip) = round.committed();
    let stow = round.note("stow.md", b"handoff\n");
    let retro = round.note("retro.md", b"what held up\n");
    let check = |command: &str| -> Vec<String> {
        [
            "check",
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            &tip,
            "--run",
            command,
        ]
        .iter()
        .map(|a| (*a).to_string())
        .collect()
    };
    let jobs: Vec<Vec<(Vec<String>, usize)>> = vec![
        (0..3)
            .flat_map(|_| [(check("true"), 12), (check("false"), 12)])
            .collect(),
        vec![(
            ["stow", "--task", "t1", "--note", &stow]
                .map(String::from)
                .to_vec(),
            36,
        )],
        vec![(
            ["retro", "--task", "t1", "--note", &retro]
                .map(String::from)
                .to_vec(),
            18,
        )],
        vec![(
            ["package", "--task", "t1", "--candidate", &tip]
                .map(String::from)
                .to_vec(),
            36,
        )],
    ];
    let workers: Vec<std::thread::JoinHandle<Vec<i32>>> = jobs
        .into_iter()
        .map(|job| {
            let commands: Vec<std::process::Command> = job
                .iter()
                .flat_map(|(argv, count)| {
                    let args: Vec<&str> = argv.iter().map(String::as_str).collect();
                    (0..*count)
                        .map(|_| round.binary(&args, &[]))
                        .collect::<Vec<_>>()
                })
                .collect();
            std::thread::spawn(move || {
                commands
                    .into_iter()
                    .map(|mut c| c.output().expect("rexlead").status.code().unwrap_or(-1))
                    .collect()
            })
        })
        .collect();
    for worker in workers {
        let codes = worker.join().expect("a worker thread");
        assert!(codes.iter().all(|&c| c == 0), "{codes:?}");
    }
    let record = round.state();
    let events: Vec<String> = round
        .ledger()
        .iter()
        .map(|e| s(e, &["event"]).to_string())
        .collect();
    let count = |name: &str| events.iter().filter(|e| *e == name).count();
    assert_eq!(
        (
            at(&record, &["stows"]).as_array().map(Vec::len),
            at(&record, &["retros"]).as_array().map(Vec::len),
            count("package")
        ),
        (Some(36), Some(18), 1)
    );
    assert!(count("check") >= 2);
    assert!(!at(&record, &["workers", "dev", "check"]).is_null());
    let leftovers: Vec<String> = fs::read_dir(round.home())
        .expect("home")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty(), "{leftovers:?}");
}
