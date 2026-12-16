//! `team diagnose`: the judge's ruling on an exhausted fix loop, through a
//! real developer branch and real detached checkouts for the investigator
//! and the judge. The fix rounds and
//! assignments `assign` would record are built by the fixture, each stamped
//! a millisecond after the last so the investigation follows the attempt.

mod gate_support;
mod support;

use gate_support::{Round, git, s};
use rexlead::json::{self, Value};
use std::cell::Cell;
use std::fs;
use std::path::Path;
use support::{SENT, at, code, j, message, set};

/// What a judge's report says, and which judge role writes it.
#[derive(Clone, Copy)]
struct Ruling<'a> {
    remedy: &'a str,
    bound: &'a str,
    extra: &'a str,
    reviewed: Option<&'a str>,
    assessment: Option<&'a str>,
    judge: &'a str,
}

struct Loop {
    round: Round,
    tip: String,
    ticks: Cell<u32>,
}

impl Loop {
    fn new(name: &str) -> Loop {
        let round = Round::new(name);
        round.writer("dev", "claude");
        let tip = round.base.clone();
        Loop {
            round,
            tip,
            ticks: Cell::new(0),
        }
    }

    /// The next instant: each assignment is stamped after the last.
    fn tick(&self) -> String {
        self.ticks.set(self.ticks.get() + 1);
        format!("2026-11-07T12:00:00.{:03}000+00:00", self.ticks.get())
    }

    fn fix_round(&self) {
        let at = self.tick();
        self.round.dispatch("dev", None, &at, true);
    }

    fn fix_rounds(&self) -> i64 {
        at(&self.round.state(), &["workers", "dev", "dispatches"])
            .as_array()
            .map_or(0, |d| {
                d.iter()
                    .filter(|x| at(x, &["fix"]) == &Value::Bool(true))
                    .count() as i64
            })
    }

    fn allowance(&self) -> i64 {
        2 + at(&self.round.state(), &["diagnoses"])
            .as_array()
            .map_or(0, |d| {
                d.iter()
                    .filter_map(|x| at(x, &["bound"]).as_int().and_then(|i| i.as_i64()))
                    .sum::<i64>()
            })
    }

    /// Fix rounds until the allowance is spent.
    fn exhaust(&self) {
        while self.fix_rounds() < self.allowance() {
            self.fix_round();
        }
    }

    /// `role`'s delivered report holding `body`; the worker is seated at the candidate first when absent.
    fn report(&self, role: &str, body: &str) -> String {
        if at(&self.round.state(), &["workers", role]).is_null() {
            self.round.reader(role, "codex", &self.tip);
        }
        let at = self.tick();
        let (_, report) = self.round.dispatch(role, Some(body), &at, false);
        report.display().to_string()
    }

    fn diagnose(
        &self,
        judge: &str,
        assessment: &str,
        candidate: &str,
    ) -> (u8, Value, Value, String) {
        self.round.cli(&[
            "diagnose",
            "--task",
            "t1",
            "--role",
            judge,
            "--assessment",
            assessment,
            "--candidate",
            candidate,
        ])
    }

    /// test_team.py DiagnoseTest.diagnosis.
    fn diagnosis(&self, r: Ruling) -> (u8, Value, Value, String) {
        let Ruling {
            remedy,
            bound,
            extra,
            reviewed,
            assessment,
            judge,
        } = r;
        let found = self.report("spec-investigator", "assessment of the loop\n");
        let mut lines = vec![
            format!("reviewed: {}", reviewed.unwrap_or(&self.tip)),
            format!("remedy: {remedy}"),
            format!("bound: {bound}"),
            format!("assessment: {}", assessment.unwrap_or(&found)),
        ];
        if !extra.is_empty() {
            lines.push(extra.to_string());
        }
        self.report(judge, &(lines.join("\n") + "\n"));
        self.diagnose(judge, "spec-investigator", &self.tip)
    }

