//! The judge's ruling as the fix loop meets it: `diagnose` together with
//! `assign --fix`, `wait`, `down` and `status`, through a real developer,
//! investigator and judge, driving both the session and the gate commands.

mod fake_rex;
mod support;

use fake_rex::{AFTER, BEFORE, FakeRex, Fixture, Ran, event, s, status};
use rexlead::json::Value;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use support::{SENT, at, j, set};

/// `DiagnoseTest`: a spawned developer at `tip`, every command a millisecond after the last.
struct Diag {
    f: Fixture,
    fake: Rc<FakeRex>,
    block: String,
    tip: String,
}

impl Diag {
    fn new(name: &str) -> Diag {
        let f = Fixture::new(name);
        let fake = FakeRex::new();
        let dev = f.spawned(&fake, "dev", &[]);
        let block = s(&dev.out, &["block"]).to_string();
        let tip = s(&dev.out, &["commit"]).to_string();
        Diag {
            f,
            fake,
            block,
            tip,
        }
    }

    /// One command, stamped a millisecond after the previous one (`DiagnoseTest.clock`).
    fn cli(&self, argv: &[&str]) -> Ran {
        self.f.offset.set(self.f.offset.get() + 0.001);
        self.f.cli(&self.fake, argv)
    }

    fn brief(&self) -> String {
        self.f.brief.display().to_string()
    }

    fn fix_round(&self) -> Ran {
        self.fake.set_status(&self.block, status("done", BEFORE));
        let brief = self.brief();
        let mut args = vec![
            "assign", "--task", "t1", "--role", "dev", "--brief", &brief, "--fix",
        ];
        if self.dev_status("fix_rounds") == 1 {
            args.extend(["--progress", "F1 passes, F2 still fails"]);
        }
        self.cli(&args)
    }

    fn dev_status(&self, field: &str) -> i64 {
        let out = self.cli(&["status", "--task", "t1"]).out;
        at(&out, &["workers", "dev", field])
            .as_int()
            .and_then(|i| i.as_i64())
            .expect("an integer")
    }

    fn exhaust(&self) {
        while self.dev_status("fix_rounds") < self.dev_status("fix_allowance") {
            let ran = self.fix_round();
            assert_eq!(ran.code, 0, "fix round: {:?}", ran.err);
        }
    }

    /// `role`'s delivered report holding `body`; a missing role is spawned read-only at the tip.
    fn report(&self, role: &str, body: &str) -> String {
        let block = if at(&self.f.state(), &["workers", role]).is_null() {
            let mut argv = vec![
                "spawn",
                "--task",
                "t1",
                "--role",
                role,
                "--agent",
                "codex",
                "--ref",
                &self.tip,
                "--read-only",
            ];
            if role.starts_with("judge") {
                argv.extend(["--effort", "high"]);
            }
            let ran = self.cli(&argv);
            assert_eq!(ran.code, 0, "spawn {role}: {:?}", ran.err);
            s(&ran.out, &["block"]).to_string()
        } else {
            s(&self.f.state(), &["workers", role, "block"]).to_string()
        };
        self.fake.set_status(&block, status("done", BEFORE));
        let brief = self.brief();
        let sent = self.cli(&["assign", "--task", "t1", "--role", role, "--brief", &brief]);
        assert_eq!(sent.code, 0, "assign {role}: {:?}", sent.err);
        let report = s(&sent.out, &["report"]).to_string();
        std::fs::write(
            &report,
            format!("task-nonce: {}\n\n{body}", s(&sent.out, &["nonce"])),
        )
        .expect("write the report");
        self.fake.queue(event(&block, &status("done", AFTER)));
        let waited = self.cli(&["wait", "--task", "t1", "--role", role, "--timeout", "5"]);
        assert_eq!(
            waited.out(&["delivered"]),
            &Value::Bool(true),
            "{:?}",
            waited.err
        );
        report
    }

    /// `DiagnoseTest.diagnosis` with the judge role `judge`.
    fn diagnosis(&self, remedy: &str, bound: &str) -> Ran {
        let found = self.report("spec-investigator", "assessment of the loop\n");
        let lines = [
            format!("reviewed: {}", self.tip),
            format!("remedy: {remedy}"),
            format!("bound: {bound}"),
            format!("assessment: {found}"),
        ];
        self.report("judge", &(lines.join("\n") + "\n"));
        self.cli(&[
            "diagnose",
            "--task",
            "t1",
            "--role",
            "judge",
            "--assessment",
            "spec-investigator",
            "--candidate",
            &self.tip,
        ])
    }

