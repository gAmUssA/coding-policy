//! The task record: validation of every version, owner migration, atomic
//! saves, locks, and the record commands (`attention`, `ledger`, `retros`,
//! `resume`). A read that `status` would trigger needs a live Rex, so these
//! tests use `ledger`, which reads the record the same way.

mod support;

use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use rexlead::records;
use rexlead::store::Store;
use std::fs;
use support::{Scratch, at, code, del, j, message, set, spawned};

fn ledger_code(scratch: &Scratch) -> (u8, String) {
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    (exit, code(&err).to_string())
}

/// test_team.py StateTest.test_missing_task_is_named_with_the_fix
#[test]
fn test_missing_task_is_named_with_the_fix() {
    let scratch = Scratch::new("missing");
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "no_task"));
    assert!(message(&err).contains("team up --task t1"));
}

/// A current-schema record named `lead-x`, saved before `up` refused the prefix, still reads.
#[test]
fn test_an_existing_record_in_the_lead_lock_namespace_is_addressable() {
    let scratch = Scratch::new("lead-record");
    scratch.put("lead-x", &spawned("lead-x", &scratch.0));
    let (exit, out, err, _) = scratch.cli(&["ledger", "--task", "lead-x"]);
    assert_eq!((exit, &err), (0, &Value::Null));
    assert_eq!(at(&out, &["task"]), &Value::str("lead-x"));
}

/// test_team.py StateTest.test_record_versions_and_shapes
#[test]
fn test_record_versions_and_shapes() {
    let scratch = Scratch::new("shapes");
    let good = spawned("t1", &scratch.0);
    let worker = j(
        r#"{"agent": "claude", "window": "window:a", "block": "block:a", "worktree": "/w", "commit": "c", "dispatches": []}"#,
    );
    let with = |path: &[&str], value: Value| {
        let mut r = good.clone();
        set(&mut r, path, value);
        r
    };
    let dispatch = |sent: &str| {
        let mut w = worker.clone();
        set(
            &mut w,
            &["dispatches"],
            j(&format!(
                r#"[{{"nonce": "n", "report": "/r", "sent_at": "{sent}"}}]"#
            )),
        );
        j(&format!("{{\"dev\": {}}}", json::dumps(&w)))
    };
    let mut model = worker.clone();
    set(&mut model, &["model"], Value::int(5));
    let mut no_base = good.clone();
    del(&mut no_base, &["base"]);
    let cases = [
        (with(&["schema_version"], Value::int(17)), "state_newer"),
        (with(&["schema_version"], Value::str("1")), "state_corrupt"),
        (
            with(&["schema_version"], Value::Bool(true)),
            "state_corrupt",
        ),
        (with(&["task"], Value::str("t2")), "state_corrupt"),
        (
            with(
                &["workers"],
                j(&format!("{{\"dev\": {}}}", json::dumps(&model))),
            ),
            "state_corrupt",
        ),
        (with(&["workers"], dispatch("yesterday")), "state_corrupt"),
        (
            with(&["workers"], dispatch("2026-11-07T12:00:00")),
            "state_corrupt",
        ),
        (with(&["workers"], dispatch("2026-11-07")), "state_corrupt"),
        (
            with(&["workers"], dispatch("2026-11-07T07:00:00-05:00")),
            "state_corrupt",
        ),
        (with(&["schema_version"], Value::int(0)), "state_corrupt"),
        (no_base, "state_corrupt"),
        (
            with(&["workers"], j(r#"{"dev": {"agent": "claude"}}"#)),
            "state_corrupt",
        ),
    ];
    for (record, expected) in cases {
        scratch.put("t1", &record);
        assert_eq!(
            ledger_code(&scratch),
            (1, expected.to_string()),
            "{}",
            json::dumps(&record)
        );
    }
    scratch.put("t1", &good);
    assert_eq!(ledger_code(&scratch).0, 0);
}

fn migrated(scratch: &Scratch, old: &Value) -> Value {
    scratch.put("t1", old);
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!(exit, 0, "{}", json::dumps(&err));
    scratch.state("t1")
}

/// test_team.py StateTest.test_a_version_1_record_is_migrated_and_rewritten_by_the_owner
#[test]
fn test_a_version_1_record_is_migrated_and_rewritten_by_the_owner() {
    let scratch = Scratch::new("v1");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 1),
    );
    assert_eq!(
        (
            at(&state, &["schema_version"]),
            at(&state, &["workers", "dev", "check"])
        ),
        (&Value::int(16), &Value::Null)
    );
    assert_eq!(
        at(&state, &["workers", "dev", "allow_all"]),
        &Value::Bool(false)
    );
}

/// test_team.py StateTest.test_a_version_2_record_is_migrated_and_its_old_dispatches_keep_no_head
#[test]
fn test_a_version_2_record_is_migrated_and_its_old_dispatches_keep_no_head() {
    let scratch = Scratch::new("v2");
    let mut old = support::as_version(&spawned("t1", &scratch.0), 2);
    set(
        &mut old,
        &["workers", "dev", "dispatches"],
        j(&format!(
            r#"[{{"nonce": "n", "report": "/r", "sent_at": "{}"}}]"#,
            support::SENT
        )),
    );
    let state = migrated(&scratch, &old);
    let dispatch = at(&state, &["workers", "dev", "dispatches", "0"])
        .as_object()
        .expect("dispatch");
    assert_eq!(
        (
            at(&state, &["schema_version"]),
            dispatch.contains_key("head")
        ),
        (&Value::int(16), false)
    );
}

/// test_team.py StateTest.test_a_head_on_a_version_2_dispatch_is_corrupt
#[test]
fn test_a_head_on_a_version_2_dispatch_is_corrupt() {
    let scratch = Scratch::new("v2head");
    let mut bad = support::as_version(&spawned("t1", &scratch.0), 2);
    set(
        &mut bad,
        &["workers", "dev", "dispatches"],
        j(&format!(
            r#"[{{"nonce": "n", "report": "/r", "sent_at": "{}", "head": "abc"}}]"#,
            support::SENT
        )),
    );
    scratch.put("t1", &bad);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
}

/// test_team.py StateTest.test_a_version_3_record_is_migrated_with_no_diagnoses
#[test]
fn test_a_version_3_record_is_migrated_with_no_diagnoses() {
    let scratch = Scratch::new("v3");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 3),
    );
    assert_eq!(
        (at(&state, &["diagnoses"]), at(&state, &["ledger"])),
        (&j("[]"), &j("[]"))
    );
    assert_eq!(at(&state, &["schema_version"]), &Value::int(16));
}

