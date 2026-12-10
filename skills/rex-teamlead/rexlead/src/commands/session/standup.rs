//! `team standup`: where every worker stands, and with `--ask`, a four-line
//! answer from each ready worker (`team.py` `Team.standup`).

use super::dispatch::{at_or_after, press_until_reacted, read_text, stamp, tail8};
use super::rex::{FINISHED, READY, RexError};
use super::round::path_text;
use super::spawn::SUBMIT_VERIFIED_AGENTS;
use super::{Team, delivered, float_option, live_state, text_field};
use crate::cli::Invocation;
use crate::commands::records::{flag, task};
use crate::context::Ctx;
use crate::error::Failure;
use crate::isotime::Stamp;
use crate::json::{Object, Text, Value};
use crate::object;
use crate::pytext;
use crate::records;

/// The most seconds `--ask` may wait for the answers.
pub const ASK_TIMEOUT_MAX_SEC: f64 = 3600.0;
pub const STANDUP_LABELS: [&str; 4] = ["DONE", "PLAN", "BLOCKED", "REPORT"];
/// The most characters an answer line keeps.
const ANSWER_MAX: usize = 300;

/// The question pasted to each ready worker.
pub fn question(report: &str, nonce: &str) -> String {
    format!(
        "# Standup\n\nAnswer this question in a file. Its first line is the task nonce below, and exactly four\nlines follow, each starting with its label:\n\nDONE: what you finished since your last report\nPLAN: what you will do next\nBLOCKED: what stops you, or `none`\nREPORT: the path of your latest report, or `none`\n\nWrite nothing else and run no other tool than the one that writes the answer file.\n\nAnswer file:\n\n    {report}\n\nFirst line of the file, exactly:\n\n    task-nonce: {nonce}\n\nFinish your turn once the file is written.\n"
    )
}

/// Microseconds since the epoch of a clock reading.
fn micros(now: Stamp) -> Result<i128, Failure> {
    now.unix_micros()
        .ok_or_else(|| Failure::internal("TypeError"))
}

/// `team.py` `budget_left`: seconds of a shared budget still unspent, never negative.
pub fn budget_left(deadline: i128, now: i128) -> f64 {
    ((deadline - now) as f64 / 1e6).max(0.0)
}

/// A question sent to one worker.
struct Asked {
    nonce: String,
    report: Text,
    sent: Stamp,
}

enum Ask {
    Sent(Asked),
    Refused(String),
    Unconfirmed(String),
}

fn set(row: &mut Value, key: &str, value: Value) {
    if let Value::Object(o) = row {
        o.insert(key, value);
    }
}

fn get<'v>(row: &'v Value, key: &str) -> Option<&'v Value> {
    row.as_object().and_then(|o| o.get(key))
}

/// `team.py` `Team._from_record`: what a worker that was not asked would answer.
fn from_record(record: &Object, role: &str, worker: &Object) -> Result<Value, Failure> {
    let last = super::last_dispatch(worker);
    let open = records::open_attention_for(record, role);
    let delivered = match last {
        None => "none sent",
        Some(last) if records::delivery(last)?.0 => "last report delivered",
        Some(_) => "last report not delivered",
    };
    Ok(object! {
        "done" => format!("{} assignment(s); {delivered}", records::dispatches(worker).len()),
        "plan" => Value::Null,
        "blocked" => if open > 0 { format!("{open} open obligation(s)") } else { "none".to_string() },
        "report" => last.and_then(|l| l.get("report").cloned()).unwrap_or(Value::str("none")),
    })
}

fn open_unconfirmed(ctx: &Ctx, task: &str, role: &str) -> Result<(), Failure> {
    records::attend_saved(
        &ctx.store,
        task,
        "delivery_unconfirmed",
        role,
        &format!("{role} may have an unsubmitted standup question in tab {task}-{role}"),
        ctx.now(),
    )
}

/// `team.py` `Team._ask`: paste the question to one ready worker.
fn ask(
    team: &Team<'_>,
    task: &str,
    session: &Text,
    role: &str,
    worker: &Object,
) -> Result<Ask, Failure> {
    let ctx = team.ctx;
    let nonce = ctx.nonce();
    let report = ctx
        .store
        .reports(task)?
        .join(format!("standup-{role}-{}.md", tail8(&nonce)));
    let report = path_text(&report);
    let text = Text::from(question(&report.to_lossy(), &nonce));
    let sent = ctx.now();
    let block = text_field(worker, "block")?;
    match team.rex.paste(session, &block, &text) {
        Ok(()) => {}
        Err(RexError::Other(failure)) => return Err(failure),
        Err(RexError::Failed {
            timed_out: true, ..
        }) => {
            return Ok(Ask::Unconfirmed(
                "`rex` did not answer the paste of the question".to_string(),
            ));
        }
        // Nothing reached the worker.
        Err(err) => return Ok(Ask::Refused(err.message())),
    }
    match team.rex.keys(session, &block, &["enter"]) {
        Ok(()) => {}
        Err(RexError::Other(failure)) => return Err(failure),
        Err(err) => {
            let how = if matches!(
                err,
                RexError::Failed {
                    timed_out: true,
                    ..
                }
            ) {
                "got no answer"
            } else {
                "was refused"
            };
            return Ok(Ask::Unconfirmed(format!(
                "the question is pasted but Enter {how}"
            )));
        }
    }
    Ok(Ask::Sent(Asked {
        nonce,
        report,
        sent,
    }))
}

