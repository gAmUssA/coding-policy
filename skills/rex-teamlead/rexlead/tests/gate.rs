//! The review gates: `candidate`, `verdict` and `package`, and the ledger
//! facts they record. Ported from test_team.py GateTest, LedgerTest and
//! AdvisoryRoleTest; the records `spawn` and `assign` write are built by
//! the fixture (tests/gate_support).

mod gate_support;
mod support;

use gate_support::{Round, git, s};
use rexlead::json::Value;
use std::fs;
use support::{SENT, at, code};

/// A reviewer seated at the candidate whose delivered report holds `body` (`{sha}` is the candidate).
fn reviewed(round: &Round, body: &str, role: &str) -> String {
    let (_, tip) = round.committed();
    round.reader(role, "codex", &tip);
    round.dispatch(role, Some(&body.replace("{sha}", &tip)), SENT, false);
    tip
}

fn verdict(round: &Round, role: &str, tip: &str) -> (u8, Value, Value, String) {
    round.cli(&[
        "verdict",
        "--task",
        "t1",
        "--role",
        role,
        "--candidate",
        tip,
    ])
}

fn refused(body: &str, expected: &str) {
    let round = Round::new("refused");
    let tip = reviewed(&round, body, "review");
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, expected), "{body}");
}

/// test_team.py GateTest.test_the_branch_tip_is_the_candidate
#[test]
fn test_the_branch_tip_is_the_candidate() {
    let round = Round::new("tip");
    let (_, tip) = round.committed();
    let (exit, out, _, _) =
        round.cli(&["candidate", "--task", "t1", "--role", "dev", "--sha", &tip]);
    assert_eq!(
        (exit, s(&out, &["candidate"]), s(&out, &["branch"])),
        (0, tip.as_str(), "team/t1-dev")
    );
}

/// test_team.py GateTest.test_a_reported_sha_that_is_not_the_tip_is_refused
#[test]
fn test_a_reported_sha_that_is_not_the_tip_is_refused() {
    let round = Round::new("not-tip");
    round.committed();
    for sha in [round.base.as_str(), "not-a-sha"] {
        let (exit, _, err, _) =
            round.cli(&["candidate", "--task", "t1", "--role", "dev", "--sha", sha]);
        assert_eq!((exit, code(&err)), (1, "candidate_mismatch"), "{sha}");
    }
}

#[test]
fn a_read_only_worker_has_no_candidate() {
    let round = Round::new("ro-candidate");
    let (_, tip) = round.committed();
    round.reader("review", "codex", &tip);
    let (exit, _, err, _) = round.cli(&[
        "candidate",
        "--task",
        "t1",
        "--role",
        "review",
        "--sha",
        &tip,
    ]);
    assert_eq!((exit, code(&err)), (2, "usage_error"));
}

/// test_team.py GateTest.test_a_review_of_the_candidate_with_a_verdict_passes
#[test]
fn test_a_review_of_the_candidate_with_a_verdict_passes() {
    let round = Round::new("approve");
    let tip = reviewed(&round, "reviewed: `{sha}`\n\nverdict: approve\n", "review");
    let (exit, out, _, _) = verdict(&round, "review", &tip);
    assert_eq!(
        (exit, s(&out, &["verdict"]), s(&out, &["reviewed"])),
        (0, "approve", tip.as_str())
    );
}

/// test_team.py GateTest.test_a_tester_report_with_pass_passes
#[test]
fn test_a_tester_report_with_pass_passes() {
    let round = Round::new("tester-pass");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: pass\n", "test");
    let (exit, out, _, _) = verdict(&round, "test", &tip);
    assert_eq!((exit, s(&out, &["verdict"])), (0, "pass"));
}

/// test_team.py GateTest.test_a_tester_report_with_fail_is_read_as_fail
#[test]
fn test_a_tester_report_with_fail_is_read_as_fail() {
    let round = Round::new("tester-fail");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: fail\n", "test");
    let (exit, out, _, _) = verdict(&round, "test", &tip);
    assert_eq!((exit, s(&out, &["verdict"])), (0, "fail"));
}

/// test_team.py GateTest.test_a_tester_report_with_a_review_verdict_is_refused
#[test]
fn test_a_tester_report_with_a_review_verdict_is_refused() {
    let round = Round::new("tester-approve");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: approve\n", "test");
    let (exit, _, err, _) = verdict(&round, "test", &tip);
    assert_eq!((exit, code(&err)), (1, "no_verdict"));
}