/// test_team.py StateTest.test_diagnoses_on_a_version_3_record_are_corrupt
#[test]
fn test_diagnoses_on_a_version_3_record_are_corrupt() {
    let scratch = Scratch::new("v3diag");
    let mut bad = spawned("t1", &scratch.0);
    set(&mut bad, &["schema_version"], Value::int(3));
    scratch.put("t1", &bad);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
}

/// test_team.py StateTest.test_a_version_4_record_is_migrated_with_an_empty_ledger
#[test]
fn test_a_version_4_record_is_migrated_with_an_empty_ledger() {
    let scratch = Scratch::new("v4");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 4),
    );
    assert_eq!(
        (
            at(&state, &["schema_version"]),
            at(&state, &["ledger"]),
            at(&state, &["attention"]),
            at(&state, &["stows"])
        ),
        (&Value::int(16), &j("[]"), &j("[]"), &j("[]"))
    );
}

/// test_team.py StateTest.test_a_ledger_on_a_version_4_record_or_missing_on_a_version_5_one_is_corrupt
#[test]
fn test_a_ledger_on_a_version_4_record_or_missing_on_a_version_5_one_is_corrupt() {
    let scratch = Scratch::new("v4ledger");
    let mut early = spawned("t1", &scratch.0);
    set(&mut early, &["schema_version"], Value::int(4));
    let mut missing = spawned("t1", &scratch.0);
    del(&mut missing, &["ledger"]);
    for record in [early, missing] {
        scratch.put("t1", &record);
        assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    }
}

/// test_team.py StateTest.test_malformed_ledger_entries_are_corrupt
#[test]
fn test_malformed_ledger_entries_are_corrupt() {
    let scratch = Scratch::new("ledgerbad");
    let good = j(&format!(
        r#"{{"event": "check", "at": "{}", "role": "dev", "candidate": "c", "verdict": "pass"}}"#,
        support::SENT
    ));
    let entry = |path: &[&str], value: Option<Value>| {
        let mut e = good.clone();
        match value {
            Some(v) => set(&mut e, path, v),
            None => del(&mut e, path),
        }
        e
    };
    let bad = [
        entry(&["event"], Some(Value::str("deploy"))),
        entry(&["extra"], Some(Value::int(1))),
        entry(&["role"], None),
        entry(&["at"], Some(Value::str("2026-11-07"))),
        entry(&["verdict"], Some(Value::int(1))),
        j(&format!(
            r#"{{"event": "authority", "at": "{}", "repo": "o/r", "viewer_login": "a", "owner_login": "b", "authorized": 1}}"#,
            support::SENT
        )),
        Value::str("x"),
        Value::Null,
    ];
    for e in bad {
        let mut record = spawned("t1", &scratch.0);
        set(&mut record, &["ledger"], Value::Array(vec![e.clone()]));
        scratch.put("t1", &record);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&e)
        );
    }
    let mut record = spawned("t1", &scratch.0);
    let authority = j(&format!(
        r#"{{"event": "authority", "at": "{}", "repo": "o/r", "viewer_login": "a", "owner_login": "b", "authorized": false}}"#,
        support::SENT
    ));
    set(
        &mut record,
        &["ledger"],
        Value::Array(vec![good, authority]),
    );
    scratch.put("t1", &record);
    assert_eq!(ledger_code(&scratch).0, 0);
}

/// test_team.py StateTest.test_a_version_5_record_is_migrated_with_no_attention_or_stows
#[test]
fn test_a_version_5_record_is_migrated_with_no_attention_or_stows() {
    let scratch = Scratch::new("v5");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 5),
    );
    assert_eq!(
        (
            at(&state, &["schema_version"]),
            at(&state, &["attention"]),
            at(&state, &["stows"])
        ),
        (&Value::int(16), &j("[]"), &j("[]"))
    );
}

/// test_team.py StateTest.test_attention_and_stows_are_refused_before_version_6_and_required_from_it
#[test]
fn test_attention_and_stows_are_refused_before_version_6_and_required_from_it() {
    let scratch = Scratch::new("v6fields");
    let mut early = spawned("t1", &scratch.0);
    set(&mut early, &["schema_version"], Value::int(5));
    for field in ["attention", "stows"] {
        let mut missing = spawned("t1", &scratch.0);
        del(&mut missing, &[field]);
        for record in [&early, &missing] {
            scratch.put("t1", record);
            assert_eq!(ledger_code(&scratch).1, "state_corrupt", "{field}");
        }
    }
}

/// test_team.py StateTest.test_malformed_attention_entries_and_stows_are_corrupt
#[test]
fn test_malformed_attention_entries_and_stows_are_corrupt() {
    let scratch = Scratch::new("attnbad");
    let good = j(&format!(
        r#"{{"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{}", "resolved_at": null, "resolution": null}}"#,
        support::SENT
    ));
    let mut closed = good.clone();
    set(&mut closed, &["resolved_at"], Value::str(support::SENT));
    set(&mut closed, &["resolution"], Value::str("done"));
    let edit = |base: &Value, key: &str, value: Value| {
        let mut e = base.clone();
        set(&mut e, &[key], value);
        e
    };
    let bad = [
        edit(&closed, "resolution", Value::str("  ")),
        edit(&closed, "resolution", Value::str("x".repeat(501))),
        edit(&good, "kind", Value::str("mood")),
        edit(&good, "id", Value::str("x1")),
        edit(&good, "extra", Value::int(1)),
        edit(&good, "resolved_at", Value::str(support::SENT)),
        edit(&good, "resolution", Value::str("r")),
        edit(&good, "opened_at", Value::str("2026-11-07")),
        edit(&closed, "resolved_at", Value::str("yesterday")),
        Value::str("x"),
    ];
    let put = |field: &str, entries: Vec<Value>| {
        let mut record = spawned("t1", &scratch.0);
        set(&mut record, &[field], Value::Array(entries));
        scratch.put("t1", &record);
    };
    for e in bad {
        put("attention", vec![e.clone()]);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&e)
        );
    }
    put("attention", vec![good.clone(), good.clone()]);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    let stow = j(&format!(
        r#"{{"id": "s1", "path": "/n.md", "sha256": "{}", "at": "{}"}}"#,
        "0".repeat(64),
        support::SENT
    ));
    let mut no_path = stow.clone();
    del(&mut no_path, &["path"]);
    for e in [
        edit(&stow, "id", Value::str("n1")),
        edit(&stow, "extra", Value::int(1)),
        edit(&stow, "at", Value::str("2026-11-07")),
        no_path,
        Value::int(3),
    ] {
        put("stows", vec![e.clone()]);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&e)
        );
    }
    let mut record = spawned("t1", &scratch.0);
    set(
        &mut record,
        &["attention"],
        Value::Array(vec![good, edit(&closed, "id", Value::str("a2"))]),
    );
    set(&mut record, &["stows"], Value::Array(vec![stow]));
    scratch.put("t1", &record);
    assert_eq!(ledger_code(&scratch).0, 0);
}