    fn ruled(&self, remedy: &str, bound: &str) -> (u8, Value, Value, String) {
        self.diagnosis(Ruling {
            remedy,
            bound,
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge",
        })
    }

    fn refused(&self, expected: &str, r: Ruling) {
        let result = self.diagnosis(r);
        assert_eq!((result.0, code(&result.2)), (1, expected), "{result:?}");
    }

    fn open_kinds(&self) -> Vec<(String, String, bool)> {
        at(&self.round.state(), &["attention"])
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|e| {
                (
                    s(e, &["id"]).to_string(),
                    s(e, &["kind"]).to_string(),
                    at(e, &["resolved_at"]).is_null(),
                )
            })
            .collect()
    }

    fn diagnoses(&self) -> Vec<Value> {
        at(&self.round.state(), &["diagnoses"])
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    fn push_attention(&self, entry: Value) {
        self.round.edit(|r| {
            let mut list = at(r, &["attention"])
                .as_array()
                .cloned()
                .unwrap_or_default();
            list.push(entry);
            set(r, &["attention"], Value::Array(list));
        });
    }
}

/// Sets the `sent_at` of `role`'s latest dispatch.
fn set_last_sent(round: &Round, role: &str, sent: Value) {
    round.edit(|r| {
        let mut list = at(r, &["workers", role, "dispatches"])
            .as_array()
            .cloned()
            .unwrap_or_default();
        if let Some(last) = list.last_mut() {
            set(last, &["sent_at"], sent);
        }
        set(r, &["workers", role, "dispatches"], Value::Array(list));
    });
}

fn exhausted_obligation(id: &str, role: &str) -> Value {
    j(&format!(
        r#"{{"id": "{id}", "kind": "fix_exhausted", "role": "{role}", "detail": "d", "opened_at": "{SENT}", "resolved_at": null, "resolution": null}}"#
    ))
}

/// test_team.py DiagnoseTest.test_a_diagnosis_before_the_allowance_is_spent_is_refused
#[test]
fn test_a_diagnosis_before_the_allowance_is_spent_is_refused() {
    let l = Loop::new("early");
    l.fix_round();
    l.refused(
        "not_exhausted",
        Ruling {
            remedy: "continue",
            bound: "2",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge",
        },
    );
}

/// test_team.py DiagnoseTest.test_a_continue_remedy_adds_its_bound_to_the_allowance
#[test]
fn test_a_continue_remedy_adds_its_bound_to_the_allowance() {
    let l = Loop::new("continue");
    l.exhaust();
    let (exit, out, err, _) = l.ruled("continue", "2");
    assert_eq!(
        (
            exit,
            s(&out, &["remedy"]),
            at(&out, &["bound"]),
            at(&out, &["allowance"]),
            at(&out, &["diagnoses"])
        ),
        (
            0,
            "continue",
            &Value::int(2),
            &Value::int(4),
            &Value::int(1)
        ),
        "{err:?}"
    );
    let entry = &l.diagnoses()[0];
    let report = s(&out, &["report"]).to_string();
    assert_eq!(
        (
            s(entry, &["judge"]),
            s(entry, &["remedy"]),
            at(entry, &["bound"]),
            s(entry, &["candidate"]),
            s(entry, &["report"]),
            s(entry, &["recorded_at"])
        ),
        (
            "judge",
            "continue",
            &Value::int(2),
            l.tip.as_str(),
            report.as_str(),
            SENT
        )
    );
    assert_eq!(
        s(entry, &["report_sha256"]),
        support::sha256(&fs::read(&report).expect("report"))
    );
    assert_eq!(l.allowance(), 4);
}