/// test_team.py GateTest.test_a_role_that_only_starts_with_test_is_a_reviewer_and_a_numbered_tester_is_not
#[test]
fn test_a_role_that_only_starts_with_test_is_a_reviewer_and_a_numbered_tester_is_not() {
    let round = Round::new("test-foo");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: pass\n", "test-foo");
    let (exit, _, err, _) = verdict(&round, "test-foo", &tip);
    assert_eq!((exit, code(&err)), (1, "no_verdict"));
}

/// test_team.py GateTest.test_a_numbered_tester_role_reads_pass_and_fail
#[test]
fn test_a_numbered_tester_role_reads_pass_and_fail() {
    let round = Round::new("test-2");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: fail\n", "test-2");
    let (exit, out, _, _) = verdict(&round, "test-2", &tip);
    assert_eq!((exit, s(&out, &["verdict"])), (0, "fail"));
}

/// test_team.py GateTest.test_a_reviewer_report_refuses_a_tester_verdict
#[test]
fn test_a_reviewer_report_refuses_a_tester_verdict() {
    refused("reviewed: {sha}\nverdict: pass\n", "no_verdict");
}

/// test_team.py GateTest.test_the_package_holds_base_to_candidate_and_is_rebuilt_identically
#[test]
fn test_the_package_holds_base_to_candidate_and_is_rebuilt_identically() {
    let round = Round::new("package");
    let (_, tip) = round.committed();
    let (exit, out, err, _) = round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    assert_eq!(exit, 0, "{err:?}");
    let text = fs::read_to_string(s(&out, &["package"])).expect("the package");
    let lines: Vec<&str> = text.lines().skip(1).take(3).collect();
    let base_line = format!("BASE: {}", s(&out, &["base"]));
    let head_line = format!("HEAD: {tip}");
    assert_eq!(
        (s(&out, &["candidate"]), lines),
        (
            tip.as_str(),
            vec!["schema_version: 1", base_line.as_str(), head_line.as_str()]
        )
    );
    assert!(text.contains("## Diff") && text.contains("+x = 2"));
    let again = round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    assert_eq!(
        (again.0, s(&again.1, &["package"])),
        (0, s(&out, &["package"]))
    );
}

/// test_team.py GateTest.test_a_package_holds_a_change_to_a_non_utf8_text_file
#[test]
fn test_a_package_holds_a_change_to_a_non_utf8_text_file() {
    let round = Round::new("latin1");
    let worktree = round.writer("dev", "claude");
    fs::write(worktree.join("lib.py"), b"x = '\xe9'\n").expect("lib.py");
    git(&worktree, &["commit", "-qam", "latin-1"]);
    let tip = git(&worktree, &["rev-parse", "HEAD"]);
    let (exit, out, err, _) = round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    assert_eq!(exit, 0, "{err:?}");
    let bytes = fs::read(s(&out, &["package"])).expect("the package");
    assert!(bytes.windows(8).any(|w| w == b"+x = '\xe9'"));
}

/// test_team.py GateTest.test_a_package_for_a_commit_that_is_not_the_branch_tip_is_refused
#[test]
fn test_a_package_for_a_commit_that_is_not_the_branch_tip_is_refused() {
    let round = Round::new("package-not-tip");
    round.committed();
    let (exit, _, err, _) = round.cli(&["package", "--task", "t1", "--candidate", &"0".repeat(40)]);
    assert_eq!((exit, code(&err)), (1, "candidate_mismatch"));
}

/// test_team.py GateTest.test_a_package_that_differs_from_the_one_on_disk_is_refused
#[test]
fn test_a_package_that_differs_from_the_one_on_disk_is_refused() {
    let round = Round::new("package-tampered");
    let (_, tip) = round.committed();
    let path = s(
        &round
            .cli(&["package", "--task", "t1", "--candidate", &tip])
            .1,
        &["package"],
    )
    .to_string();
    fs::write(&path, "tampered\n").expect("tamper");
    let (exit, _, err, _) = round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    assert_eq!((exit, code(&err)), (1, "package_conflict"));
    assert_eq!(fs::read_to_string(&path).expect("kept"), "tampered\n");
}

#[test]
fn a_package_path_that_is_a_symlink_is_refused_and_its_target_untouched() {
    let round = Round::new("package-symlink");
    let (_, tip) = round.committed();
    let reports = round.home().join("t1").join("reports");
    fs::create_dir_all(&reports).expect("reports");
    let target = round.root().join("elsewhere.txt");
    fs::write(&target, "keep\n").expect("target");
    let name = format!("review-{}..{}.diff", &round.base[..7], &tip[..7]);
    std::os::unix::fs::symlink(&target, reports.join(name)).expect("link");
    let (exit, _, err, _) = round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    assert_eq!((exit, code(&err)), (1, "unsafe_path"));
    assert_eq!(fs::read_to_string(&target).expect("target"), "keep\n");
    assert!(round.ledger().is_empty());
}