/// test_team.py StateTest.test_a_version_7_record_is_migrated_with_no_retrospectives
#[test]
fn test_a_version_7_record_is_migrated_with_no_retrospectives() {
    let scratch = Scratch::new("v7");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 7),
    );
    assert_eq!(
        (at(&state, &["schema_version"]), at(&state, &["retros"])),
        (&Value::int(16), &j("[]"))
    );
}

/// test_team.py StateTest.test_retros_are_refused_before_version_8_and_required_from_it
#[test]
fn test_retros_are_refused_before_version_8_and_required_from_it() {
    let scratch = Scratch::new("v8fields");
    let mut early = spawned("t1", &scratch.0);
    set(&mut early, &["schema_version"], Value::int(7));
    let mut missing = spawned("t1", &scratch.0);
    del(&mut missing, &["retros"]);
    for record in [early, missing] {
        scratch.put("t1", &record);
        assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    }
}

/// test_team.py StateTest.test_malformed_retrospective_entries_are_corrupt
#[test]
fn test_malformed_retrospective_entries_are_corrupt() {
    let scratch = Scratch::new("retrobad");
    let covers = j(r#"{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 1}"#);
    let good = j(&format!(
        r#"{{"id": "r1", "path": "/r.md", "sha256": "{}", "at": "{}", "covers": {}}}"#,
        "0".repeat(64),
        support::SENT,
        json::dumps(&covers)
    ));
    let edit = |path: &[&str], value: Option<Value>| {
        let mut e = good.clone();
        match value {
            Some(v) => set(&mut e, path, v),
            None => del(&mut e, path),
        }
        e
    };
    let bad = [
        edit(&["id"], Some(Value::str("x1"))),
        edit(&["extra"], Some(Value::int(1))),
        edit(&["at"], Some(Value::str("2026-11-07"))),
        edit(&["covers", "ledger"], Some(Value::int(-1))),
        edit(&["covers", "ledger"], Some(Value::Bool(true))),
        edit(&["covers", "stows"], None),
        edit(&["covers", "extra"], Some(Value::int(1))),
        edit(&["path"], None),
        Value::str("x"),
    ];
    let put = |entries: Vec<Value>| {
        let mut record = spawned("t1", &scratch.0);
        set(&mut record, &["retros"], Value::Array(entries));
        scratch.put("t1", &record);
    };
    for e in bad {
        put(vec![e.clone()]);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&e)
        );
    }
    put(vec![good.clone(), good.clone()]);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    let second = edit(&["id"], Some(Value::str("r2")));
    put(vec![good, second]);
    assert_eq!(ledger_code(&scratch).0, 0);
}

/// test_team.py StateTest.test_malformed_diagnoses_are_corrupt
#[test]
fn test_malformed_diagnoses_are_corrupt() {
    let scratch = Scratch::new("diagbad");
    let good = j(&format!(
        r#"{{"judge": "judge", "nonce": "n", "remedy": "continue", "bound": 2, "candidate": "c", "assessment": "/r", "report": "/j", "report_sha256": "{}", "recorded_at": "{}"}}"#,
        "0".repeat(64),
        support::SENT
    ));
    let edit = |pairs: &[(&str, Option<Value>)]| {
        let mut e = good.clone();
        for (key, value) in pairs {
            match value {
                Some(v) => set(&mut e, &[key], v.clone()),
                None => del(&mut e, &[key]),
            }
        }
        e
    };
    let bad = [
        edit(&[
            ("remedy", Some(Value::str("stop"))),
            ("bound", Some(Value::Null)),
        ]),
        edit(&[("report_sha256", Some(Value::int(5)))]),
        edit(&[("report", None)]),
        edit(&[("remedy", Some(Value::str("retry")))]),
        edit(&[("bound", Some(Value::int(6)))]),
        edit(&[("bound", Some(Value::int(0)))]),
        edit(&[("bound", Some(Value::Bool(true)))]),
        edit(&[("bound", None)]),
        edit(&[("remedy", Some(Value::str("stop")))]),
        edit(&[("recorded_at", Some(Value::str("2026-11-07")))]),
        Value::str("x"),
    ];
    for e in bad {
        let mut record = spawned("t1", &scratch.0);
        set(&mut record, &["diagnoses"], Value::Array(vec![e.clone()]));
        scratch.put("t1", &record);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&e)
        );
    }
    let mut record = spawned("t1", &scratch.0);
    let stop = edit(&[
        ("bound", None),
        ("remedy", Some(Value::str("stop"))),
        ("nonce", Some(Value::str("other"))),
    ]);
    set(&mut record, &["diagnoses"], Value::Array(vec![good, stop]));
    scratch.put("t1", &record);
    assert_eq!(ledger_code(&scratch).0, 0);
}

/// test_team.py StateTest.test_check_records_are_validated
#[test]
fn test_check_records_are_validated() {
    let scratch = Scratch::new("checkbad");
    let check = j(&format!(
        r#"{{"candidate": "c", "verdict": "pass", "checked_at": "{}"}}"#,
        support::SENT
    ));
    let with_check = |version: i64, value: Value| {
        let mut r = spawned("t1", &scratch.0);
        set(&mut r, &["schema_version"], Value::int(version));
        del(&mut r, &["prior_fixes"]);
        set(&mut r, &["workers", "dev", "check"], value);
        if version < 14 {
            del(&mut r, &["title"]);
        }
        if version < 13 {
            del(&mut r, &["workers", "dev", "launch_mode"]);
        }
        r
    };
    let edit = |key: &str, value: Option<Value>| {
        let mut c = check.clone();
        match value {
            Some(v) => set(&mut c, &[key], v),
            None => del(&mut c, &[key]),
        }
        c
    };
    for record in [
        with_check(1, check.clone()),
        with_check(12, edit("verdict", Some(Value::str("green")))),
        with_check(12, edit("checked_at", Some(Value::str("2026-11-07")))),
        with_check(12, edit("candidate", None)),
        with_check(12, Value::str("pass")),
    ] {
        scratch.put("t1", &record);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&record)
        );
    }
    scratch.put("t1", &with_check(12, check.clone()));
    assert_eq!(ledger_code(&scratch).0, 0);
    assert_eq!(
        at(&scratch.state("t1"), &["workers", "dev", "check"]),
        &check
    );
}

