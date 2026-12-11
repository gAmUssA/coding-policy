//! `standup`, with and without `--ask`, and the retrospective cadence
//! `status` and `standup` report.

mod fake_rex;
mod support;

use fake_rex::{AFTER, FIRST_BLOCK, Fail, FakeRex, Fixture, Write, event, s, status, status_with};
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use support::{at, j, set};

const ANSWER: &str = "DONE: wrote the parser\nPLAN: add tests\nBLOCKED: none\nREPORT: none\n";

fn rows(out: &Value) -> Vec<Value> {
    at(out, &["workers"])
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn row(out: &Value) -> Value {
    rows(out).into_iter().next().expect("a row")
}

fn attention(f: &Fixture) -> Vec<(String, String)> {
    at(&f.state(), &["attention"])
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| (s(e, &["kind"]).to_string(), s(e, &["role"]).to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// The answer file and the nonce a pasted question names.
fn answer_file(text: &str) -> (PathBuf, String) {
    let path = text
        .lines()
        .find_map(|l| {
            l.strip_prefix("    /")
                .map(|p| PathBuf::from(format!("/{p}")))
        })
        .expect("the question names its answer file");
    let nonce = text
        .split("task-nonce: ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("the question names its nonce")
        .to_string();
    (path, nonce)
}

/// The worker at `block` writes its answer as soon as the question is pasted, then ends its turn in `state`.
fn answering(
    fake: &Rc<FakeRex>,
    block: &str,
    body: &'static str,
    nonce_line: bool,
    state: &'static str,
) {
    let block = block.to_string();
    fake.respond(&block.clone(), move |fake, text| {
        let (path, nonce) = answer_file(text);
        let first = if nonce_line {
            format!("task-nonce: {nonce}\n")
        } else {
            String::new()
        };
        std::fs::write(path, first + body).expect("answer");
        let line = event(&block, &status(state, AFTER));
        fake.with(|s| s.queued = vec![line]);
    });
}

fn ask(f: &Fixture, fake: &Rc<FakeRex>, timeout: &str) -> fake_rex::Ran {
    f.cli(
        fake,
        &["standup", "--task", "t1", "--ask", "--timeout", timeout],
    )
}

fn pastes(fake: &Rc<FakeRex>) -> Vec<String> {
    fake.writes()
        .into_iter()
        .filter_map(|w| match w {
            Write::Paste(block, _) => Some(block),
            Write::Keys(..) => None,
        })
        .collect()
}

fn enters(fake: &Rc<FakeRex>, block: &str) -> usize {
    fake.writes()
        .iter()
        .filter(|w| matches!(w, Write::Keys(b, _) if b == block))
        .count()
}

// ---- StandupTest

#[test]
fn test_each_worker_has_a_row_with_its_live_state_and_a_table_to_present() {
    let f = Fixture::new("su-row");
    let fake = FakeRex::new();
    let block = s(&f.spawned(&fake, "dev", &[]).out, &["block"]).to_string();
    let brief = f.brief.display().to_string();
    f.cli(
        &fake,
        &[
            "assign", "--task", "t1", "--role", "dev", "--brief", &brief, "--fix",
        ],
    );
    fake.set_status(&block, status("working", AFTER));
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    assert_eq!(
        row(&out),
        j(
            r#"{"role": "dev", "agent": "claude", "state": "working", "dispatches": 1, "delivered": false, "fix_rounds": 1, "check": null, "open_attention": 0}"#
        )
    );
    let markdown = s(&out, &["markdown"]).to_string();
    let lines: Vec<&str> = markdown.split('\n').collect();
    assert_eq!(
        lines[3..],
        [
            "",
            "retrospective: due — work exists and no retrospective has been saved"
        ]
    );
    assert!(lines[0].starts_with("| role"));
    assert!(lines[1].chars().all(|c| "| -".contains(c)));
    assert!(lines[2].contains("working"));
    assert_eq!(
        lines[..3],
        [
            "| role | agent  | state   | sent | delivered | fix | check | open |",
            "| ---- | ------ | ------- | ---- | --------- | --- | ----- | ---- |",
            "| dev  | claude | working | 1    | False     | 1   | -     | 0    |",
        ]
    );
    let keys: Vec<String> = out
        .as_object()
        .expect("object")
        .keys()
        .map(|k| k.to_lossy())
        .collect();
    assert_eq!(
        keys,
        [
            "task",
            "base",
            "workers",
            "retro",
            "open_attention",
            "markdown"
        ]
    );
}

#[test]
fn test_a_reviewer_has_no_fix_rounds_and_a_worker_with_no_assignment_is_not_delivered_or_unknown() {
    let f = Fixture::new("su-reviewer");
    let fake = FakeRex::new();
    let tip = s(&f.spawned(&fake, "dev", &[]).out, &["commit"]).to_string();
    f.cli(
        &fake,
        &[
            "spawn",
            "--task",
            "t1",
            "--role",
            "review",
            "--agent",
            "codex",
            "--ref",
            &tip,
            "--read-only",
        ],
    );
    let by_role: HashMap<String, Value> = rows(&f.cli(&fake, &["standup", "--task", "t1"]).out)
        .into_iter()
        .map(|r| (s(&r, &["role"]).to_string(), r))
        .collect();
    assert_eq!(
        (
            at(&by_role["review"], &["fix_rounds"]),
            at(&by_role["review"], &["delivered"]),
            at(&by_role["dev"], &["fix_rounds"])
        ),
        (&Value::Null, &Value::Null, &Value::int(0))
    );
}

#[test]
fn test_open_obligations_are_counted_per_role_and_overall() {
    let f = Fixture::new("su-open");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    f.edit_state(|r| {
        set(r, &["attention"], j(r#"[
            {"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "2026-11-07T12:00:00+00:00", "resolved_at": null, "resolution": null},
            {"id": "a2", "kind": "error", "role": "dev", "detail": "d", "opened_at": "2026-11-07T12:00:00+00:00", "resolved_at": "2026-11-07T12:00:00+00:00", "resolution": "fixed"}]"#))
    });
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    assert_eq!(
        (
            at(&out, &["open_attention"]),
            at(&row(&out), &["open_attention"])
        ),
        (&Value::int(1), &Value::int(1))
    );
}

#[test]
fn test_a_round_with_no_workers_prints_only_the_header() {
    let f = Fixture::new("su-empty");
    let fake = FakeRex::new();
    f.up(&fake);
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    let markdown = s(&out, &["markdown"]).to_string();
    assert_eq!((rows(&out).len(), markdown.lines().count()), (0, 4));
    assert_eq!(
        markdown.lines().last(),
        Some("retrospective: not due — no assignment yet: the first one sets the baseline")
    );
}

#[test]
fn test_a_worker_whose_tab_is_gone_reads_unknown() {
    let f = Fixture::new("su-gone");
    let fake = FakeRex::new();
    let block = s(&f.spawned(&fake, "dev", &[]).out, &["block"]).to_string();
    fake.with(|s| s.statuses.retain(|(b, _)| *b != block));
    assert_eq!(
        s(
            &row(&f.cli(&fake, &["standup", "--task", "t1"]).out),
            &["state"]
        ),
        "unknown"
    );
}

// ---- StandupAskTest

fn spawned_block(f: &Fixture, fake: &Rc<FakeRex>, role: &str) -> String {
    s(&f.spawned(fake, role, &[]).out, &["block"]).to_string()
}

#[test]
fn test_a_ready_worker_answers_and_the_table_shows_its_four_lines() {
    let f = Fixture::new("sa-answers");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "done");
    let ran = ask(&f, &fake, "5");
    let r = row(&ran.out);
    assert_eq!((ran.code, s(&r, &["ask"])), (0, "answered"));
    assert_eq!(
        at(&r, &["answer"]),
        &j(
            r#"{"done": "wrote the parser", "plan": "add tests", "blocked": "none", "report": "none"}"#
        )
    );
    assert!(s(&ran.out, &["markdown"]).contains("dev (claude) [answered]: DONE: wrote the parser | PLAN: add tests | BLOCKED: none | REPORT: none"));
    let keys: Vec<String> = r
        .as_object()
        .expect("row")
        .keys()
        .map(|k| k.to_lossy())
        .collect();
    assert_eq!(
        keys,
        [
            "role",
            "agent",
            "state",
            "dispatches",
            "delivered",
            "fix_rounds",
            "check",
            "open_attention",
            "answer",
            "ask"
        ]
    );
}

/// Worker text that could steer a terminal reaches the markdown as visible escapes, as the board shows it; the JSON keeps it raw.
#[test]
fn test_the_markdown_escapes_worker_text_and_keeps_its_columns_aligned() {
    let f = Fixture::new("sa-escape");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(
        &fake,
        &block,
        "DONE: \u{1b}[2Jwiped \\ a\u{200b}b\nPLAN: x\nBLOCKED: none\nREPORT: none\n",
        true,
        "done",
    );
    let ran = ask(&f, &fake, "5");
    let r = row(&ran.out);
    assert_eq!(s(&r, &["ask"]), "answered");
    assert_eq!(s(&r, &["answer", "done"]), "\u{1b}[2Jwiped \\ a\u{200b}b");
    let markdown = s(&ran.out, &["markdown"]).to_string();
    assert!(
        markdown.contains("[answered]: DONE: \\x1b[2Jwiped \\\\ a\\u200bb | PLAN: x"),
        "{markdown}"
    );
    assert!(!markdown.contains('\u{1b}') && !markdown.contains('\u{200b}'));
    let mut steering = status("working", AFTER);
    set(&mut steering, &["state"], Value::str("work\u{1b}[31ming"));
    fake.set_status(&block, steering);
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    let markdown = s(&out, &["markdown"]).to_string();
    let lines: Vec<&str> = markdown.split('\n').collect();
    assert_eq!(s(&row(&out), &["state"]), "work\u{1b}[31ming");
    assert_eq!(
        lines[..3],
        [
            "| role | agent  | state           | sent | delivered | fix | check | open |",
            "| ---- | ------ | --------------- | ---- | --------- | --- | ----- | ---- |",
            "| dev  | claude | work\\x1b[31ming | 0    | -         | 0   | -     | 0    |",
        ]
    );
}

#[test]
fn test_the_question_names_the_labels_and_a_nonce_bound_file() {
    let f = Fixture::new("sa-question");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "done");
    ask(&f, &fake, "5");
    let writes = fake.writes();
    let Write::Paste(_, text) = &writes[0] else {
        panic!("{writes:?}")
    };
    for label in ["DONE:", "PLAN:", "BLOCKED:", "REPORT:"] {
        assert!(text.contains(label));
    }
    let (path, nonce) = answer_file(text);
    let name = path
        .file_name()
        .expect("name")
        .to_string_lossy()
        .into_owned();
    assert!(
        name.starts_with("standup-dev-")
            && name.ends_with(".md")
            && name.len() == "standup-dev-".len() + 8 + 3,
        "{name}"
    );
    assert!(
        nonce.len() == 16 && nonce.chars().all(|c| c.is_ascii_hexdigit()),
        "{nonce}"
    );
    assert_eq!(writes[1], Write::Keys(block, vec!["enter".into()]));
}

#[test]
fn test_a_busy_worker_is_not_interrupted_and_is_answered_from_the_record() {
    let f = Fixture::new("sa-busy");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    let brief = f.brief.display().to_string();
    f.cli(
        &fake,
        &["assign", "--task", "t1", "--role", "dev", "--brief", &brief],
    );
    fake.set_status(&block, status("working", AFTER));
    let writes = fake.writes().len();
    let r = row(&ask(&f, &fake, "5").out);
    assert_eq!(fake.writes().len(), writes);
    assert_eq!(s(&r, &["ask"]), "not_asked");
    assert_eq!(
        s(&r, &["answer", "done"]),
        "1 assignment(s); last report not delivered"
    );
    assert_eq!(
        (at(&r, &["answer", "plan"]), s(&r, &["answer", "blocked"])),
        (&Value::Null, "none")
    );
}

#[test]
fn test_an_unanswered_question_is_reported_not_failed() {
    let f = Fixture::new("sa-unanswered");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = ask(&f, &fake, "1");
    assert_eq!((ran.code, s(&row(&ran.out), &["ask"])), (0, "no_answer"));
    assert_eq!(
        s(&row(&ran.out), &["answer", "done"]),
        "0 assignment(s); none sent"
    );
}

#[test]
fn test_an_answer_without_this_questions_nonce_does_not_count() {
    let f = Fixture::new("sa-no-nonce");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, false, "done");
    assert_eq!(s(&row(&ask(&f, &fake, "5").out), &["ask"]), "no_answer");
}

#[test]
fn test_an_answer_with_none_of_the_labels_is_unparseable() {
    let f = Fixture::new("sa-unparseable");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, "all good here\n", true, "done");
    assert_eq!(s(&row(&ask(&f, &fake, "5").out), &["ask"]), "unparseable");
}

#[test]
fn test_a_refused_paste_is_reported_per_worker_and_opens_nothing() {
    let f = Fixture::new("sa-refused");
    let fake = FakeRex::new();
    fake.with(|s| s.fail_paste = Fail::Refuse);
    f.spawned(&fake, "dev", &[]);
    let ran = ask(&f, &fake, "5");
    assert_eq!((ran.code, s(&row(&ran.out), &["ask"])), (0, "refused"));
    assert!(!s(&row(&ran.out), &["error"]).is_empty());
    assert!(attention(&f).is_empty());
}

#[test]
fn test_the_question_asks_for_the_nonce_line_then_four_labels_and_nothing_else() {
    let f = Fixture::new("sa-question-shape");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "done");
    ask(&f, &fake, "5");
    let writes = fake.writes();
    let Write::Paste(_, text) = &writes[0] else {
        panic!("{writes:?}")
    };
    assert!(!text.contains("## BLOCKED"));
    assert!(!text.contains("complete report"));
    assert!(text.contains("First line of the file, exactly:\n\n    task-nonce: "));
    assert!(text.contains("exactly four\nlines"));
}

#[test]
fn test_a_worker_with_an_unconfirmed_delivery_open_is_never_pasted_over() {
    let f = Fixture::new("sa-unconfirmed-open");
    let fake = FakeRex::new();
    fake.with(|s| s.fail_paste = Fail::Timeout);
    f.spawned(&fake, "dev", &[]);
    let brief = f.brief.display().to_string();
    assert_eq!(
        f.cli(
            &fake,
            &["assign", "--task", "t1", "--role", "dev", "--brief", &brief]
        )
        .code(),
        "delivery_unconfirmed"
    );
    fake.with(|s| s.fail_paste = Fail::No);
    let writes = fake.writes().len();
    let r = row(&ask(&f, &fake, "5").out);
    assert_eq!(s(&r, &["ask"]), "not_asked");
    assert!(s(&r, &["error"]).contains("unconfirmed delivery is open"));
    assert_eq!(fake.writes().len(), writes);
    assert_eq!(
        s(&r, &["answer", "done"]),
        "1 assignment(s); last report not delivered"
    );
}

#[test]
fn test_a_silent_worker_row_shows_the_state_observed_after_the_wait() {
    let f = Fixture::new("sa-silent");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    // The worker starts a turn when the question lands and never finishes it: the real wait runs out its budget.
    let working = block.clone();
    fake.respond(&block, move |fake, _| {
        fake.set_status(&working, status("working", AFTER))
    });
    let r = row(&ask(&f, &fake, "1").out);
    assert_eq!(
        (s(&r, &["ask"]), s(&r, &["state"])),
        ("no_answer", "working")
    );
}

#[test]
fn test_a_paste_nobody_answered_is_unconfirmed_and_opens_an_obligation() {
    let f = Fixture::new("sa-paste-silent");
    let fake = FakeRex::new();
    fake.with(|s| s.fail_paste = Fail::Timeout);
    f.spawned(&fake, "dev", &[]);
    let r = row(&ask(&f, &fake, "5").out);
    assert_eq!(s(&r, &["ask"]), "unconfirmed");
    assert!(s(&r, &["error"]).contains("did not answer the paste"));
    assert_eq!(
        attention(&f),
        [("delivery_unconfirmed".to_string(), "dev".to_string())]
    );
    assert!(s(&f.state(), &["attention", "0", "detail"]).contains("unsubmitted standup question"));
}

#[test]
fn test_enter_failing_after_a_paste_is_unconfirmed_whether_refused_or_silent() {
    for (fail, reason) in [
        (Fail::Refuse, "was refused"),
        (Fail::Timeout, "got no answer"),
    ] {
        let f = Fixture::new("sa-enter-fails");
        let fake = FakeRex::new();
        fake.with(|s| s.fail_keys = fail);
        f.spawned(&fake, "dev", &[]);
        let r = row(&ask(&f, &fake, "5").out);
        assert_eq!(s(&r, &["ask"]), "unconfirmed");
        assert!(s(&r, &["error"]).contains(reason));
        assert_eq!(
            attention(&f)
                .into_iter()
                .map(|(k, _)| k)
                .collect::<Vec<_>>(),
            ["delivery_unconfirmed"]
        );
    }
}

/// A copilot worker whose Enter takes effect only on the `react_on`th press (0: never).
fn copilot_asked(f: &Rc<Fixture>, react_on: usize) -> (Rc<FakeRex>, Value) {
    let fake = FakeRex::new();
    f.up(&fake);
    assert_eq!(
        f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "copilot"
            ]
        )
        .code,
        0
    );
    let pasted = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = pasted.clone();
    fake.respond(FIRST_BLOCK, move |_, text| {
        sink.borrow_mut().push(text.to_string())
    });
    if react_on > 0 {
        fake.on_keys(FIRST_BLOCK, move |fake, presses| {
            if presses == react_on {
                let (path, nonce) = answer_file(pasted.borrow().last().expect("pasted"));
                std::fs::write(path, format!("task-nonce: {nonce}\n{ANSWER}")).expect("answer");
                fake.set_status(FIRST_BLOCK, status("done", AFTER));
                fake.with(|s| s.queued = vec![event(FIRST_BLOCK, &status("done", AFTER))]);
            }
        });
    }
    f.shorten(|t| t.submit_confirm_sec = 0.0);
    let ran = ask(f, &fake, "5");
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    let r = row(&ran.out);
    (fake, r)
}