/// What `_collect` found for one asked worker.
struct Collected {
    ask: String,
    answer: Option<Value>,
    observed: Option<Value>,
    error: Option<String>,
}

/// `team.py` `Team._collect`: wait up to `remaining` seconds for one asked
/// worker to end its turn, then read its answer from the nonce-bound file.
fn collect(
    team: &Team<'_>,
    session: &Text,
    worker: &Object,
    asked: &Asked,
    remaining: f64,
) -> Result<Collected, Failure> {
    let block = text_field(worker, "block")?;
    let sent = Some(asked.sent);
    let mut settled = |status: Option<&Object>| {
        at_or_after(stamp(status.and_then(|s| s.get("updated_at"))), sent)
            && status
                .and_then(|s| s.get("state"))
                .and_then(Value::as_str)
                .is_some_and(|s| FINISHED.contains(&s) || s == "blocked" || s == "error")
    };
    let finished = match team
        .rex
        .wait_status(session, &block, &mut settled, remaining.max(0.0))
    {
        Ok(status) => status,
        Err(RexError::Timeout(_)) => {
            let live = match team.rex.status(session, &block) {
                Ok(status) => status.and_then(|s| s.get("state").cloned()),
                Err(RexError::Other(failure)) => return Err(failure),
                // The state stays what it was when the question went out.
                Err(_) => None,
            };
            return Ok(Collected {
                ask: "no_answer".to_string(),
                answer: None,
                observed: live,
                error: None,
            });
        }
        Err(RexError::Other(failure)) => return Err(failure),
        Err(err) => {
            return Ok(Collected {
                ask: "rex_failed".to_string(),
                answer: None,
                observed: None,
                error: Some(err.message()),
            });
        }
    };
    let state = finished.and_then(|s| s.get("state").cloned());
    let ended = state
        .as_ref()
        .and_then(Value::as_str)
        .filter(|s| *s == "blocked" || *s == "error")
        .map(str::to_string);
    let (is_delivered, _) = records::delivery_of(
        Some(&Value::Str(asked.report.clone())),
        Some(&Value::str(asked.nonce.as_str())),
    )?;
    if !is_delivered {
        return Ok(Collected {
            ask: ended.unwrap_or_else(|| "no_answer".to_string()),
            answer: None,
            observed: state,
            error: None,
        });
    }
    let text = read_text(&super::path_of(&asked.report)?)?;
    let lines: Vec<&str> = pytext::splitlines(&text).into_iter().skip(1).collect();
    let mut answer = Object::new();
    let mut any = false;
    for label in STANDUP_LABELS {
        let prefix = format!("{label}:");
        let found = lines
            .iter()
            .find(|line| line.starts_with(&prefix))
            .map(|line| {
                let rest = pytext::strip(&line[prefix.len()..]);
                rest.chars().take(ANSWER_MAX).collect::<String>()
            });
        any |= found.is_some();
        answer.insert(label.to_lowercase(), Value::from(found));
    }
    Ok(if any {
        Collected {
            ask: "answered".to_string(),
            answer: Some(Value::Object(answer)),
            observed: state,
            error: None,
        }
    } else {
        Collected {
            ask: "unparseable".to_string(),
            answer: None,
            observed: state,
            error: None,
        }
    })
}

/// A markdown cell: worker text shown as the board shows it, every character that could steer a terminal escaped.
fn cell(value: Option<&Value>) -> Text {
    match value {
        None | Some(Value::Null) => Text::from("-"),
        Some(v) => Text::from(crate::board::visible(&pytext::str_value(v))),
    }
}

/// `str.ljust` by code points.
fn ljust(text: &Text, width: usize) -> String {
    let shown = text.to_lossy();
    let pad = width.saturating_sub(text.code_points().len());
    format!("{shown}{}", " ".repeat(pad))
}