/// test_team.py UpTest.test_a_malformed_lead_session_is_corrupt
#[test]
fn test_a_malformed_lead_session_is_corrupt() {
    let scratch = Scratch::new("leadbad");
    for (version, value) in [
        (12, Value::str("")),
        (12, Value::int(5)),
        (6, Value::str("session:x")),
    ] {
        let mut record = spawned("t1", &scratch.0);
        set(&mut record, &["lead_session"], value);
        if version == 6 {
            record = support::as_version(&record, 6);
            set(&mut record, &["lead_session"], Value::str("session:x"));
        }
        scratch.put("t1", &record);
        assert_eq!(
            ledger_code(&scratch).1,
            "state_corrupt",
            "{}",
            json::dumps(&record)
        );
    }
    let mut missing = spawned("t1", &scratch.0);
    del(&mut missing, &["lead_session"]);
    scratch.put("t1", &missing);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
}

/// test_team.py UpTest.test_a_version_6_record_is_migrated_with_no_lead_bound
#[test]
fn test_a_version_6_record_is_migrated_with_no_lead_bound() {
    let scratch = Scratch::new("v6");
    let state = migrated(
        &scratch,
        &support::as_version(&spawned("t1", &scratch.0), 6),
    );
    assert_eq!(
        (
            at(&state, &["schema_version"]),
            at(&state, &["lead_session"])
        ),
        (&Value::int(16), &Value::Null)
    );
}

/// Every version from 1 to 15 migrates to a record version 16 validates, keeping every other field.
#[test]
fn every_older_version_migrates_to_a_valid_current_record() {
    let scratch = Scratch::new("ladder");
    for version in 1..16 {
        let mut old = support::as_version(&spawned("t1", &scratch.0), version);
        set(&mut old, &["x-unknown"], j(r#"{"kept": [1, 2.5, "é"]}"#));
        let state = migrated(&scratch, &old);
        let object = state.as_object().expect("record");
        assert_eq!(
            rexlead::schema::invalid(object, 16),
            None,
            "version {version}"
        );
        assert_eq!(
            at(&state, &["x-unknown"]),
            &j(r#"{"kept": [1, 2.5, "é"]}"#),
            "version {version}"
        );
        let again = scratch.state("t1");
        assert_eq!(ledger_code(&scratch).0, 0);
        assert_eq!(
            scratch.state("t1"),
            again,
            "a current record is never rewritten"
        );
    }
}

/// A version-12 `allow_all` bit is not an ask-first launch. True becomes `allow-all`; anything else is `legacy`.
#[test]
fn a_version_12_worker_migrates_by_its_allow_all_bit() {
    let scratch = Scratch::new("v12mode");
    for (allow_all, mode) in [(false, "legacy"), (true, "allow-all")] {
        let mut old = support::as_version(&spawned("t1", &scratch.0), 12);
        set(
            &mut old,
            &["workers", "dev", "allow_all"],
            Value::Bool(allow_all),
        );
        let state = migrated(&scratch, &old);
        assert_eq!(
            at(&state, &["schema_version"]),
            &Value::int(16),
            "{allow_all}"
        );
        assert_eq!(
            at(&state, &["workers", "dev", "launch_mode"]).as_str(),
            Some(mode),
            "{allow_all}"
        );
        assert_eq!(
            at(&state, &["workers", "dev", "allow_all"]),
            &Value::Bool(allow_all),
            "{allow_all}"
        );
    }
}

/// A version-13 record migrates to the current schema with `title` null.
#[test]
fn a_version_13_record_migrates_to_title_null() {
    let scratch = Scratch::new("v13title");
    let old = support::as_version(&spawned("t1", &scratch.0), 13);
    let state = migrated(&scratch, &old);
    assert!(
        state.as_object().is_some_and(|o| o.contains_key("title")),
        "title key"
    );
    assert_eq!(
        (at(&state, &["schema_version"]), at(&state, &["title"])),
        (&Value::int(16), &Value::Null)
    );
}

/// `title` on a version-13 record was written by no plugin of that version.
#[test]
fn a_version_13_record_carrying_title_is_refused() {
    let scratch = Scratch::new("v13titlefield");
    let mut old = support::as_version(&spawned("t1", &scratch.0), 13);
    set(&mut old, &["title"], Value::str("Ship the gate"));
    scratch.put("t1", &old);
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "state_corrupt"));
    assert!(message(&err).contains("title"), "{}", json::dumps(&err));
}

/// A version-14 record still reads and migrates to 16 with every worker's launch mode kept.
#[test]
fn a_version_14_record_migrates_to_15_keeping_launch_modes() {
    let scratch = Scratch::new("v14mode");
    let mut old = support::as_version(&spawned("t1", &scratch.0), 14);
    set(
        &mut old,
        &["workers", "dev", "launch_mode"],
        Value::str("ask-first"),
    );
    set(
        &mut old,
        &["workers", "dev", "allow_all"],
        Value::Bool(false),
    );
    let mut grok = at(&old, &["workers", "dev"]).clone();
    set(&mut grok, &["agent"], Value::str("grok"));
    set(&mut grok, &["launch_mode"], Value::str("allow-all"));
    set(&mut grok, &["allow_all"], Value::Bool(true));
    set(&mut old, &["workers", "review"], grok);
    let state = migrated(&scratch, &old);
    assert_eq!(at(&state, &["schema_version"]), &Value::int(16));
    assert_eq!(
        (
            at(&state, &["workers", "dev", "launch_mode"]).as_str(),
            at(&state, &["workers", "review", "launch_mode"]).as_str(),
        ),
        (Some("ask-first"), Some("allow-all"))
    );
}

/// grok and codex `ask-first` arrive at 15: a version-14 record naming one was written by no plugin.
#[test]
fn grok_and_codex_ask_first_is_refused_below_15_and_reads_from_it() {
    for agent in ["grok", "codex"] {
        let scratch = Scratch::new("v15askfirst");
        let at_version = |version: i64| {
            let mut r = support::as_version(&spawned("t1", &scratch.0), version);
            set(&mut r, &["workers", "dev", "agent"], Value::str(agent));
            set(
                &mut r,
                &["workers", "dev", "launch_mode"],
                Value::str("ask-first"),
            );
            set(&mut r, &["workers", "dev", "allow_all"], Value::Bool(false));
            r
        };
        scratch.put("t1", &at_version(14));
        let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
        assert_eq!((exit, code(&err)), (1, "state_corrupt"), "{agent}");
        assert!(
            message(&err).contains(&format!("agent {agent} has no ask-first launch_mode")),
            "{agent}: {}",
            json::dumps(&err)
        );
        scratch.put("t1", &at_version(15));
        assert_eq!(ledger_code(&scratch).0, 0, "{agent}");
        assert_eq!(
            at(&scratch.state("t1"), &["workers", "dev", "launch_mode"]).as_str(),
            Some("ask-first"),
            "{agent}"
        );
    }
}

/// `launch_mode` on a version-12 record was written by no plugin of that version.
#[test]
fn a_version_12_record_carrying_launch_mode_is_refused() {
    let scratch = Scratch::new("v12modefield");
    let mut old = support::as_version(&spawned("t1", &scratch.0), 12);
    set(
        &mut old,
        &["workers", "dev", "launch_mode"],
        Value::str("legacy"),
    );
    scratch.put("t1", &old);
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "state_corrupt"));
    assert!(
        message(&err).contains("launch_mode"),
        "{}",
        json::dumps(&err)
    );
}