#[test]
fn test_a_copilot_question_whose_enter_was_dropped_is_pressed_again_and_answered() {
    let f = Rc::new(Fixture::new("sa-copilot-again"));
    let (_, r) = copilot_asked(&f, 3);
    assert_eq!(
        (s(&r, &["ask"]), at(&r, &["error"])),
        ("answered", &Value::Null)
    );
    assert!(attention(&f).is_empty());
}

#[test]
fn test_a_copilot_question_that_never_reacts_is_unconfirmed_and_opens_an_obligation() {
    let f = Rc::new(Fixture::new("sa-copilot-never"));
    let (_, r) = copilot_asked(&f, 0);
    assert_eq!(s(&r, &["ask"]), "unconfirmed");
    assert!(s(&r, &["error"]).contains("did not react to the question after 4 Enter presses"));
    assert_eq!(
        attention(&f),
        [("delivery_unconfirmed".to_string(), "dev".to_string())]
    );
}

#[test]
fn test_copilot_enter_retries_stop_once_the_shared_timeout_is_spent() {
    let f = Rc::new(Fixture::new("sa-copilot-spent"));
    let fake = FakeRex::new();
    f.up(&fake);
    assert_eq!(
        f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "copilot"
            ]
        )
        .code,
        0
    );
    // Each Enter takes a minute of the lead's clock and the worker never reacts.
    let clock = f.clone();
    fake.on_keys(FIRST_BLOCK, move |_, _| {
        clock.offset.set(clock.offset.get() + 60.0)
    });
    f.shorten(|t| t.submit_confirm_sec = 0.0);
    let ran = ask(&f, &fake, "30");
    let r = row(&ran.out);
    assert_eq!(
        (ran.code, s(&r, &["ask"])),
        (0, "unconfirmed"),
        "{:?}",
        ran.err
    );
    assert!(s(&r, &["error"]).contains("--timeout budget ran out"));
    assert_eq!(
        enters(&fake, FIRST_BLOCK),
        1,
        "the first Enter only: the budget was spent before any retry"
    );
}