    fn first_report(&self) -> PathBuf {
        PathBuf::from(s(&self.f.state(), &["diagnoses", "0", "report"]))
    }

    fn status_code(&self) -> (u8, String) {
        let ran = self.cli(&["status", "--task", "t1"]);
        (ran.code, ran.code().to_string())
    }
}

/// A recorded diagnosis entry for the corrupt-record cases.
fn entry(nonce: &str, remedy: &str, bound: Option<i64>) -> Value {
    let mut e = j(&format!(
        r#"{{"judge": "judge", "nonce": "{nonce}", "remedy": "{remedy}", "candidate": "c", "assessment": "/r", "report": "/j", "report_sha256": "{}", "recorded_at": "{SENT}"}}"#,
        "0".repeat(64)
    ));
    if let Some(bound) = bound {
        set(&mut e, &["bound"], j(&bound.to_string()));
    }
    e
}

/// test_team.py DiagnoseTest.test_a_stop_remedy_ends_implementation
#[test]
fn test_a_stop_remedy_ends_implementation() {
    let d = Diag::new("diag-stop");
    d.exhaust();
    let ruled = d.diagnosis("stop", "none");
    assert_eq!(ruled.code, 0, "{:?}", ruled.err);
    assert_eq!(d.fix_round().code(), "fix_stopped");
}

/// test_team.py DiagnoseTest.test_a_ruling_whose_report_changed_grants_no_fix_round
#[test]
fn test_a_ruling_whose_report_changed_grants_no_fix_round() {
    let d = Diag::new("diag-changed");
    d.exhaust();
    assert_eq!(d.diagnosis("continue", "2").code, 0);
    let report = d.first_report();
    let text = std::fs::read_to_string(&report).expect("report");
    std::fs::write(&report, text + "tampered\n").expect("tamper");
    let brief = d.brief();
    let ran = d.cli(&[
        "assign", "--task", "t1", "--role", "dev", "--brief", &brief, "--fix",
    ]);
    assert_eq!((ran.code, ran.code()), (1, "diagnosis_unverified"));
}

/// test_team.py DiagnoseTest.test_a_judge_role_used_again_after_down_never_overwrites_a_recorded_report
#[test]
fn test_a_judge_role_used_again_after_down_never_overwrites_a_recorded_report() {
    let d = Diag::new("diag-reuse");
    d.exhaust();
    assert_eq!(d.diagnosis("continue", "1").code, 0);
    let recorded = d.first_report();
    let before = std::fs::read_to_string(&recorded).expect("report");
    let note = d.f.root().join("note.md");
    std::fs::write(&note, "what held up\n").expect("note");
    let note = note.display().to_string();
    assert_eq!(d.cli(&["retro", "--task", "t1", "--note", &note]).code, 0);
    assert_eq!(d.cli(&["down", "--task", "t1", "--role", "judge"]).code, 0);
    assert_eq!(
        d.cli(&["down", "--task", "t1", "--role", "spec-investigator"])
            .code,
        0
    );
    assert!(at(&d.f.state(), &["workers", "judge"]).is_null());
    d.exhaust();
    assert_eq!(d.diagnosis("restructure", "1").code, 0);
    assert_eq!(std::fs::read_to_string(&recorded).expect("report"), before);
    let reports: HashSet<String> = at(&d.f.state(), &["diagnoses"])
        .as_array()
        .expect("diagnoses")
        .iter()
        .map(|e| s(e, &["report"]).to_string())
        .collect();
    assert_eq!(reports.len(), 2);
    assert_eq!(d.fix_round().code, 0);
}

/// test_team.py DiagnoseTest.test_duplicate_diagnosis_nonces_are_corrupt
#[test]
fn test_duplicate_diagnosis_nonces_are_corrupt() {
    let d = Diag::new("diag-dup");
    d.f.edit_state(|r| {
        set(
            r,
            &["diagnoses"],
            Value::Array(vec![
                entry("same", "continue", Some(1)),
                entry("same", "restructure", Some(1)),
            ]),
        )
    });
    assert_eq!(d.status_code(), (1, "state_corrupt".to_string()));
    d.f.edit_state(|r| {
        set(
            r,
            &["diagnoses"],
            Value::Array(vec![
                entry("same", "continue", Some(1)),
                entry("other", "restructure", Some(1)),
            ]),
        )
    });
    assert_eq!(d.status_code().0, 0);
}