/// test_team.py LedgerTest.test_a_new_round_has_an_empty_ledger
#[test]
fn test_a_new_round_has_an_empty_ledger() {
    let scratch = Scratch::new("ledger");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let (exit, out, _, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!(exit, 0);
    assert_eq!(
        (
            at(&out, &["entries"]),
            at(&out, &["diagnoses"]),
            at(&out, &["base"])
        ),
        (&j("[]"), &j("[]"), &Value::str("b45e"))
    );
}

/// test_team.py LedgerTest.test_a_ledger_note_does_not_overwrite_what_another_command_saved_meanwhile
#[test]
fn test_a_ledger_note_does_not_overwrite_what_another_command_saved_meanwhile() {
    let scratch = Scratch::new("ledgerfresh");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let store = Store::new(scratch.home());
    let now = Stamp::parse(support::SENT).expect("clock");
    let stale = store.load("t1", true).expect("load");
    let mut later = store.load("t1", true).expect("load");
    let check = j(&format!(
        r#"{{"candidate": "tip", "verdict": "pass", "checked_at": "{}"}}"#,
        support::SENT
    ));
    if let Some(Value::Object(dev)) = later
        .get_mut("workers")
        .and_then(Value::as_object_mut)
        .and_then(|w| w.get_mut("dev"))
    {
        dev.insert("check", check);
    }
    {
        let lock = store.lock("t1", true).expect("lock");
        store.save(&later, &lock).expect("save");
    }
    records::record_saved(
        &store,
        "t1",
        "package",
        &[
            ("candidate", Value::str("tip")),
            ("package", Value::str("/p.diff")),
        ],
        now,
    )
    .expect("note");
    let state = scratch.state("t1");
    assert_eq!(
        at(&state, &["workers", "dev", "check", "verdict"]),
        &Value::str("pass")
    );
    assert_eq!(
        at(&state, &["ledger", "0", "event"]),
        &Value::str("package")
    );
    assert_eq!(records::list(&stale, "ledger").len(), 0);
}

fn note(scratch: &Scratch, name: &str, text: &str) -> Value {
    let path = scratch.file(name, text.as_bytes());
    j(&format!(
        r#"{{"id": "s1", "path": {}, "sha256": "{}", "at": "{}"}}"#,
        json::string(&path.display().to_string()),
        support::sha256(text.as_bytes()),
        support::SENT
    ))
}

fn with_stows(scratch: &Scratch, stows: Vec<Value>) {
    let mut record = spawned("t1", &scratch.0);
    set(&mut record, &["stows"], Value::Array(stows));
    scratch.put("t1", &record);
}

/// test_team.py MemoryTest.test_a_stowed_note_is_read_back_with_its_time_and_marked_a_hint
#[test]
fn test_a_stowed_note_is_read_back_with_its_time_and_marked_a_hint() {
    let scratch = Scratch::new("resume");
    let text = "lead notes: dev is on round 2; reviewer pending\n";
    with_stows(&scratch, vec![note(&scratch, "note.md", text)]);
    let (exit, out, _, _) = scratch.cli(&["resume", "--task", "t1"]);
    assert_eq!(exit, 0);
    assert_eq!(
        (
            at(&out, &["id"]),
            at(&out, &["note"]),
            at(&out, &["hint"]),
            at(&out, &["stowed_at"])
        ),
        (
            &Value::str("s1"),
            &Value::str(text),
            &Value::Bool(true),
            &Value::str(support::SENT)
        )
    );
}

/// test_team.py MemoryTest.test_resume_reads_the_latest_stow_or_the_one_named
#[test]
fn test_resume_reads_the_latest_stow_or_the_one_named() {
    let scratch = Scratch::new("resumeid");
    let first = note(&scratch, "first.md", "first\n");
    let mut second = note(&scratch, "second.md", "second\n");
    set(&mut second, &["id"], Value::str("s2"));
    with_stows(&scratch, vec![first, second]);
    assert_eq!(
        at(&scratch.cli(&["resume", "--task", "t1"]).1, &["note"]),
        &Value::str("second\n")
    );
    assert_eq!(
        at(
            &scratch.cli(&["resume", "--task", "t1", "--id", "s1"]).1,
            &["note"]
        ),
        &Value::str("first\n")
    );
}

/// test_team.py MemoryTest.test_resume_counts_the_open_obligations
#[test]
fn test_resume_counts_the_open_obligations() {
    let scratch = Scratch::new("resumeopen");
    let mut record = spawned("t1", &scratch.0);
    set(
        &mut record,
        &["stows"],
        Value::Array(vec![note(&scratch, "note.md", "n\n")]),
    );
    set(
        &mut record,
        &["attention"],
        j(&format!(
            r#"[{{"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{}", "resolved_at": null, "resolution": null}}]"#,
            support::SENT
        )),
    );
    scratch.put("t1", &record);
    assert_eq!(
        at(
            &scratch.cli(&["resume", "--task", "t1"]).1,
            &["open_attention"]
        ),
        &Value::int(1)
    );
}

/// test_team.py MemoryTest.test_a_changed_or_missing_note_is_unverified_not_trusted
#[test]
fn test_a_changed_or_missing_note_is_unverified_not_trusted() {
    let scratch = Scratch::new("resumechanged");
    with_stows(&scratch, vec![note(&scratch, "note.md", "notes\n")]);
    let path = scratch.0.join("note.md");
    fs::write(&path, "notes\nedited\n").expect("edit");
    assert_eq!(
        code(&scratch.cli(&["resume", "--task", "t1"]).2),
        "memory_unverified"
    );
    fs::remove_file(&path).expect("remove");
    assert_eq!(
        code(&scratch.cli(&["resume", "--task", "t1"]).2),
        "memory_unverified"
    );
}

/// test_team.py MemoryTest.test_resume_without_a_stow_or_with_an_unknown_one_says_how_to_stow
#[test]
fn test_resume_without_a_stow_or_with_an_unknown_one_says_how_to_stow() {
    let scratch = Scratch::new("resumenone");
    with_stows(&scratch, vec![]);
    let (exit, _, err, _) = scratch.cli(&["resume", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "no_stow"));
    assert!(message(&err).contains("team stow"));
    with_stows(&scratch, vec![note(&scratch, "note.md", "n\n")]);
    assert_eq!(
        code(&scratch.cli(&["resume", "--task", "t1", "--id", "s9"]).2),
        "no_stow"
    );
}

fn retro(scratch: &Scratch, id: &str, text: &str, at_: &str) -> Value {
    let path = scratch.file(&format!("{id}.md"), text.as_bytes());
    j(&format!(
        r#"{{"id": "{id}", "path": {}, "sha256": "{}", "at": "{at_}", "covers": {{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 1}}}}"#,
        json::string(&path.display().to_string()),
        support::sha256(text.as_bytes())
    ))
}

fn with_retros(scratch: &Scratch, retros: Vec<Value>, dispatched: Option<&str>) {
    let mut record = spawned("t1", &scratch.0);
    set(&mut record, &["retros"], Value::Array(retros));
    if let Some(sent) = dispatched {
        set(
            &mut record,
            &["workers", "dev", "dispatches"],
            j(&format!(
                r#"[{{"nonce": "n", "report": "/r", "sent_at": "{sent}"}}]"#
            )),
        );
    }
    scratch.put("t1", &record);
}

/// test_team.py RetroTest.test_retros_lists_each_and_shows_one_with_its_text
#[test]
fn test_retros_lists_each_and_shows_one_with_its_text() {
    let scratch = Scratch::new("retros");
    let text = "schema_version: 1\n\n# Retrospective r1 — task t1\n";
    with_retros(
        &scratch,
        vec![retro(&scratch, "r1", text, support::SENT)],
        None,
    );
    let (exit, out, _, _) = scratch.cli(&["retros", "--task", "t1"]);
    assert_eq!(exit, 0);
    let listed = at(&out, &["retros", "0"]).as_object().expect("entry");
    assert_eq!(
        listed.keys().map(|k| k.to_lossy()).collect::<Vec<_>>(),
        ["id", "at", "covers", "path"]
    );
    let (exit, one, _, _) = scratch.cli(&["retros", "--task", "t1", "--id", "r1"]);
    assert_eq!((exit, at(&one, &["text"])), (0, &Value::str(text)));
}

/// test_team.py RetroTest.test_a_changed_or_missing_retrospective_is_unverified_and_an_unknown_id_is_refused
#[test]
fn test_a_changed_or_missing_retrospective_is_unverified_and_an_unknown_id_is_refused() {
    let scratch = Scratch::new("retrosbad");
    with_retros(
        &scratch,
        vec![retro(&scratch, "r1", "schema_version: 1\n", support::SENT)],
        None,
    );
    assert_eq!(
        code(&scratch.cli(&["retros", "--task", "t1", "--id", "r9"]).2),
        "no_retro"
    );
    let path = scratch.0.join("r1.md");
    fs::write(&path, "schema_version: 1\nedited\n").expect("edit");
    assert_eq!(
        code(&scratch.cli(&["retros", "--task", "t1", "--id", "r1"]).2),
        "retro_unverified"
    );
    fs::remove_file(&path).expect("remove");
    assert_eq!(
        code(&scratch.cli(&["retros", "--task", "t1", "--id", "r1"]).2),
        "retro_unverified"
    );
}

/// test_team.py RetroTest.test_a_retrospective_in_another_format_version_is_not_read
#[test]
fn test_a_retrospective_in_another_format_version_is_not_read() {
    let scratch = Scratch::new("retrosformat");
    with_retros(
        &scratch,
        vec![retro(&scratch, "r1", "schema_version: 2\n", support::SENT)],
        None,
    );
    let (exit, _, err, _) = scratch.cli(&["retros", "--task", "t1", "--id", "r1"]);
    assert_eq!((exit, code(&err)), (1, "retro_unverified"));
    assert!(message(&err).contains("format"));
}

fn due(scratch: &Scratch, now: &str) -> Value {
    let record = Store::new(scratch.home()).load("t1", true).expect("load");
    records::retro_due(&record, Stamp::parse(now).expect("clock")).expect("due")
}

/// test_team.py RetroCadenceTest.test_a_team_with_no_assignment_only_sets_its_baseline
#[test]
fn test_a_team_with_no_assignment_only_sets_its_baseline() {
    let scratch = Scratch::new("cadence0");
    with_retros(&scratch, vec![], None);
    let verdict = due(&scratch, support::SENT);
    assert_eq!(at(&verdict, &["due"]), &Value::Bool(false));
    assert!(
        at(&verdict, &["reason"])
            .as_str()
            .unwrap_or_default()
            .contains("baseline")
    );
}

/// test_team.py RetroCadenceTest.test_work_with_no_retrospective_is_due_at_once
#[test]
fn test_work_with_no_retrospective_is_due_at_once() {
    let scratch = Scratch::new("cadence1");
    with_retros(&scratch, vec![], Some(support::SENT));
    let verdict = due(&scratch, support::SENT);
    assert_eq!(
        (at(&verdict, &["due"]), at(&verdict, &["last_at"])),
        (&Value::Bool(true), &Value::Null)
    );
}

/// test_team.py RetroCadenceTest.test_a_retrospective_inside_the_interval_means_not_due
#[test]
fn test_a_retrospective_inside_the_interval_means_not_due() {
    let scratch = Scratch::new("cadence2");
    with_retros(
        &scratch,
        vec![retro(&scratch, "r1", "schema_version: 1\n", support::SENT)],
        Some(support::SENT),
    );
    let verdict = due(&scratch, "2026-11-08T11:59:59+00:00");
    assert_eq!(at(&verdict, &["due"]), &Value::Bool(false));
    assert_eq!(
        at(&verdict, &["reason"]),
        &Value::str("the last retrospective is 23 hours old (interval 24)")
    );
}

/// test_team.py RetroCadenceTest.test_a_retrospective_exactly_one_interval_old_is_due_again
#[test]
fn test_a_retrospective_exactly_one_interval_old_is_due_again() {
    let scratch = Scratch::new("cadence3");
    with_retros(
        &scratch,
        vec![retro(&scratch, "r1", "schema_version: 1\n", support::SENT)],
        Some(support::SENT),
    );
    let verdict = due(&scratch, "2026-11-08T12:00:00+00:00");
    assert_eq!(
        (at(&verdict, &["due"]), at(&verdict, &["last_at"])),
        (&Value::Bool(true), &Value::str(support::SENT))
    );
}

/// test_team.py RetroCadenceTest.test_a_missing_changed_or_foreign_format_retrospective_does_not_suppress_the_prompt
#[test]
fn test_a_missing_changed_or_foreign_format_retrospective_does_not_suppress_the_prompt() {
    let scratch = Scratch::new("cadence4");
    let mut changed = retro(&scratch, "r1", "schema_version: 1\n", support::SENT);
    set(&mut changed, &["sha256"], Value::str("0".repeat(64)));
    let foreign = retro(&scratch, "r2", "schema_version: 2\n", support::SENT);
    let mut missing = retro(&scratch, "r3", "schema_version: 1\n", support::SENT);
    set(&mut missing, &["path"], Value::str("/nonexistent/r3.md"));
    for entry in [changed, foreign, missing] {
        with_retros(&scratch, vec![entry], Some(support::SENT));
        let verdict = due(&scratch, support::SENT);
        assert_eq!(at(&verdict, &["due"]), &Value::Bool(true));
        assert!(
            at(&verdict, &["reason"])
                .as_str()
                .unwrap_or_default()
                .contains("verifies")
        );
    }
}

/// test_team.py RetroCadenceTest.test_an_unverified_newer_retrospective_does_not_hide_a_verified_older_one
#[test]
fn test_an_unverified_newer_retrospective_does_not_hide_a_verified_older_one() {
    let scratch = Scratch::new("cadence5");
    let older = retro(&scratch, "r1", "schema_version: 1\n", support::SENT);
    let mut newer = retro(
        &scratch,
        "r2",
        "schema_version: 1\n",
        "2026-11-08T11:00:00+00:00",
    );
    set(&mut newer, &["sha256"], Value::str("0".repeat(64)));
    with_retros(&scratch, vec![older, newer], Some(support::SENT));
    let verdict = due(&scratch, "2026-11-08T12:30:00+00:00");
    assert_eq!(
        (at(&verdict, &["due"]), at(&verdict, &["last_at"])),
        (&Value::Bool(true), &Value::str(support::SENT))
    );
}

/// test_team.py RetroCadenceTest.test_the_latest_retrospective_decides_not_the_oldest
#[test]
fn test_the_latest_retrospective_decides_not_the_oldest() {
    let scratch = Scratch::new("cadence6");
    let older = retro(&scratch, "r1", "schema_version: 1\n", support::SENT);
    let newer = retro(
        &scratch,
        "r2",
        "schema_version: 1\nsecond\n",
        "2026-11-08T11:00:00+00:00",
    );
    with_retros(&scratch, vec![older, newer], Some(support::SENT));
    let verdict = due(&scratch, "2026-11-08T12:30:00+00:00");
    assert_eq!(
        (at(&verdict, &["due"]), at(&verdict, &["last_at"])),
        (
            &Value::Bool(false),
            &Value::str("2026-11-08T11:00:00+00:00")
        )
    );
}

/// test_team.py ConcurrencyTest.test_migrating_an_old_record_takes_the_lock_and_a_current_record_never_does
#[test]
fn test_migrating_an_old_record_takes_the_lock_and_a_current_record_never_does() {
    let scratch = Scratch::new("lockonce");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let locks = || -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(scratch.home())
            .expect("home")
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".lock"))
            .collect();
        names.sort();
        names
    };
    assert_eq!(ledger_code(&scratch).0, 0);
    assert_eq!(locks(), Vec::<String>::new());
    scratch.put("t1", &support::as_version(&spawned("t1", &scratch.0), 6));
    assert_eq!(ledger_code(&scratch).0, 0);
    assert_eq!(
        (at(&scratch.state("t1"), &["schema_version"]), locks()),
        (&Value::int(16), vec!["t1.lock".to_string()])
    );
}