/// test_team.py DiagnoseTest.test_a_stop_ruling_is_recorded_together_with_the_obligation_it_opens
#[test]
fn test_a_stop_ruling_is_recorded_together_with_the_obligation_it_opens() {
    let l = Loop::new("stop");
    l.exhaust();
    let (exit, out, _, _) = l.ruled("stop", "none");
    assert_eq!((exit, at(&out, &["bound"])), (0, &Value::Null));
    let remedies: Vec<String> = l
        .diagnoses()
        .iter()
        .map(|d| s(d, &["remedy"]).to_string())
        .collect();
    assert_eq!(remedies, ["stop"]);
    assert!(
        !l.diagnoses()[0]
            .as_object()
            .expect("entry")
            .contains_key("bound")
    );
    let record = l.round.state();
    let stopped = &at(&record, &["attention"]).as_array().expect("attention")[0];
    assert_eq!(
        (s(stopped, &["kind"]), s(stopped, &["role"])),
        ("stopped", "dev")
    );
    assert!(s(stopped, &["detail"]).contains(&format!("the judge ruled stop on {}", l.tip)));
}

/// test_team.py DiagnoseTest.test_a_ruling_resolves_the_exhaustion_it_answers_and_a_later_exhaustion_opens_a_new_obligation
#[test]
fn test_a_ruling_resolves_the_exhaustion_it_answers_and_a_later_exhaustion_opens_a_new_obligation()
{
    let l = Loop::new("resolves");
    l.exhaust();
    // The refused fix round past the allowance opens this obligation (`assign`).
    l.push_attention(exhausted_obligation("a1", "dev"));
    l.ruled("continue", "1");
    let entry = at(&l.round.state(), &["attention", "0"]).clone();
    assert_eq!(s(&entry, &["resolved_at"]), SENT);
    assert_eq!(
        s(&entry, &["resolution"]),
        "the judge ruled continue and granted 1 more fix round(s)"
    );
    l.exhaust();
    l.push_attention(exhausted_obligation("a2", "dev"));
    assert_eq!(
        l.open_kinds(),
        [
            ("a1".into(), "fix_exhausted".into(), false),
            ("a2".into(), "fix_exhausted".into(), true)
        ]
    );
}

/// test_team.py DiagnoseTest.test_a_stop_ruling_resolves_the_exhaustion_and_opens_stopped
#[test]
fn test_a_stop_ruling_resolves_the_exhaustion_and_opens_stopped() {
    let l = Loop::new("stop-resolves");
    l.exhaust();
    l.push_attention(exhausted_obligation("a1", "dev"));
    l.ruled("stop", "none");
    assert_eq!(
        l.open_kinds(),
        [
            ("a1".into(), "fix_exhausted".into(), false),
            ("a2".into(), "stopped".into(), true)
        ]
    );
    assert_eq!(
        s(&l.round.state(), &["attention", "0", "resolution"]),
        "the judge ruled stop"
    );
}

/// test_team.py DiagnoseTest.test_a_ruling_leaves_another_workers_obligation_alone
#[test]
fn test_a_ruling_leaves_another_workers_obligation_alone() {
    let l = Loop::new("other-worker");
    l.exhaust();
    l.push_attention(exhausted_obligation("a1", "dev"));
    l.push_attention(exhausted_obligation("a2", "other"));
    l.ruled("continue", "1");
    assert_eq!(
        l.open_kinds(),
        [
            ("a1".into(), "fix_exhausted".into(), false),
            ("a2".into(), "fix_exhausted".into(), true)
        ]
    );
}

/// test_team.py DiagnoseTest.test_a_diagnosis_after_a_stop_is_refused
#[test]
fn test_a_diagnosis_after_a_stop_is_refused() {
    let l = Loop::new("after-stop");
    l.exhaust();
    l.ruled("stop", "none");
    l.refused(
        "fix_stopped",
        Ruling {
            remedy: "continue",
            bound: "2",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge-2",
        },
    );
}

/// test_team.py DiagnoseTest.test_the_ladder_never_runs_backwards
#[test]
fn test_the_ladder_never_runs_backwards() {
    let l = Loop::new("backwards");
    l.exhaust();
    l.ruled("restructure", "1");
    l.exhaust();
    l.refused(
        "ladder_backwards",
        Ruling {
            remedy: "continue",
            bound: "1",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge-2",
        },
    );
}