fn react_on_second(f: &Rc<Fixture>, fake: &Rc<FakeRex>, block: &str) {
    let pasted = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let sink = pasted.clone();
    fake.respond(block, move |_, text| {
        sink.borrow_mut().push(text.to_string())
    });
    let clock = f.clone();
    let target = block.to_string();
    fake.on_keys(block, move |fake, presses| {
        if presses == 2 {
            // The first Enter was dropped; the second takes.
            let (path, nonce) = answer_file(pasted.borrow().last().expect("pasted"));
            std::fs::write(path, format!("task-nonce: {nonce}\n{ANSWER}")).expect("answer");
            let at = Stamp::from_unix_micros(
                i64::try_from(clock.now().unix_micros().expect("aware") + 1_000_000)
                    .expect("micros"),
            );
            let done = status("done", &at.isoformat());
            fake.set_status(&target, done.clone());
            fake.with(|s| s.queued = vec![event(&target, &done)]);
        }
    });
}

#[test]
fn test_a_slow_copilot_worker_does_not_fail_a_healthy_one_asked_after_it() {
    let f = Rc::new(Fixture::new("sa-copilot-slow"));
    let fake = FakeRex::new();
    f.up(&fake);
    let slow = s(
        &f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "copilot",
            ],
        )
        .out,
        &["block"],
    )
    .to_string();
    let healthy = s(
        &f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev2", "--agent", "copilot",
            ],
        )
        .out,
        &["block"],
    )
    .to_string();
    // Each Enter to the slow worker costs ten seconds of the lead's clock and never takes effect.
    let clock = f.clone();
    fake.on_keys(&slow, move |_, _| {
        clock.offset.set(clock.offset.get() + 10.0)
    });
    react_on_second(&f, &fake, &healthy);
    f.shorten(|t| t.submit_confirm_sec = 0.0);
    let ran = ask(&f, &fake, "30");
    let asks: HashMap<String, String> = rows(&ran.out)
        .iter()
        .map(|r| (s(r, &["role"]).into(), s(r, &["ask"]).into()))
        .collect();
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        asks,
        HashMap::from([
            ("dev".into(), "unconfirmed".into()),
            ("dev2".into(), "answered".into())
        ])
    );
    assert_eq!(
        attention(&f)
            .into_iter()
            .map(|(_, r)| r)
            .collect::<Vec<_>>(),
        ["dev"]
    );
}