/// test_team.py ConcurrencyTest.test_saves_at_the_same_moment_never_collide_on_a_shared_temporary_file
#[test]
fn test_saves_at_the_same_moment_never_collide_on_a_shared_temporary_file() {
    let scratch = Scratch::new("saves");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let home = scratch.home();
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let home = home.clone();
            std::thread::spawn(move || {
                // Each thread is its own Store, as each process is: the flock serialises them.
                let store = Store::new(&home);
                for _ in 0..40 {
                    let lock = store.lock("t1", true).expect("lock");
                    let record = store.load("t1", true).expect("load");
                    store.save(&record, &lock).expect("save");
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("a saver");
    }
    assert_eq!(at(&scratch.state("t1"), &["task"]), &Value::str("t1"));
    let leftovers: Vec<_> = fs::read_dir(&home)
        .expect("home")
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}

/// test_team.py ConcurrencyTest.test_the_lock_is_a_file_beside_the_record_and_is_not_read_as_one
#[test]
fn test_the_lock_is_a_file_beside_the_record_and_is_not_read_as_one() {
    let scratch = Scratch::new("lockfile");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let store = Store::new(scratch.home());
    let now = Stamp::parse(support::SENT).expect("clock");
    records::record_saved(
        &store,
        "t1",
        "package",
        &[
            ("candidate", Value::str("c")),
            ("package", Value::str("/p")),
        ],
        now,
    )
    .expect("note");
    let mut names: Vec<String> = fs::read_dir(scratch.home())
        .expect("home")
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["t1.json", "t1.lock"]);
    assert_eq!(ledger_code(&scratch).0, 0);
}

/// A save needs its own task's lock: a guard for another name is refused and nothing is written.
#[test]
fn a_save_without_its_tasks_lock_is_refused_and_writes_nothing() {
    let scratch = Scratch::new("savelock");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let before = fs::read(scratch.record_path("t1")).expect("read");
    let store = Store::new(scratch.home());
    let record = store.load("t1", true).expect("load");
    let other = store.lock("t2", true).expect("lock");
    let refused = store.save(&record, &other).expect_err("refused");
    assert_eq!(refused.code(), "internal_error");
    assert_eq!(fs::read(scratch.record_path("t1")).expect("read"), before);
}

/// A record that is not UTF-8 is internal_error (Python's UnicodeDecodeError); one that is not JSON is state_corrupt.
#[test]
fn an_undecodable_record_fails_as_python_fails() {
    let scratch = Scratch::new("undecodable");
    fs::create_dir_all(scratch.home()).expect("home");
    fs::write(scratch.record_path("t1"), b"\xff").expect("write");
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "internal_error"));
    assert!(message(&err).contains("(UnicodeDecodeError)"));
    scratch.put_text("t1", "{");
    assert_eq!(ledger_code(&scratch), (1, "state_corrupt".to_string()));
}