/// test_team.py DiagnoseTest.test_repeating_a_rung_needs_a_progress_line
#[test]
fn test_repeating_a_rung_needs_a_progress_line() {
    let l = Loop::new("progress");
    l.exhaust();
    l.ruled("continue", "1");
    l.exhaust();
    l.refused(
        "progress_missing",
        Ruling {
            remedy: "continue",
            bound: "1",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge-2",
        },
    );
}

/// test_team.py DiagnoseTest.test_a_rung_may_repeat_once_with_progress_and_then_is_spent
#[test]
fn test_a_rung_may_repeat_once_with_progress_and_then_is_spent() {
    let l = Loop::new("rung");
    l.exhaust();
    l.ruled("continue", "1");
    l.exhaust();
    assert_eq!(
        l.diagnosis(Ruling {
            remedy: "continue",
            bound: "1",
            extra: "progress: the parser now rejects it",
            reviewed: None,
            assessment: None,
            judge: "judge-2"
        })
        .0,
        0
    );
    l.exhaust();
    l.refused(
        "rung_spent",
        Ruling {
            remedy: "continue",
            bound: "1",
            extra: "progress: more",
            reviewed: None,
            assessment: None,
            judge: "judge-3",
        },
    );
}

/// test_team.py DiagnoseTest.test_the_ladder_ends_a_task_before_a_sixth_diagnosis
#[test]
fn test_the_ladder_ends_a_task_before_a_sixth_diagnosis() {
    let l = Loop::new("sixth");
    l.exhaust();
    let remedies = [
        ("continue", ""),
        ("continue", "progress: p"),
        ("restructure", ""),
        ("restructure", "progress: p"),
    ];
    for (number, (remedy, extra)) in remedies.iter().enumerate() {
        let judge = format!("judge-{}", number + 1);
        let result = l.diagnosis(Ruling {
            remedy,
            bound: "1",
            extra,
            reviewed: None,
            assessment: None,
            judge: &judge,
        });
        assert_eq!(result.0, 0, "{result:?}");
        l.exhaust();
    }
    assert_eq!(
        code(
            &l.diagnosis(Ruling {
                remedy: "restructure",
                bound: "1",
                extra: "progress: p",
                reviewed: None,
                assessment: None,
                judge: "judge-9"
            })
            .2
        ),
        "rung_spent"
    );
}

/// test_team.py DiagnoseTest.test_a_bound_above_the_ceiling_or_missing_or_on_a_stop_is_refused
#[test]
fn test_a_bound_above_the_ceiling_or_missing_or_on_a_stop_is_refused() {
    let l = Loop::new("bounds");
    l.exhaust();
    for (remedy, bound) in [
        ("continue", "6"),
        ("continue", "0"),
        ("continue", "none"),
        ("stop", "3"),
    ] {
        l.refused(
            "bound_invalid",
            Ruling {
                remedy,
                bound,
                extra: "",
                reviewed: None,
                assessment: None,
                judge: "judge",
            },
        );
    }
}

/// test_team.py DiagnoseTest.test_a_remedy_outside_the_ladder_is_no_verdict
#[test]
fn test_a_remedy_outside_the_ladder_is_no_verdict() {
    let l = Loop::new("retry");
    l.exhaust();
    l.refused(
        "no_verdict",
        Ruling {
            remedy: "retry",
            bound: "2",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge",
        },
    );
}

/// test_team.py DiagnoseTest.test_a_report_that_reviews_another_commit_is_refused
#[test]
fn test_a_report_that_reviews_another_commit_is_refused() {
    let l = Loop::new("other-commit");
    l.exhaust();
    l.refused(
        "review_mismatch",
        Ruling {
            remedy: "continue",
            bound: "2",
            extra: "",
            reviewed: Some(&"0".repeat(40)),
            assessment: None,
            judge: "judge",
        },
    );
}