#[test]
fn test_a_short_timeout_still_presses_the_dropped_enter_again() {
    // Python jumps Rex's clock; here the waits are real and short: a 4s budget gives each Enter a 1s share.
    let f = Rc::new(Fixture::new("sa-short"));
    let fake = FakeRex::new();
    f.up(&fake);
    let block = s(
        &f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "copilot",
            ],
        )
        .out,
        &["block"],
    )
    .to_string();
    react_on_second(&f, &fake, &block);
    let ran = ask(&f, &fake, "4");
    assert_eq!(
        (ran.code, s(&row(&ran.out), &["ask"])),
        (0, "answered"),
        "{:?}",
        ran.err
    );
    assert_eq!(
        enters(&fake, &block),
        2,
        "the dropped Enter was pressed again within the short budget"
    );
}

#[test]
fn test_each_confirmation_wait_gets_only_its_share_of_the_timeout() {
    // Python records the budgets handed to Rex ([1.0, 0.0]); here the outcome they lead to is checked:
    // a 10s budget with each Enter costing 6s of the lead's clock allows two Enters, never four.
    let f = Rc::new(Fixture::new("sa-share"));
    let fake = FakeRex::new();
    f.up(&fake);
    let block = s(
        &f.cli(
            &fake,
            &[
                "spawn", "--task", "t1", "--role", "dev", "--agent", "copilot",
            ],
        )
        .out,
        &["block"],
    )
    .to_string();
    let clock = f.clone();
    fake.on_keys(&block, move |_, _| {
        clock.offset.set(clock.offset.get() + 6.0)
    });
    let ran = ask(&f, &fake, "10");
    let r = row(&ran.out);
    assert_eq!(
        (ran.code, s(&r, &["ask"])),
        (0, "unconfirmed"),
        "{:?}",
        ran.err
    );
    assert!(s(&r, &["error"]).contains("--timeout budget ran out"));
    assert_eq!(enters(&fake, &block), 2);
}

