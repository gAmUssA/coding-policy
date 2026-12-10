//! The Rex client (`rex.py` `Rex`): its failures withhold Rex's stderr, its
//! waits read the event stream and re-read a missed change, and the process
//! transport kills and reaps a call or a stream that outlives its budget.
//! Real processes here are shell scripts in a scratch directory, never Rex.

mod fake_rex;
mod support;

use fake_rex::{FakeRex, FakeTransport, LEAD, SESSION, Stream, event, status};
use rexlead::commands::session::rex::{
    CallError, Done, EventStream, ProcessTransport, Rex, RexError, Transport, status_event,
};
use rexlead::json::{self, Object, Text, Value};
use std::ffi::OsString;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use support::Scratch;

type Runner = Box<dyn Fn(&[String]) -> Result<Done, CallError>>;
type Opener = Box<dyn Fn() -> io::Result<Box<dyn EventStream>>>;

/// A transport of two closures, as `rex.py` takes a `runner` and an `events` opener.
struct Fns(Runner, Opener);

impl Transport for Fns {
    fn run(&self, argv: &[OsString]) -> Result<Done, CallError> {
        let argv: Vec<String> = argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        (self.0)(&argv)
    }

    fn events(&self, _argv: &[OsString]) -> io::Result<Box<dyn EventStream>> {
        (self.1)()
    }
}

fn done(code: i32, stdout: &str) -> Result<Done, CallError> {
    Ok(Done {
        code,
        stdout: stdout.as_bytes().to_vec(),
    })
}

fn never() -> Opener {
    Box::new(|| Ok(Box::new(Stream::new(Vec::new(), false)) as Box<dyn EventStream>))
}

fn client(runner: impl Fn(&[String]) -> Result<Done, CallError> + 'static, events: Opener) -> Rex {
    Rex::new(
        OsString::from("rex"),
        Rc::new(Fns(Box::new(runner), events)),
    )
}

fn t(text: &str) -> Text {
    Text::from(text)
}

fn state_is(wanted: &'static str) -> impl FnMut(Option<&Object>) -> bool {
    move |r| r.and_then(|r| r.get("state")).and_then(Value::as_str) == Some(wanted)
}

fn message(err: RexError) -> String {
    err.message()
}

#[test]
fn test_a_failing_rex_command_withholds_its_stderr() {
    // The runner's stderr would carry a synthetic token; the client never reads it.
    let rex = client(|_| done(1, ""), never());
    let err = message(rex.run(&[OsString::from("ls")]).expect_err("exit 1"));
    assert!(err.contains("`rex ls` exited 1"), "{err}");
    assert!(err.contains("check the server with `rex whoami`"), "{err}");
    assert!(!err.contains("ghp_"), "{err}");
}

#[test]
fn test_a_succeeding_rex_command_still_returns_its_output() {
    let rex = client(|_| done(0, "ok"), never());
    assert_eq!(rex.run(&[OsString::from("ls")]).expect("ok"), "ok");
}

#[test]
fn test_failure_with_text_withholds_rex_stderr() {
    let rex = client(|_| done(1, ""), never());
    let err = rex
        .paste(&t(SESSION), &t(LEAD), &t("hunter2"))
        .expect_err("refused");
    assert!(matches!(
        err,
        RexError::Failed {
            timed_out: false,
            ..
        }
    ));
    assert!(!message(err).contains("hunter2"));
}

#[test]
fn test_read_failure_withholds_rex_stderr() {
    let rex = client(|_| done(1, "session not found"), never());
    let err = message(rex.sessions().expect_err("refused"));
    assert!(!err.contains("session not found"), "{err}");
}

#[test]
fn test_missing_binary() {
    let rex = client(|_| Err(CallError::NotFound), never());
    let err = rex.sessions().expect_err("missing");
    assert!(matches!(err, RexError::Failed { .. }));
    assert!(message(err).contains("install Rex or pass --rex with its path"));
}