/// test_team.py DiagnoseTest.test_a_judge_that_does_not_cite_the_investigators_report_is_refused
#[test]
fn test_a_judge_that_does_not_cite_the_investigators_report_is_refused() {
    let l = Loop::new("no-cite");
    l.exhaust();
    l.refused(
        "assessment_mismatch",
        Ruling {
            remedy: "continue",
            bound: "2",
            extra: "",
            reviewed: None,
            assessment: Some("/elsewhere.md"),
            judge: "judge",
        },
    );
}

/// test_team.py DiagnoseTest.test_repeating_a_recorded_diagnosis_returns_it_without_recording_it_again
#[test]
fn test_repeating_a_recorded_diagnosis_returns_it_without_recording_it_again() {
    let l = Loop::new("replay");
    l.exhaust();
    let first = l.ruled("continue", "2");
    let again = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!(
        (
            again.0,
            s(&again.1, &["remedy"]),
            at(&again.1, &["bound"]),
            at(&again.1, &["diagnoses"]),
            at(&again.1, &["replayed"])
        ),
        (
            0,
            "continue",
            &Value::int(2),
            &Value::int(1),
            &Value::Bool(true)
        )
    );
    assert_eq!(l.diagnoses().len(), 1);
    assert_eq!(at(&first.1, &["allowance"]), at(&again.1, &["allowance"]));
}

/// test_team.py DiagnoseTest.test_a_replay_of_a_ruling_whose_report_changed_is_refused
#[test]
fn test_a_replay_of_a_ruling_whose_report_changed_is_refused() {
    let l = Loop::new("replay-tampered");
    l.exhaust();
    l.ruled("stop", "none");
    let report = s(&l.diagnoses()[0], &["report"]).to_string();
    let text = fs::read_to_string(&report).expect("report");
    fs::write(&report, text + "tampered\n").expect("tamper");
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "diagnosis_unverified"));
}

/// test_team.py DiagnoseTest.test_a_tampered_earlier_report_blocks_the_next_diagnosis
#[test]
fn test_a_tampered_earlier_report_blocks_the_next_diagnosis() {
    let l = Loop::new("tampered-earlier");
    l.exhaust();
    l.ruled("continue", "1");
    l.exhaust();
    let report = s(&l.diagnoses()[0], &["report"]).to_string();
    let text = fs::read_to_string(&report).expect("report");
    fs::write(&report, text + "tampered\n").expect("tamper");
    l.refused(
        "diagnosis_unverified",
        Ruling {
            remedy: "restructure",
            bound: "1",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge-2",
        },
    );
}

/// test_team.py DiagnoseTest.test_more_fix_rounds_than_the_allowance_is_an_inconsistent_record
#[test]
fn test_more_fix_rounds_than_the_allowance_is_an_inconsistent_record() {
    let l = Loop::new("overrun");
    l.exhaust();
    let found = l.report("spec-investigator", "assessment\n");
    l.report(
        "judge",
        &format!(
            "reviewed: {}\nremedy: continue\nbound: 1\nassessment: {found}\n",
            l.tip
        ),
    );
    l.round.edit(|r| {
        let mut list = at(r, &["workers", "dev", "dispatches"])
            .as_array()
            .cloned()
            .unwrap_or_default();
        list.push(j(&format!(
            r#"{{"nonce": "x", "report": "/r", "sent_at": "{SENT}", "fix": true}}"#
        )));
        set(r, &["workers", "dev", "dispatches"], Value::Array(list));
    });
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "fix_overrun"));
}