/// test_team.py GateTest.test_a_review_of_another_commit_is_refused
#[test]
fn test_a_review_of_another_commit_is_refused() {
    refused(
        &format!("reviewed: {}\nverdict: approve\n", "0".repeat(40)),
        "review_mismatch",
    );
}

/// test_team.py GateTest.test_a_review_naming_no_commit_is_refused
#[test]
fn test_a_review_naming_no_commit_is_refused() {
    refused("verdict: approve\n", "review_mismatch");
}

#[test]
fn a_review_mismatch_lists_the_found_lines_as_python_does() {
    let round = Round::new("found");
    let tip = reviewed(
        &round,
        "reviewed: abc\nreviewed: 'q'\nverdict: approve\n",
        "review",
    );
    let (_, _, err, _) = verdict(&round, "review", &tip);
    assert!(
        support::message(&err).contains(r#"(found ['abc', "'q'"])"#),
        "{}",
        support::message(&err)
    );
}

/// test_team.py GateTest.test_a_review_without_a_verdict_is_refused
#[test]
fn test_a_review_without_a_verdict_is_refused() {
    refused("reviewed: {sha}\nlooks fine\n", "no_verdict");
}

/// test_team.py GateTest.test_a_review_with_two_verdicts_is_refused
#[test]
fn test_a_review_with_two_verdicts_is_refused() {
    refused(
        "reviewed: {sha}\nverdict: approve\nverdict: changes-requested\n",
        "no_verdict",
    );
}

/// test_team.py GateTest.test_a_review_from_a_checkout_of_another_commit_is_refused
#[test]
fn test_a_review_from_a_checkout_of_another_commit_is_refused() {
    let round = Round::new("other-checkout");
    let (_, tip) = round.committed();
    round.reader("review", "codex", &round.base);
    round.dispatch(
        "review",
        Some(&format!("reviewed: {tip}\nverdict: approve\n")),
        SENT,
        false,
    );
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "review_mismatch"));
}

/// test_team.py GateTest.test_a_review_from_a_checkout_moved_after_spawn_is_refused
#[test]
fn test_a_review_from_a_checkout_moved_after_spawn_is_refused() {
    let round = Round::new("moved-checkout");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: approve\n", "review");
    let review = s(&round.state(), &["workers", "review", "worktree"]).to_string();
    git(
        std::path::Path::new(&review),
        &["commit", "-q", "--allow-empty", "-m", "drift"],
    );
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "review_mismatch"));
}

/// test_team.py GateTest.test_a_developer_branch_that_moved_past_the_review_is_refused
#[test]
fn test_a_developer_branch_that_moved_past_the_review_is_refused() {
    let round = Round::new("dev-moved");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: approve\n", "review");
    let dev = s(&round.state(), &["workers", "dev", "worktree"]).to_string();
    git(
        std::path::Path::new(&dev),
        &["commit", "-q", "--allow-empty", "-m", "late"],
    );
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "candidate_mismatch"));
}

/// test_team.py GateTest.test_an_undelivered_review_has_no_verdict_yet
#[test]
fn test_an_undelivered_review_has_no_verdict_yet() {
    let round = Round::new("undelivered");
    let (_, tip) = round.committed();
    round.reader("review", "codex", &tip);
    round.dispatch("review", None, SENT, false);
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "not_delivered"));
}

#[test]
fn a_reviewer_with_no_assignment_has_no_report_yet() {
    let round = Round::new("not-dispatched");
    let (_, tip) = round.committed();
    round.reader("review", "codex", &tip);
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "not_dispatched"));
}

/// test_team.py AdvisoryRoleTest.test_a_post_dev_architect_review_gates_through_the_same_verdict_as_the_reviewer
#[test]
fn test_a_post_dev_architect_review_gates_through_the_same_verdict_as_the_reviewer() {
    let round = Round::new("advisers");
    let (_, tip) = round.committed();
    for (role, body, expected) in [
        (
            "architect-2",
            "reviewed: {sha}\nverdict: changes-requested\n",
            "changes-requested",
        ),
        ("design-2", "reviewed: {sha}\nverdict: approve\n", "approve"),
    ] {
        round.reader(role, "codex", &tip);
        round.dispatch(role, Some(&body.replace("{sha}", &tip)), SENT, false);
        let (exit, out, err, _) = verdict(&round, role, &tip);
        assert_eq!(
            (exit, s(&out, &["verdict"])),
            (0, expected),
            "{role}: {err:?}"
        );
    }
}