#[test]
fn test_wait_status_times_out_at_its_deadline() {
    let fake = FakeRex::new();
    fake.set_status(LEAD, status("working", fake_rex::AFTER));
    let rex = Rex::new(OsString::from("rex"), Rc::new(FakeTransport(fake.clone())));
    let err = rex
        .wait_status(&t(SESSION), &t(LEAD), &mut state_is("done"), 0.0)
        .expect_err("times out");
    assert!(matches!(err, RexError::Timeout(_)), "{err:?}");
}

#[test]
fn test_wait_status_rereads_a_change_the_stream_missed() {
    let reads = Rc::new(std::cell::Cell::new(0));
    let counted = reads.clone();
    let rex = client(
        move |argv| {
            assert_eq!(argv[1], "do", "{argv:?}");
            counted.set(counted.get() + 1);
            let state = if counted.get() > 1 { "done" } else { "working" };
            done(
                0,
                &json::dumps(
                    &rexlead::object! { "records" => vec![status(state, fake_rex::AFTER)] },
                ),
            )
        },
        never(),
    );
    let record = rex
        .wait_status(&t(SESSION), &t(LEAD), &mut state_is("done"), 5.0)
        .expect("accepted")
        .unwrap_or_default();
    assert_eq!(
        (record.get("state").and_then(Value::as_str), reads.get()),
        (Some("done"), 2)
    );
}