#[test]
fn test_the_waits_share_one_budget_instead_of_adding_up() {
    let f = Rc::new(Fixture::new("sa-one-budget"));
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let review = s(&f.spawned(&fake, "review", &[]).out, &["block"]).to_string();
    // The worker writes its answer but its status change reaches the lead only as a stream event.
    fake.respond(&review, |_, text| {
        let (path, nonce) = answer_file(text);
        std::fs::write(path, format!("task-nonce: {nonce}\n{ANSWER}")).expect("answer");
    });
    fake.with(|s| {
        s.event_batches = Some(vec![vec![], vec![event(&review, &status("done", AFTER))]])
    });
    // Opening the first wait's stream stands for dev's silent wait using the whole budget.
    let clock = f.clone();
    fake.on_events(move |_| clock.offset.set(clock.offset.get() + 1.0));
    let asks: HashMap<String, String> = rows(&ask(&f, &fake, "1").out)
        .iter()
        .map(|r| (s(r, &["role"]).into(), s(r, &["ask"]).into()))
        .collect();
    assert_eq!(
        asks,
        HashMap::from([
            ("dev".into(), "no_answer".into()),
            ("review".into(), "no_answer".into())
        ])
    );
}

#[test]
fn test_a_worker_still_gets_its_answer_when_the_budget_is_not_spent() {
    let f = Fixture::new("sa-in-budget");
    let fake = FakeRex::new();
    let review = s(&f.spawned(&fake, "review", &[]).out, &["block"]).to_string();
    fake.respond(&review, |_, text| {
        let (path, nonce) = answer_file(text);
        std::fs::write(path, format!("task-nonce: {nonce}\n{ANSWER}")).expect("answer");
    });
    fake.with(|s| s.event_batches = Some(vec![vec![event(&review, &status("done", AFTER))]]));
    assert_eq!(s(&row(&ask(&f, &fake, "5").out), &["ask"]), "answered");
}