/// A record that repeats a key is state_corrupt and names the key; the same record without the repeat reads.
#[test]
fn a_record_with_a_duplicate_key_is_state_corrupt() {
    let scratch = Scratch::new("duplicate");
    let text = json::dumps(&spawned("t1", &scratch.0));
    scratch.put_text("t1", &text);
    assert_eq!(ledger_code(&scratch).0, 0);
    scratch.put_text("t1", &text.replacen('{', r#"{"task": "t2", "#, 1));
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "state_corrupt"));
    assert_eq!(
        message(&err),
        format!(
            "{} is malformed: duplicate key 'task' — restore it, or remove it and run `team up` again",
            scratch.record_path("t1").display()
        )
    );
}

/// A record path that is a directory is io_failed, as Python's OSError is.
#[test]
fn a_record_that_is_a_directory_is_io_failed() {
    let scratch = Scratch::new("recorddir");
    fs::create_dir_all(scratch.record_path("t1")).expect("directory");
    let (exit, _, err, _) = scratch.cli(&["ledger", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "io_failed"));
    assert_eq!(
        message(&err),
        "IsADirectoryError failed: Is a directory — check the paths under REX_TEAM_HOME and the brief"
    );
}

/// `attention` lists only open obligations unless `--all`, and counts the open ones.
#[test]
fn attention_lists_open_obligations_and_all_with_all() {
    let scratch = Scratch::new("attention");
    let mut record = spawned("t1", &scratch.0);
    set(
        &mut record,
        &["attention"],
        j(&format!(
            r#"[{{"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{0}", "resolved_at": "{0}", "resolution": "ok"}},
                {{"id": "a2", "kind": "error", "role": "dev", "detail": "e", "opened_at": "{0}", "resolved_at": null, "resolution": null}}]"#,
            support::SENT
        )),
    );
    scratch.put("t1", &record);
    let (_, open, _, _) = scratch.cli(&["attention", "--task", "t1"]);
    assert_eq!(
        (at(&open, &["open"]), at(&open, &["entries", "0", "id"])),
        (&Value::int(1), &Value::str("a2"))
    );
    let (_, all, _, _) = scratch.cli(&["attention", "--task", "t1", "--all"]);
    assert_eq!(
        all.as_object()
            .and_then(|o| o.get("entries"))
            .and_then(Value::as_array)
            .map(Vec::len),
        Some(2)
    );
}