#[test]
fn test_a_missing_rex_binary_names_the_fix_when_waiting() {
    let rex = Rex::new(
        OsString::from("/nonexistent/rex"),
        Rc::new(Fns(
            Box::new(|_| done(0, r#"{"records": []}"#)),
            Box::new(|| Err(io::Error::from_raw_os_error(libc::ENOENT))),
        )),
    );
    let err = message(
        rex.wait_status(&t(SESSION), &t(LEAD), &mut |_| false, 1.0)
            .expect_err("cannot start"),
    );
    assert!(err.contains("--rex"), "{err}");
    assert!(err.contains("/nonexistent/rex events"), "{err}");
}

#[test]
fn test_wait_status_accepts_a_status_from_the_stream() {
    let rex = client(
        |_| {
            done(
                0,
                &json::dumps(
                    &rexlead::object! { "records" => vec![status("working", fake_rex::AFTER)] },
                ),
            )
        },
        Box::new(|| {
            let line = event(LEAD, &status("done", fake_rex::AFTER));
            Ok(Box::new(Stream::new(line.into_bytes(), false)) as Box<dyn EventStream>)
        }),
    );
    let record = rex
        .wait_status(&t(SESSION), &t(LEAD), &mut state_is("done"), 5.0)
        .expect("accepted")
        .unwrap_or_default();
    assert_eq!(record.get("state").and_then(Value::as_str), Some("done"));
}

#[test]
fn test_child_records_do_not_count() {
    let mut line = support::j(&event(LEAD, &status("done", fake_rex::AFTER)));
    support::set(
        &mut line,
        &["payload", "event", "payload", "payload", "id"],
        Value::str("build/test"),
    );
    assert_eq!(status_event(&json::dumps(&line), &t(LEAD)), None);
}

#[test]
fn a_closed_event_stream_is_a_rex_failure_naming_the_next_step() {
    let rex = client(
        |_| done(0, r#"{"records": []}"#),
        Box::new(|| Ok(Box::new(Stream::new(Vec::new(), true)) as Box<dyn EventStream>)),
    );
    let err = message(
        rex.wait_status(&t(SESSION), &t(LEAD), &mut |_| false, 5.0)
            .expect_err("closed"),
    );
    assert!(err.contains("the Rex event stream closed"), "{err}");
}

#[test]
fn a_timed_out_call_is_kept_apart_from_a_refused_one() {
    let rex = client(|_| Err(CallError::TimedOut), never());
    let err = rex
        .keys(&t(SESSION), &t(LEAD), &["enter"])
        .expect_err("timed out");
    assert!(
        matches!(
            err,
            RexError::Failed {
                timed_out: true,
                ..
            }
        ),
        "{err:?}"
    );
    assert!(message(err).contains("did not answer within 30s"));
}

#[test]
fn non_json_output_says_to_update_rex() {
    let rex = client(|_| done(0, "not json"), never());
    let err = message(rex.sessions().expect_err("non-JSON"));
    assert!(
        err.contains("returned non-JSON output — update Rex and retry"),
        "{err}"
    );
}

#[test]
fn a_block_list_of_the_wrong_shape_is_refused_and_a_gone_session_has_no_blocks() {
    let fake = FakeRex::new();
    fake.with(|s| s.bad_blocks = true);
    let rex = Rex::new(OsString::from("rex"), Rc::new(FakeTransport(fake.clone())));
    let err = message(rex.live_blocks(&t(SESSION)).expect_err("bad blocks"));
    assert!(err.contains("no valid block list"), "{err}");
    fake.with(|s| s.live.clear());
    assert!(rex.live_blocks(&t(SESSION)).expect("gone").is_empty());
}

/// An executable shell script in `dir`.
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("write the script");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn alive(pid: &str) -> bool {
    let _fork = fake_rex::spawning();
    std::process::Command::new("/bin/kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn a_process_call_returns_stdout_and_its_exit_code_and_never_reads_stderr() {
    let scratch = Scratch::new("proc-call");
    let rex = script(&scratch.0, "rex", "echo out; echo secret-token >&2; exit 3");
    let done = ProcessTransport::default()
        .run(&[rex.into_os_string(), OsString::from("ls")])
        .expect("ran");
    assert_eq!((done.code, done.stdout), (3, b"out\n".to_vec()));
    let missing = ProcessTransport::default().run(&[OsString::from("/nonexistent/rex")]);
    assert!(matches!(missing, Err(CallError::NotFound)));
}

/// The call budget under test, and the upper bound on the call's duration: 4x the budget plus fixed slack.
const CALL_BUDGET: Duration = Duration::from_millis(300);
const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 300 + 8_000);

#[test]
fn a_process_call_past_its_budget_is_killed_and_reaped_and_reads_as_timed_out() {
    let scratch = Scratch::new("proc-timeout");
    let pid_file = scratch.0.join("pid");
    let rex = script(
        &scratch.0,
        "rex",
        &format!("echo $$ > '{}'; exec sleep 30", pid_file.display()),
    );
    let transport = ProcessTransport {
        call_timeout: CALL_BUDGET,
    };
    let started = Instant::now();
    let outcome = transport.run(&[rex.into_os_string(), OsString::from("ls")]);
    assert!(
        matches!(outcome, Err(CallError::TimedOut)),
        "{:?}",
        outcome.err()
    );
    // An upper bound only: the call stops waiting near its budget, never at the script's 30 s sleep.
    assert!(started.elapsed() < ELAPSED_BOUND);
    let pid = std::fs::read_to_string(&pid_file)
        .expect("pid")
        .trim()
        .to_string();
    assert!(!alive(&pid), "the timed-out call {pid} is still running");
}

#[test]
fn a_process_call_whose_descendant_holds_stdout_reads_as_timed_out_at_its_budget() {
    let scratch = Scratch::new("proc-descendant");
    let pid_file = scratch.0.join("pid");
    // `rex` answers and exits; a background child it started keeps its stdout open.
    let rex = script(
        &scratch.0,
        "rex",
        &format!(
            "sleep 30 & echo $! > '{}'; echo '{{}}'; exit 0",
            pid_file.display()
        ),
    );
    let transport = ProcessTransport {
        call_timeout: CALL_BUDGET,
    };
    let started = Instant::now();
    let outcome = transport.run(&[rex.into_os_string(), OsString::from("ls")]);
    let elapsed = started.elapsed();
    let pid = std::fs::read_to_string(&pid_file)
        .expect("pid")
        .trim()
        .to_string();
    let pid: i32 = pid.parse().expect("a pid");
    // SAFETY: kill has no memory preconditions; the target is this test's own background sleep.
    // It fails only once the sleep has ended, which the elapsed bound below reports.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    assert!(
        matches!(outcome, Err(CallError::TimedOut)),
        "answered after {elapsed:?} with no timeout: {:?}",
        outcome.err()
    );
    assert!(elapsed < ELAPSED_BOUND, "{elapsed:?}");
}

#[test]
fn a_process_event_stream_is_read_and_its_process_terminated_and_reaped() {
    let scratch = Scratch::new("proc-events");
    let pid_file = scratch.0.join("pid");
    let line = event(LEAD, &status("done", fake_rex::AFTER));
    let lines = scratch.0.join("events.jsonl");
    std::fs::write(&lines, &line).expect("events");
    let records =
        json::dumps(&rexlead::object! { "records" => vec![status("working", fake_rex::AFTER)] });
    let rex = script(
        &scratch.0,
        "rex",
        &format!(
            "if [ \"$1\" = events ]; then echo $$ > '{}'; cat '{}'; exec sleep 30; fi\nprintf '%s' '{}'",
            pid_file.display(),
            lines.display(),
            records
        ),
    );
    let client = Rex::new(rex.into_os_string(), Rc::new(ProcessTransport::default()));
    let record = client
        .wait_status(&t(SESSION), &t(LEAD), &mut state_is("done"), 10.0)
        .expect("accepted")
        .unwrap_or_default();
    assert_eq!(record.get("state").and_then(Value::as_str), Some("done"));
    let pid = std::fs::read_to_string(&pid_file)
        .expect("pid")
        .trim()
        .to_string();
    assert!(!alive(&pid), "the event stream {pid} was left running");
}

/// The wait budget under test; a silent status read is still cut to at least a second.
const WAIT_BUDGET_SEC: f64 = 0.5;
/// The upper bound on the wait: 4x the budget and the one-second read floor, plus fixed slack, well under the 30 s call budget.
const WAIT_ELAPSED_BOUND: Duration = Duration::from_millis(4 * (500 + 1_000) + 8_000);

#[test]
fn a_wait_whose_status_reads_go_unanswered_fails_within_its_own_budget_naming_the_bound() {
    let scratch = Scratch::new("proc-silent");
    // Rex accepts the stream and every status read, and answers none of them.
    let rex = script(&scratch.0, "rex", "exec sleep 30");
    let client = Rex::new(rex.into_os_string(), Rc::new(ProcessTransport::default()));
    let started = Instant::now();
    let outcome = client.wait_status(&t(SESSION), &t(LEAD), &mut |_| false, WAIT_BUDGET_SEC);
    let elapsed = started.elapsed();
    // A silent Rex is a Rex failure, never a worker that did not reach the state in time.
    let Err(
        err @ RexError::Failed {
            timed_out: true, ..
        },
    ) = outcome
    else {
        panic!("after {elapsed:?}: {:?}", outcome.err());
    };
    assert!(
        message(err).contains("`rex do` did not answer within 1.0s"),
        "after {elapsed:?}"
    );
    assert!(elapsed < WAIT_ELAPSED_BOUND, "{elapsed:?}");
}

/// A transport that answers every status read `done` and records the budget each read is handed.
struct Budgets(std::cell::RefCell<Vec<Duration>>);

impl Transport for Budgets {
    fn run(&self, argv: &[OsString]) -> Result<Done, CallError> {
        panic!("an unbounded call inside a wait: {argv:?}");
    }

    fn run_within(&self, _argv: &[OsString], budget: Duration) -> Result<Done, CallError> {
        self.0.borrow_mut().push(budget);
        done(
            0,
            &json::dumps(&rexlead::object! { "records" => vec![status("done", fake_rex::AFTER)] }),
        )
    }

    fn events(&self, _argv: &[OsString]) -> io::Result<Box<dyn EventStream>> {
        never()()
    }
}

#[test]
fn a_wait_with_no_budget_left_still_gives_its_status_read_the_floor() {
    let budgets = Rc::new(Budgets(std::cell::RefCell::new(Vec::new())));
    let client = Rex::new(OsString::from("rex"), budgets.clone());
    let record = client
        .wait_status(&t(SESSION), &t(LEAD), &mut state_is("done"), 0.0)
        .expect("the last look answers")
        .unwrap_or_default();
    assert_eq!(record.get("state").and_then(Value::as_str), Some("done"));
    // The one-second floor (`STATUS_READ_FLOOR`), never the zero the wait had left.
    assert_eq!(*budgets.0.borrow(), [Duration::from_secs(1)]);
}