#[test]
fn test_a_timeout_below_one_second_is_a_usage_error() {
    let f = Fixture::new("sa-zero");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = ask(&f, &fake, "0");
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    assert!(fake.writes().is_empty());
}

#[test]
fn test_a_rex_failure_while_waiting_is_named_not_called_silence() {
    let f = Fixture::new("sa-rex-fails");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "done");
    fake.with(|s| s.fail_events = true);
    let r = row(&ask(&f, &fake, "5").out);
    assert_eq!(s(&r, &["ask"]), "rex_failed");
    assert!(s(&r, &["error"]).contains("could not start"));
}

#[test]
fn test_an_answer_delivered_before_the_turn_ended_blocked_or_in_error_still_opens_the_obligation() {
    for state in ["blocked", "error"] {
        let f = Fixture::new("sa-ended");
        let fake = FakeRex::new();
        let block = spawned_block(&f, &fake, "dev");
        answering(&fake, &block, ANSWER, true, state);
        let r = row(&ask(&f, &fake, "5").out);
        assert_eq!((s(&r, &["ask"]), s(&r, &["state"])), ("answered", state));
        assert_eq!(s(&r, &["answer", "done"]), "wrote the parser");
        assert_eq!(attention(&f), [(state.to_string(), "dev".to_string())]);
    }
}

#[test]
fn test_a_timeout_that_is_not_a_finite_number_in_range_is_refused_before_any_question() {
    for value in ["nan", "inf", "-inf", "0", "0.5", "3601", "1e308"] {
        let f = Fixture::new("sa-range");
        let fake = FakeRex::new();
        f.spawned(&fake, "dev", &[]);
        let flag = format!("--timeout={value}");
        let ran = f.cli(&fake, &["standup", "--task", "t1", "--ask", &flag]);
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{value}");
        assert!(ran.message().contains("from 1 to 3600"));
        assert!(fake.writes().is_empty());
    }
}

#[test]
fn test_the_counts_returned_include_the_obligations_this_command_opened() {
    let f = Fixture::new("sa-counts");
    let fake = FakeRex::new();
    fake.with(|s| s.fail_keys = Fail::Refuse);
    f.spawned(&fake, "dev", &[]);
    let out = ask(&f, &fake, "5").out;
    assert_eq!(
        (
            at(&out, &["open_attention"]),
            at(&row(&out), &["open_attention"])
        ),
        (&Value::int(1), &Value::int(1))
    );
    let line = s(&out, &["markdown"])
        .lines()
        .find(|l| l.starts_with("| dev"))
        .expect("dev row")
        .to_string();
    assert!(line.trim_end_matches([' ', '|']).ends_with("| 1"), "{line}");
}

#[test]
fn test_the_counts_include_a_blocked_turn_the_command_saw() {
    let f = Fixture::new("sa-counts-blocked");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "blocked");
    let out = ask(&f, &fake, "5").out;
    assert_eq!(
        (
            at(&out, &["open_attention"]),
            at(&row(&out), &["open_attention"])
        ),
        (&Value::int(1), &Value::int(1))
    );
}

#[test]
fn test_a_worker_that_became_busy_since_the_rows_were_built_is_not_asked() {
    let f = Fixture::new("sa-became-busy");
    let fake = FakeRex::new();
    let dev = spawned_block(&f, &fake, "dev");
    let review = spawned_block(&f, &fake, "review");
    let (dev_block, review_block) = (dev.clone(), review.clone());
    fake.respond(&dev, move |fake, text| {
        let (path, nonce) = answer_file(text);
        std::fs::write(path, format!("task-nonce: {nonce}\n{ANSWER}")).expect("answer");
        fake.with(|s| s.queued = vec![event(&dev_block, &status("done", AFTER))]);
        // The lead assigned review while the question went to dev.
        fake.set_status(&review_block, status("working", AFTER));
    });
    let seen: HashMap<String, (String, String)> = rows(&ask(&f, &fake, "5").out)
        .iter()
        .map(|r| {
            (
                s(r, &["role"]).into(),
                (s(r, &["ask"]).into(), s(r, &["state"]).into()),
            )
        })
        .collect();
    assert_eq!(
        seen,
        HashMap::from([
            ("dev".into(), ("answered".into(), "done".into())),
            ("review".into(), ("not_asked".into(), "working".into())),
        ])
    );
    assert_eq!(pastes(&fake), [dev]);
}

#[test]
fn test_a_question_that_ends_blocked_is_named_and_opens_an_obligation() {
    let f = Fixture::new("sa-blocked");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    let target = block.clone();
    fake.respond(&block, move |fake, _| {
        let line = event(
            &target,
            &status_with("blocked", AFTER, &[("kind", Value::str("permission"))]),
        );
        fake.with(|s| s.queued = vec![line]);
    });
    let r = row(&ask(&f, &fake, "5").out);
    assert_eq!((s(&r, &["ask"]), s(&r, &["state"])), ("blocked", "blocked"));
    assert_eq!(attention(&f), [("blocked".to_string(), "dev".to_string())]);
}