/// The owner migrates a fresh read taken under the lock, never the copy it read before the lock:
/// another writer's entry saved in between survives. Deterministic: the record starts as a FIFO, so the
/// test knows the reader has taken its lock-free copy before the record changes under the test's lock.
#[test]
fn an_owner_migrates_a_fresh_read_never_the_copy_it_read_before_the_lock() {
    let scratch = Scratch::new("freshread");
    fs::create_dir_all(scratch.home()).expect("home");
    let path = scratch.record_path("t1");
    let fifo = std::ffi::CString::new(path.display().to_string()).expect("path");
    // SAFETY: mkfifo reads a NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    let holder = Store::new(scratch.home());
    let lock = holder
        .lock("t1", true)
        .expect("the test holds the task lock");
    let reader = std::process::Command::new(env!("CARGO_BIN_EXE_rexlead"))
        .args(["ledger", "--task", "t1"])
        .env_clear()
        .env("REX_TEAM_HOME", scratch.home())
        .env("HOME", scratch.0.join("home"))
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("start the reader");
    let old = support::as_version(&spawned("t1", &scratch.0), 6);
    // Opening the FIFO for writing waits for the reader; closing it ends the reader's lock-free read.
    fs::write(&path, json::dumps(&old)).expect("feed the reader its copy");
    let mut current = spawned("t1", &scratch.0);
    set(
        &mut current,
        &["stows"],
        j(&format!(
            r#"[{{"id": "s1", "path": "/n.md", "sha256": "{}", "at": "{}"}}]"#,
            "0".repeat(64),
            support::SENT
        )),
    );
    let staged = scratch.home().join("staged.json");
    fs::write(&staged, json::dumps(&current)).expect("stage");
    fs::rename(&staged, &path).expect("another writer saves while the lock is held");
    drop(lock);
    let output = reader.wait_with_output().expect("the reader finishes");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        at(&scratch.state("t1"), &["stows", "0", "id"]),
        &Value::str("s1")
    );
}

#[test]
fn prior_fixes_require_a_valid_task_counter() {
    let scratch = Scratch::new("prior-fixes");
    for value in [Value::int(-1), Value::Bool(true), Value::str("1")] {
        let mut bad = spawned("t1", &scratch.0);
        set(&mut bad, &["prior_fixes"], value);
        scratch.put("t1", &bad);
        assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    }
    let mut unspent = spawned("t1", &scratch.0);
    set(&mut unspent, &["legacy_fixes"], Value::int(1));
    scratch.put("t1", &unspent);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
    let mut old = support::as_version(&spawned("t1", &scratch.0), 15);
    let migrated = migrated(&scratch, &old);
    assert_eq!(at(&migrated, &["prior_fixes"]), &Value::Null);
    set(&mut old, &["prior_fixes"], Value::int(0));
    scratch.put("t1", &old);
    assert_eq!(ledger_code(&scratch).1, "state_corrupt");
}