/// test_team.py DiagnoseTest.test_a_replay_for_another_candidate_or_assessment_is_refused
#[test]
fn test_a_replay_for_another_candidate_or_assessment_is_refused() {
    let l = Loop::new("replay-other");
    l.exhaust();
    l.ruled("continue", "2");
    let other = l.diagnose("judge", "spec-investigator", &"0".repeat(40));
    assert_eq!((other.0, code(&other.2)), (1, "candidate_mismatch"));
    l.report("spec-investigator-2", "another assessment\n");
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator-2", &l.tip);
    assert_eq!((exit, code(&err)), (1, "replay_mismatch"));
}

/// test_team.py DiagnoseTest.test_a_replay_still_validates_the_assessment_role
#[test]
fn test_a_replay_still_validates_the_assessment_role() {
    let l = Loop::new("replay-role");
    l.exhaust();
    l.ruled("continue", "2");
    let (exit, _, err, _) = l.diagnose("judge", "dev", &l.tip);
    assert_eq!((exit, code(&err)), (2, "usage_error"));
}

/// test_team.py DiagnoseTest.test_an_investigation_older_than_the_developers_latest_attempt_is_stale
#[test]
fn test_an_investigation_older_than_the_developers_latest_attempt_is_stale() {
    let l = Loop::new("stale");
    l.exhaust();
    let found = l.report("spec-investigator", "old\n");
    set_last_sent(&l.round, "dev", Value::str("2026-11-07T12:05:00+00:00"));
    l.report(
        "judge",
        &format!(
            "reviewed: {}\nremedy: continue\nbound: 1\nassessment: {found}\n",
            l.tip
        ),
    );
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "assessment_stale"));
}

/// test_team.py DiagnoseTest.test_only_a_judge_role_may_be_diagnosed_and_only_an_investigator_assessed
#[test]
fn test_only_a_judge_role_may_be_diagnosed_and_only_an_investigator_assessed() {
    let l = Loop::new("roles");
    l.exhaust();
    l.report(
        "review",
        &format!("reviewed: {}\nverdict: approve\n", l.tip),
    );
    assert_eq!(
        code(&l.diagnose("review", "spec-investigator", &l.tip).2),
        "usage_error"
    );
    l.report("judge", "x\n");
    let (exit, _, err, _) = l.diagnose("judge", "review", &l.tip);
    assert_eq!((exit, code(&err)), (2, "usage_error"));
}

/// test_team.py DiagnoseTest.test_a_diagnosis_is_refused_when_the_judge_checkout_moved
#[test]
fn test_a_diagnosis_is_refused_when_the_judge_checkout_moved() {
    let l = Loop::new("judge-moved");
    l.exhaust();
    let found = l.report("spec-investigator", "assessment\n");
    l.report(
        "judge",
        &format!(
            "reviewed: {}\nremedy: continue\nbound: 1\nassessment: {found}\n",
            l.tip
        ),
    );
    let judge = s(&l.round.state(), &["workers", "judge", "worktree"]).to_string();
    fs::write(Path::new(&judge).join("scratch.txt"), "x\n").expect("scratch");
    git(Path::new(&judge), &["add", "-A"]);
    git(Path::new(&judge), &["commit", "-qm", "moved"]);
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "checkout_moved"));
    assert!(l.diagnoses().is_empty());
}

/// test_team.py DiagnoseTest.test_an_investigation_assigned_at_the_same_instant_is_not_after_the_developer
#[test]
fn test_an_investigation_assigned_at_the_same_instant_is_not_after_the_developer() {
    let l = Loop::new("same-instant");
    l.exhaust();
    let found = l.report("spec-investigator", "assessment\n");
    l.report(
        "judge",
        &format!(
            "reviewed: {}\nremedy: continue\nbound: 1\nassessment: {found}\n",
            l.tip
        ),
    );
    let n = at(&l.round.state(), &["workers", "dev", "dispatches"])
        .as_array()
        .map_or(0, Vec::len);
    let sent = at(
        &l.round.state(),
        &[
            "workers",
            "dev",
            "dispatches",
            &(n - 1).to_string(),
            "sent_at",
        ],
    )
    .clone();
    set_last_sent(&l.round, "spec-investigator", sent);
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "assessment_stale"));
}