/// `team standup`.
pub fn standup(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let asking = flag(invocation, "--ask");
    let timeout = float_option(invocation, "--timeout");
    let team = Team::new(ctx);
    let mut record = ctx.store.load(&task, true)?;
    let session = text_field(&record, "session")?;
    let mut rows: Vec<Value> = Vec::new();
    let mut roles: Vec<Text> = Vec::new();
    for (role, worker) in records::workers(&record).iter() {
        let Some(worker) = worker.as_object() else {
            continue;
        };
        let name = role.to_lossy();
        rows.push(object! {
            "role" => role.clone(),
            "agent" => worker.get("agent").cloned().unwrap_or(Value::Null),
            "state" => live_state(&team, &record, worker, Value::str("unknown"))?,
            "dispatches" => records::dispatches(worker).len(),
            "delivered" => delivered(worker)?,
            "fix_rounds" => if records::is_writer(worker) { Value::from(records::fix_rounds(worker)) } else { Value::Null },
            "check" => worker.get("check").and_then(Value::as_object).and_then(|c| c.get("verdict")).cloned().unwrap_or(Value::Null),
            "open_attention" => records::open_attention_for(&record, &name),
        });
        roles.push(role.clone());
    }
    if asking {
        if !timeout.is_finite() || !(1.0..=ASK_TIMEOUT_MAX_SEC).contains(&timeout) {
            return Err(Failure::Usage(
                "--timeout is a number of seconds from 1 to 3600".to_string(),
            ));
        }
        ask_round(&team, &task, &session, &record, &roles, &mut rows, timeout)?;
        // The obligations just opened were saved on a fresh read: count from the record as it is now.
        record = ctx.store.load(&task, true)?;
        for (row, role) in rows.iter_mut().zip(&roles) {
            let open = records::open_attention_for(&record, &role.to_lossy());
            set(row, "open_attention", Value::from(open));
        }
    }
    let header = [
        "role",
        "agent",
        "state",
        "sent",
        "delivered",
        "fix",
        "check",
        "open",
    ];
    let keys = [
        "role",
        "agent",
        "state",
        "dispatches",
        "delivered",
        "fix_rounds",
        "check",
        "open_attention",
    ];
    let cells: Vec<Vec<Text>> = rows
        .iter()
        .map(|row| keys.iter().map(|k| cell(get(row, k))).collect())
        .collect();
    let widths: Vec<usize> = header
        .iter()
        .enumerate()
        .map(|(i, h)| {
            cells
                .iter()
                .map(|c| c[i].code_points().len())
                .chain([h.len()])
                .max()
                .unwrap_or(h.len())
        })
        .collect();
    let line = |values: &[Text]| {
        let parts: Vec<String> = values
            .iter()
            .enumerate()
            .map(|(i, v)| ljust(v, widths[i]))
            .collect();
        format!("| {} |", parts.join(" | "))
    };
    let mut table = vec![
        line(&header.map(Text::from)),
        format!(
            "| {} |",
            widths
                .iter()
                .map(|w| "-".repeat(*w))
                .collect::<Vec<_>>()
                .join(" | ")
        ),
    ];
    table.extend(cells.iter().map(|c| line(c)));
    let retro = records::retro_due(&record, ctx.now())?;
    if asking {
        table.push(String::new());
        for row in &rows {
            let answer = get(row, "answer");
            let parts: Vec<String> = STANDUP_LABELS
                .iter()
                .map(|label| {
                    let value = answer.and_then(|a| get(a, &label.to_lowercase()));
                    format!("{label}: {}", cell(value).to_lossy())
                })
                .collect();
            table.push(format!(
                "{} ({}) [{}]: {}",
                cell(get(row, "role")).to_lossy(),
                cell(get(row, "agent")).to_lossy(),
                cell(get(row, "ask")).to_lossy(),
                parts.join(" | ")
            ));
        }
    }
    table.push(String::new());
    let due = get(&retro, "due").is_some_and(Value::truthy);
    table.push(format!(
        "retrospective: {} — {}",
        if due { "due" } else { "not due" },
        cell(get(&retro, "reason")).to_lossy()
    ));
    Ok(object! {
        "task" => task,
        "base" => record.get("base").cloned().unwrap_or(Value::Null),
        "workers" => rows,
        "retro" => retro,
        "open_attention" => records::open_attention(&record),
        "markdown" => table.join("\n"),
    })
}