/// test_team.py DiagnoseTest.test_a_ruling_whose_report_is_gone_grants_no_fix_round
#[test]
fn test_a_ruling_whose_report_is_gone_grants_no_fix_round() {
    let d = Diag::new("diag-gone");
    d.exhaust();
    assert_eq!(d.diagnosis("continue", "2").code, 0);
    std::fs::remove_file(d.first_report()).expect("remove the report");
    d.fake.set_status(&d.block, status("done", BEFORE));
    let brief = d.brief();
    let ran = d.cli(&[
        "assign", "--task", "t1", "--role", "dev", "--brief", &brief, "--fix",
    ]);
    assert_eq!((ran.code, ran.code()), (1, "diagnosis_unverified"));
}

/// test_team.py DiagnoseTest.test_status_names_the_next_pair_of_diagnosis_roles
#[test]
fn test_status_names_the_next_pair_of_diagnosis_roles() {
    let d = Diag::new("diag-next");
    let next = |d: &Diag| {
        d.cli(&["status", "--task", "t1"])
            .out(&["next_diagnosis"])
            .clone()
    };
    assert_eq!(
        next(&d),
        j(r#"{"investigator": "spec-investigator-1", "judge": "judge-1"}"#)
    );
    d.exhaust();
    assert_eq!(d.diagnosis("continue", "1").code, 0);
    assert_eq!(
        next(&d),
        j(r#"{"investigator": "spec-investigator-2", "judge": "judge-2"}"#)
    );
}

/// test_team.py DiagnoseTest.test_a_malformed_diagnosis_sequence_is_corrupt
#[test]
fn test_a_malformed_diagnosis_sequence_is_corrupt() {
    let d = Diag::new("diag-sequence");
    let go = || entry("n", "continue", Some(1));
    let re = || entry("n", "restructure", Some(1));
    let stop = || entry("n", "stop", None);
    let sequences: Vec<Vec<Value>> = vec![
        vec![re(), go()],
        vec![go(), stop(), go()],
        vec![go(), go(), go()],
        vec![stop(), stop()],
        vec![go(), go(), re(), re(), re()],
        vec![go(), go(), go(), go(), go(), go()],
    ];
    for sequence in sequences {
        let remedies: Vec<String> = sequence
            .iter()
            .map(|e| s(e, &["remedy"]).to_string())
            .collect();
        d.f.edit_state(|r| set(r, &["diagnoses"], Value::Array(sequence)));
        assert_eq!(
            d.status_code(),
            (1, "state_corrupt".to_string()),
            "{remedies:?}"
        );
    }
    let valid: Vec<Value> = [go(), go(), re(), re(), stop()]
        .into_iter()
        .enumerate()
        .map(|(i, mut e)| {
            set(&mut e, &["nonce"], Value::str(format!("n{i}")));
            e
        })
        .collect();
    d.f.edit_state(|r| set(r, &["diagnoses"], Value::Array(valid)));
    assert_eq!(d.status_code().0, 0);
}

/// test_team.py DiagnoseTest.test_a_current_version_record_without_diagnoses_is_corrupt
#[test]
fn test_a_current_version_record_without_diagnoses_is_corrupt() {
    let d = Diag::new("diag-missing");
    d.f.edit_state(|r| {
        if let Value::Object(o) = r {
            o.remove("diagnoses");
        }
    });
    assert_eq!(d.status_code(), (1, "state_corrupt".to_string()));
}

#[test]
fn ordinary_assignment_cannot_restart_a_stopped_task() {
    let d = Diag::new("stop-plain");
    d.exhaust();
    assert_eq!(d.diagnosis("stop", "none").code, 0);
    d.fake.set_status(&d.block, status("done", BEFORE));
    let result = d.cli(&[
        "assign",
        "--task",
        "t1",
        "--role",
        "dev",
        "--brief",
        &d.brief(),
    ]);
    assert_eq!(result.code(), "fix_stopped");
}

#[test]
fn replacement_writer_keeps_the_task_budget() {
    let d = Diag::new("replace-writer");
    d.exhaust();
    let spent = d.dev_status("fix_rounds");
    assert_eq!(
        d.cli(&["retro", "--task", "t1", "--note", &d.brief()]).code,
        0
    );
    assert_eq!(d.cli(&["down", "--task", "t1", "--role", "dev"]).code, 0);
    assert_eq!(d.f.spawned(&d.fake, "dev", &[]).code, 0);
    assert_eq!(d.dev_status("fix_rounds"), spent);
    let result = d.cli(&[
        "assign",
        "--task",
        "t1",
        "--role",
        "dev",
        "--brief",
        &d.brief(),
    ]);
    assert_eq!(result.code(), "fix_exhausted");
}