fn check(round: &Round, tip: &str, command: &str) -> (u8, Value, Value, String) {
    round.cli(&[
        "check",
        "--task",
        "t1",
        "--role",
        "dev",
        "--candidate",
        tip,
        "--run",
        command,
    ])
}

/// test_team.py LedgerTest.test_a_check_is_recorded_once_and_a_changed_verdict_is_a_new_fact
#[test]
fn test_a_check_is_recorded_once_and_a_changed_verdict_is_a_new_fact() {
    let round = Round::new("ledger-check");
    let (_, tip) = round.committed();
    for command in ["true", "true", "false"] {
        check(&round, &tip, command);
    }
    let kinds: Vec<(String, String)> = round
        .ledger()
        .iter()
        .map(|e| (s(e, &["event"]).to_string(), s(e, &["verdict"]).to_string()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("check".into(), "pass".into()),
            ("check".into(), "fail".into())
        ]
    );
}

/// test_team.py LedgerTest.test_a_package_is_recorded_once
#[test]
fn test_a_package_is_recorded_once() {
    let round = Round::new("ledger-package");
    let (_, tip) = round.committed();
    for _ in 0..2 {
        round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    }
    let entries = round.ledger();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (s(&entries[0], &["event"]), s(&entries[0], &["candidate"])),
        ("package", tip.as_str())
    );
    assert!(s(&entries[0], &["package"]).ends_with(".diff"));
}

/// test_team.py LedgerTest.test_a_verdict_is_recorded_once_with_its_report
#[test]
fn test_a_verdict_is_recorded_once_with_its_report() {
    let round = Round::new("ledger-verdict");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: approve\n", "review");
    for _ in 0..2 {
        assert_eq!(verdict(&round, "review", &tip).0, 0);
    }
    let report = s(
        &round.state(),
        &["workers", "review", "dispatches", "0", "report"],
    )
    .to_string();
    let entries = round.ledger();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (
            s(&entries[0], &["event"]),
            s(&entries[0], &["role"]),
            s(&entries[0], &["verdict"]),
            s(&entries[0], &["report"])
        ),
        ("verdict", "review", "approve", report.as_str())
    );
}

/// test_team.py LedgerTest.test_a_result_that_changes_and_changes_back_is_recorded_each_time
#[test]
fn test_a_result_that_changes_and_changes_back_is_recorded_each_time() {
    let round = Round::new("ledger-back");
    let (_, tip) = round.committed();
    for command in ["true", "false", "true", "true"] {
        check(&round, &tip, command);
    }
    let verdicts: Vec<String> = round
        .ledger()
        .iter()
        .map(|e| s(e, &["verdict"]).to_string())
        .collect();
    assert_eq!(verdicts, ["pass", "fail", "pass"]);
}

/// test_team.py LedgerTest.test_a_refused_verdict_records_nothing
#[test]
fn test_a_refused_verdict_records_nothing() {
    let round = Round::new("ledger-refused");
    let (_, tip) = round.committed();
    assert_eq!(verdict(&round, "dev", &tip).0, 1);
    assert!(round.ledger().is_empty());
}

/// test_team.py LedgerTest.test_entries_keep_the_order_the_facts_arrived_in
#[test]
fn test_entries_keep_the_order_the_facts_arrived_in() {
    let round = Round::new("ledger-order");
    let (_, tip) = round.committed();
    round.cli(&["package", "--task", "t1", "--candidate", &tip]);
    check(&round, &tip, "true");
    let events: Vec<String> = round
        .ledger()
        .iter()
        .map(|e| s(e, &["event"]).to_string())
        .collect();
    assert_eq!(events, ["package", "check"]);
    assert_eq!(at(&round.ledger()[0], &["at"]), &Value::str(SENT));
}

#[test]
fn a_verdict_with_two_writers_names_them() {
    let round = Round::new("two-writers");
    let tip = reviewed(&round, "reviewed: {sha}\nverdict: approve\n", "review");
    round.writer("dev-2", "codex");
    let (exit, _, err, _) = verdict(&round, "review", &tip);
    assert_eq!((exit, code(&err)), (1, "candidate_mismatch"));
    assert!(support::message(&err).contains("the task has 2 writers (dev, dev-2), not one — the verdict needs exactly one developer branch"));
}