/// The `--ask` round: one question per ready worker, then the answers, all
/// within one budget. No dispatch is recorded.
fn ask_round(
    team: &Team<'_>,
    task: &str,
    session: &Text,
    record: &Object,
    roles: &[Text],
    rows: &mut [Value],
    timeout: f64,
) -> Result<(), Failure> {
    let ctx = team.ctx;
    // One budget for the whole round: confirmations and waits share it rather than add up.
    let deadline = micros(ctx.now())? + (timeout * 1e6) as i128;
    let mut asked: Vec<Option<Asked>> = Vec::new();
    for (row, role) in rows.iter_mut().zip(roles) {
        let name = role.to_lossy();
        let worker = records::worker(record, &name)?;
        set(row, "answer", from_record(record, &name, worker)?);
        // The task lock covers the live check and the paste, so an `assign` cannot land between them.
        let held = {
            let _lock = ctx.store.lock(task, true)?;
            let live = live_state(team, record, worker, Value::str("unknown"))?;
            // An open unconfirmed delivery means a prompt may sit unsubmitted in the tab: never paste on top of it.
            let fresh = ctx.store.load(task, true)?;
            let unsubmitted = records::list(&fresh, "attention")
                .iter()
                .filter_map(Value::as_object)
                .any(|e| {
                    e.get("role").and_then(Value::as_str) == Some(name.as_str())
                        && e.get("kind").and_then(Value::as_str) == Some("delivery_unconfirmed")
                        && e.get("resolved_at").is_some_and(Value::is_null)
                });
            let ready = live.as_str().is_some_and(|s| READY.contains(&s));
            let held = if ready && !unsubmitted {
                Some(ask(team, task, session, &name, worker)?)
            } else {
                None
            };
            if unsubmitted {
                set(
                    row,
                    "error",
                    Value::str(
                        "an unconfirmed delivery is open for this worker: the tab may hold an unsubmitted prompt, so it was not asked",
                    ),
                );
            }
            if held.is_none() {
                set(row, "state", live);
            }
            if matches!(held, Some(Ask::Unconfirmed(_))) {
                open_unconfirmed(ctx, task, &name)?;
            }
            held
        };
        match held {
            None => {
                set(row, "ask", Value::str("not_asked"));
                asked.push(None);
            }
            Some(Ask::Refused(message)) => {
                set(row, "ask", Value::str("refused"));
                set(row, "error", Value::str(message));
                asked.push(None);
            }
            Some(Ask::Unconfirmed(message)) => {
                set(row, "ask", Value::str("unconfirmed"));
                set(row, "error", Value::str(message));
                asked.push(None);
            }
            Some(Ask::Sent(sent)) => {
                set(row, "ask", Value::str("pending"));
                asked.push(Some(sent));
            }
        }
    }
    let pending = |row: &Value| get(row, "ask").and_then(Value::as_str) == Some("pending");
    // Every question is sent before any confirmation waits: each confirmation gets an equal share of what is left.
    let confirming: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            pending(&rows[i])
                && get(&rows[i], "agent")
                    .and_then(Value::as_str)
                    .is_some_and(|a| SUBMIT_VERIFIED_AGENTS.contains(&a))
        })
        .collect();
    for (index, &i) in confirming.iter().enumerate() {
        let name = roles[i].to_lossy();
        let worker = records::worker(record, &name)?;
        let now = micros(ctx.now())?;
        let share =
            now + (budget_left(deadline, now) / (confirming.len() - index) as f64 * 1e6) as i128;
        let left = || micros(ctx.now()).map_or(0.0, |now| budget_left(share, now));
        let sent = asked[i].as_ref().map(|a| a.sent);
        let failure = {
            let _lock = ctx.store.lock(task, true)?;
            let failure =
                press_until_reacted(team, session, worker, sent, "the question", Some(&left))?;
            if failure.is_some() {
                open_unconfirmed(ctx, task, &name)?;
            }
            failure
        };
        if let Some(failure) = failure {
            set(&mut rows[i], "ask", Value::str("unconfirmed"));
            set(&mut rows[i], "error", Value::str(failure));
        }
    }
    for i in 0..rows.len() {
        if !pending(&rows[i]) {
            continue;
        }
        let name = roles[i].to_lossy();
        let worker = records::worker(record, &name)?;
        let Some(sent) = asked[i].as_ref() else {
            continue;
        };
        let remaining = budget_left(deadline, micros(ctx.now())?);
        let found = collect(team, session, worker, sent, remaining)?;
        set(&mut rows[i], "ask", Value::str(found.ask));
        if let Some(answer) = found.answer {
            set(&mut rows[i], "answer", answer);
        }
        if let Some(error) = found.error {
            set(&mut rows[i], "error", Value::str(error));
        }
        if let Some(observed) = found.observed.filter(Value::truthy) {
            set(&mut rows[i], "state", observed.clone());
            if let Some(kind) = observed
                .as_str()
                .filter(|s| *s == "blocked" || *s == "error")
            {
                records::attend_saved(
                    &ctx.store,
                    task,
                    kind,
                    &name,
                    &format!("{name} ended its standup turn {kind} in tab {task}-{name}"),
                    ctx.now(),
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_the_shared_budget_shrinks_as_time_passes_and_never_goes_negative() {
        let deadline = 5_000_000;
        assert_eq!(budget_left(deadline, 0), 5.0);
        assert_eq!(budget_left(deadline, 3_500_000), 1.5);
        assert_eq!(budget_left(deadline, deadline), 0.0);
        assert_eq!(budget_left(deadline, deadline + 9_000_000), 0.0);
    }
}