/// test_team.py DiagnoseTest.test_unknown_or_misnamed_roles_are_usage_errors_before_any_lookup
#[test]
fn test_unknown_or_misnamed_roles_are_usage_errors_before_any_lookup() {
    let l = Loop::new("misnamed");
    for (role, assessment) in [
        ("nobody", "spec-investigator"),
        ("judge", "nobody"),
        ("dev", "spec-investigator"),
        ("judge", "dev"),
    ] {
        let (exit, _, err, _) = l.diagnose(role, assessment, &l.tip);
        assert_eq!(
            (exit, code(&err)),
            (2, "usage_error"),
            "{role} {assessment}"
        );
    }
}

/// test_team.py DiagnoseTest.test_a_missing_assignment_names_every_role_that_lacks_one
#[test]
fn test_a_missing_assignment_names_every_role_that_lacks_one() {
    let l = Loop::new("unassigned");
    l.exhaust();
    l.round.reader("judge", "codex", &l.tip);
    l.round.reader("spec-investigator", "codex", &l.tip);
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "not_dispatched"));
    assert!(
        message(&err).contains("spec-investigator, judge"),
        "{}",
        message(&err)
    );
}

/// test_team.py DiagnoseTest.test_a_non_ascii_digit_bound_is_refused_not_a_crash
#[test]
fn test_a_non_ascii_digit_bound_is_refused_not_a_crash() {
    let l = Loop::new("superscript");
    l.exhaust();
    l.refused(
        "bound_invalid",
        Ruling {
            remedy: "continue",
            bound: "\u{b2}",
            extra: "",
            reviewed: None,
            assessment: None,
            judge: "judge",
        },
    );
}

#[test]
fn an_undelivered_judge_report_is_not_ruled_on() {
    let l = Loop::new("undelivered");
    l.exhaust();
    l.report("spec-investigator", "assessment\n");
    l.round.reader("judge", "codex", &l.tip);
    let at_ = l.tick();
    l.round.dispatch("judge", None, &at_, false);
    let (exit, _, err, _) = l.diagnose("judge", "spec-investigator", &l.tip);
    assert_eq!((exit, code(&err)), (1, "not_delivered"));
}

#[test]
fn a_refused_ruling_writes_nothing() {
    let l = Loop::new("writes-nothing");
    l.exhaust();
    let before = json::dumps(&l.round.state());
    let found = l.report("spec-investigator", "assessment\n");
    l.report(
        "judge",
        &format!(
            "reviewed: {}\nremedy: continue\nbound: 9\nassessment: {found}\n",
            l.tip
        ),
    );
    let staged = json::dumps(&l.round.state());
    assert_ne!(before, staged);
    assert_eq!(
        code(&l.diagnose("judge", "spec-investigator", &l.tip).2),
        "bound_invalid"
    );
    assert_eq!(json::dumps(&l.round.state()), staged);
}

#[test]
fn exhausted_schema_15_tasks_can_still_be_diagnosed() {
    for (spent, prior_bound) in [(3, 0), (5, 0), (7, 2)] {
        let l = Loop::new("legacy-exhaustion");
        if prior_bound != 0 {
            l.exhaust();
            assert_eq!(l.ruled("continue", "2").0, 0);
        }
        while l.fix_rounds() < spent {
            l.fix_round();
        }
        l.round.put(&support::as_version(&l.round.state(), 15));
        let (exit, out, err, _) = l.ruled("stop", "none");
        assert_eq!(exit, 0, "after {spent} fixes: {err:?}");
        assert_eq!(at(&out, &["allowance"]), &Value::int(spent));
        assert_eq!(l.fix_rounds(), spent);
        assert_eq!(
            at(&l.round.state(), &["legacy_fixes"]),
            &Value::int(spent - prior_bound - 2)
        );
    }
}