#[test]
fn test_asking_records_no_assignment_and_changes_no_state_when_all_goes_well() {
    let f = Fixture::new("sa-no-state");
    let fake = FakeRex::new();
    let block = spawned_block(&f, &fake, "dev");
    answering(&fake, &block, ANSWER, true, "done");
    let before = std::fs::read(f.scratch.record_path("t1")).expect("before");
    ask(&f, &fake, "5");
    assert_eq!(
        std::fs::read(f.scratch.record_path("t1")).expect("after"),
        before
    );
}

#[test]
fn test_one_answer_covers_each_worker_separately() {
    let f = Fixture::new("sa-separately");
    let fake = FakeRex::new();
    let dev = spawned_block(&f, &fake, "dev");
    let review = spawned_block(&f, &fake, "review");
    answering(&fake, &dev, ANSWER, true, "done");
    fake.set_status(&review, status("working", AFTER));
    let asks: HashMap<String, String> = rows(&ask(&f, &fake, "5").out)
        .iter()
        .map(|r| (s(r, &["role"]).into(), s(r, &["ask"]).into()))
        .collect();
    assert_eq!(
        asks,
        HashMap::from([
            ("dev".into(), "answered".into()),
            ("review".into(), "not_asked".into())
        ])
    );
}

#[test]
fn test_standup_without_ask_is_unchanged() {
    let f = Fixture::new("sa-plain");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    assert!(at(&row(&out), &["answer"]).is_null());
    assert!(fake.writes().is_empty());
}

// ---- RetroCadenceTest

fn started(f: &Fixture, assigned: bool) -> Rc<FakeRex> {
    let fake = FakeRex::new();
    let block = spawned_block(f, &fake, "dev");
    if assigned {
        let brief = f.brief.display().to_string();
        f.cli(
            &fake,
            &["assign", "--task", "t1", "--role", "dev", "--brief", &brief],
        );
        fake.set_status(&block, status("working", AFTER));
    }
    fake
}

/// A saved retrospective at `hours_ago` before SENT whose file hashes to its record, unless `text` is None.
fn retro_at(f: &Fixture, seconds_ago: i64, text: Option<&str>) -> PathBuf {
    let mut record = f.state();
    let number = at(&record, &["retros"]).as_array().map_or(0, Vec::len) + 1;
    let path = f.root().join(format!("retro-{number}.md"));
    if let Some(text) = text {
        std::fs::write(&path, text).expect("retro");
    }
    let sent = Stamp::parse(support::SENT)
        .expect("SENT")
        .unix_micros()
        .expect("aware");
    let when = Stamp::from_unix_micros(
        i64::try_from(sent - i128::from(seconds_ago) * 1_000_000).expect("micros"),
    );
    let entry = rexlead::object! {
        "id" => format!("r{number}"),
        "path" => path.display().to_string(),
        "sha256" => support::sha256(text.unwrap_or_default().as_bytes()),
        "at" => when.isoformat(),
        "covers" => j(r#"{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 1}"#),
    };
    if let Some(list) = record
        .as_object_mut()
        .and_then(|r| r.get_mut("retros"))
        .and_then(Value::as_array_mut)
    {
        list.push(entry);
    }
    f.put_state(&record);
    path
}

const RETRO: &str = "schema_version: 1\n\n# Retrospective\n";
const HOUR: i64 = 3600;

fn due(f: &Fixture, fake: &Rc<FakeRex>) -> Value {
    at(&f.cli(fake, &["status", "--task", "t1"]).out, &["retro"]).clone()
}

#[test]
fn test_a_team_with_no_assignment_only_sets_its_baseline_through_status() {
    let f = Fixture::new("rc-baseline");
    let fake = started(&f, false);
    let retro = due(&f, &fake);
    assert_eq!(
        (at(&retro, &["due"]), at(&retro, &["last_at"])),
        (&Value::from(false), &Value::Null)
    );
    assert!(s(&retro, &["reason"]).contains("baseline"));
}

#[test]
fn test_work_with_no_retrospective_is_due_at_once_through_status() {
    let f = Fixture::new("rc-due");
    let fake = started(&f, true);
    let retro = due(&f, &fake);
    assert_eq!(
        (at(&retro, &["due"]), at(&retro, &["last_at"])),
        (&Value::from(true), &Value::Null)
    );
    assert!(s(&retro, &["reason"]).contains("no retrospective has been saved"));
}

#[test]
fn test_a_retrospective_inside_the_interval_means_not_due_through_status() {
    let f = Fixture::new("rc-inside");
    let fake = started(&f, true);
    retro_at(&f, 24 * HOUR - 1, Some(RETRO));
    let retro = due(&f, &fake);
    assert_eq!(
        (at(&retro, &["due"]), s(&retro, &["last_at"])),
        (&Value::from(false), "2026-11-06T12:00:01+00:00")
    );
}

#[test]
fn test_a_retrospective_exactly_one_interval_old_is_due_again_through_status() {
    let f = Fixture::new("rc-exact");
    let fake = started(&f, true);
    retro_at(&f, 24 * HOUR, Some(RETRO));
    let retro = due(&f, &fake);
    assert_eq!(at(&retro, &["due"]), &Value::from(true));
    assert!(s(&retro, &["reason"]).contains("24 hours old"));
}

#[test]
fn test_a_missing_changed_or_foreign_format_retrospective_does_not_suppress_the_prompt_through_status()
 {
    let f = Fixture::new("rc-missing");
    let fake = started(&f, true);
    retro_at(&f, HOUR, None);
    let retro = due(&f, &fake);
    assert_eq!(
        (at(&retro, &["due"]), at(&retro, &["last_at"])),
        (&Value::from(true), &Value::Null)
    );
    assert!(s(&retro, &["reason"]).contains("no saved retrospective verifies"));
    let f = Fixture::new("rc-changed");
    let fake = started(&f, true);
    let path = retro_at(&f, HOUR, Some(RETRO));
    assert_eq!(at(&due(&f, &fake), &["due"]), &Value::from(false));
    std::fs::write(&path, format!("{RETRO}edited\n")).expect("edit");
    assert_eq!(at(&due(&f, &fake), &["due"]), &Value::from(true));
    let f = Fixture::new("rc-foreign");
    let fake = started(&f, true);
    retro_at(&f, HOUR, Some("schema_version: 2\n\n# Retrospective\n"));
    assert_eq!(at(&due(&f, &fake), &["due"]), &Value::from(true));
}

#[test]
fn test_an_unverified_newer_retrospective_does_not_hide_a_verified_older_one_through_status() {
    let f = Fixture::new("rc-older-verified");
    let fake = started(&f, true);
    retro_at(&f, 30 * HOUR, Some(RETRO));
    retro_at(&f, HOUR, None);
    let retro = due(&f, &fake);
    assert_eq!(
        (at(&retro, &["due"]), s(&retro, &["last_at"])),
        (&Value::from(true), "2026-11-06T06:00:00+00:00")
    );
}

#[test]
fn test_the_latest_retrospective_decides_not_the_oldest_through_status() {
    let f = Fixture::new("rc-latest");
    let fake = started(&f, true);
    retro_at(&f, 9 * 24 * HOUR, Some(RETRO));
    retro_at(&f, HOUR, Some(RETRO));
    assert_eq!(at(&due(&f, &fake), &["due"]), &Value::from(false));
}

#[test]
fn test_saving_a_retrospective_clears_it_and_standup_says_so() {
    // The retrospective is written into the record as `team retro` saves it: `retro` belongs to the gate port.
    let f = Fixture::new("rc-clears");
    let fake = started(&f, true);
    assert_eq!(
        at(
            &f.cli(&fake, &["standup", "--task", "t1"]).out,
            &["retro", "due"]
        ),
        &Value::from(true)
    );
    retro_at(&f, 0, Some(RETRO));
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    assert_eq!(at(&out, &["retro", "due"]), &Value::from(false));
    assert!(
        s(&out, &["markdown"])
            .lines()
            .last()
            .unwrap_or_default()
            .starts_with("retrospective: not due")
    );
}

#[test]
fn test_due_never_blocks_a_command() {
    let f = Fixture::new("rc-never-blocks");
    let fake = started(&f, true);
    assert_eq!(at(&due(&f, &fake), &["due"]), &Value::from(true));
    for command in ["status", "standup", "ledger", "attention"] {
        assert_eq!(
            f.cli(&fake, &[command, "--task", "t1"]).code,
            0,
            "{command}"
        );
    }
}

#[test]
fn a_standup_row_carries_the_check_verdict_of_its_worker() {
    let f = Fixture::new("su-check");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    f.edit_state(|r| set(r, &["workers", "dev", "check"], j(r#"{"candidate": "c", "verdict": "pass", "checked_at": "2026-11-07T12:00:00+00:00"}"#)));
    let out = f.cli(&fake, &["standup", "--task", "t1"]).out;
    assert_eq!(s(&row(&out), &["check"]), "pass");
    assert!(json::dumps(&out).contains("| pass "));
}

#[test]
fn test_a_paste_or_enter_that_failed_unreadably_is_unconfirmed_and_opens_an_obligation() {
    for (paste, keys) in [(Fail::Io, Fail::No), (Fail::No, Fail::Io)] {
        let f = Fixture::new("sa-io");
        let fake = FakeRex::new();
        f.spawned(&fake, "dev", &[]);
        fake.with(|s| {
            s.fail_paste = paste;
            s.fail_keys = keys;
        });
        let ran = ask(&f, &fake, "5");
        assert_eq!(ran.code, 0, "{:?}", ran.err);
        let r = row(&ran.out);
        assert_eq!(s(&r, &["ask"]), "unconfirmed", "{paste:?} {keys:?}");
        assert!(
            s(&r, &["error"]).contains("Input/output error"),
            "{}",
            s(&r, &["error"])
        );
        assert_eq!(
            attention(&f),
            [("delivery_unconfirmed".to_string(), "dev".to_string())]
        );
        // The open obligation keeps a second standup from pasting over the prompt.
        fake.with(|s| {
            s.fail_paste = Fail::No;
            s.fail_keys = Fail::No;
        });
        let again = row(&ask(&f, &fake, "5").out);
        assert_eq!(s(&again, &["ask"]), "not_asked");
    }
}
