//! `team assign` and `team wait`: send a worker its brief, and wait for the
//! turn it starts to end (`team.py` `Team.assign`, `Team.wait`).

use super::rex::{FINISHED, READY, RexError};
use super::round::{extend, path_text};
use super::spawn::{MODEL_REQUIRED_AGENTS, SUBMIT_VERIFIED_AGENTS, confirm_model};
use super::{Team, path_of, role, text_field};
use crate::cli::Invocation;
use crate::commands::records::{flag, task};
use crate::context::Ctx;
use crate::error::Failure;
use crate::git;
use crate::isotime::Stamp;
use crate::json::{Object, Text, Value};
use crate::object;
use crate::pytext;
use crate::records;
use std::ffi::OsString;

/// Extra Enter presses for an agent whose first Enter can be dropped.
pub const SUBMIT_RETRIES: usize = 3;
/// What a finished `wait` shows on the worker's tab, by outcome.
const DELIVERED: &str = "delivered";
const UNDELIVERED: &str = "no report";

/// The delivery section every brief ends with.
pub fn delivery_section(report: &str, nonce: &str) -> String {
    format!(
        "\n\n## Delivery\n\nWrite your complete report to this file:\n\n    {report}\n\nThe report's first line must be exactly:\n\n    task-nonce: {nonce}\n\nThe Rex session name is shared by the whole team. Leave it as it is: never\nrun `rex session rename`, even if startup guidance asks you to name the session.\n\nFinish your turn once the report is written. Do not ask the lead questions:\ndecide, record the decision in the report, and continue. A genuine block goes\nin a `## BLOCKED` section of the report, then stop.\n"
    )
}

/// `datetime.fromisoformat` of a status or dispatch stamp; anything else is None.
pub fn stamp(value: Option<&Value>) -> Option<Stamp> {
    value.and_then(Value::as_str).and_then(Stamp::parse)
}

/// `changed >= sent`, both known; stamps that cannot be compared never count.
pub fn at_or_after(changed: Option<Stamp>, sent: Option<Stamp>) -> bool {
    match (changed, sent) {
        (Some(changed), Some(sent)) => changed
            .compare(&sent)
            .is_ok_and(|o| o != std::cmp::Ordering::Less),
        _ => false,
    }
}

fn state_in(status: Option<&Object>, states: &[&str]) -> bool {
    status
        .and_then(|s| s.get("state"))
        .and_then(Value::as_str)
        .is_some_and(|s| states.contains(&s))
}

/// The last eight characters of a nonce.
pub fn tail8(nonce: &str) -> String {
    let chars: Vec<char> = nonce.chars().collect();
    chars[chars.len().saturating_sub(8)..].iter().collect()
}

/// `Path(text).read_text()`: UTF-8, newlines translated.
pub fn read_text(path: &std::path::Path) -> Result<String, Failure> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8(bytes).map_err(|_| Failure::internal("UnicodeDecodeError"))?;
    Ok(pytext::universal_newlines(&text))
}

fn verify_diagnoses(record: &Object) -> Result<(), Failure> {
    for entry in records::list(record, "diagnoses")
        .iter()
        .filter_map(Value::as_object)
    {
        let report = text_field(entry, "report")?;
        let digest = match records::read_bytes(&report) {
            Ok(bytes) => Some(records::sha256_hex(&bytes)),
            Err(records::ReadError::Os(_)) => None,
            Err(err) => return Err(err.into()),
        };
        if digest.as_deref() != entry.get("report_sha256").and_then(Value::as_str) {
            return Err(Failure::team(
                "diagnosis_unverified",
                format!(
                    "the judge report {} for the recorded {} ruling is missing or changed — no fix round is granted on it; bring the diagnosis to the operator",
                    report.to_lossy(),
                    pytext::str_value(entry.get("remedy").unwrap_or(&Value::Null)).to_lossy()
                ),
            ));
        }
    }
    Ok(())
}

/// `team.py` `Team._unconfirmed`: the dispatch stays recorded and counted, as
/// the brief may be in the worker's prompt; opens the obligation and fails.
fn unconfirmed(ctx: &Ctx, task: &str, role: &str, what: &str) -> Failure {
    if let Err(failure) = records::attend_saved(
        &ctx.store,
        task,
        "delivery_unconfirmed",
        role,
        &format!("{role} may have an unsubmitted brief in tab {task}-{role}"),
        ctx.now(),
    ) {
        return failure;
    }
    Failure::team(
        "delivery_unconfirmed",
        format!(
            "{what} for {role} — tell the operator to look at tab {task}-{role}; run `team wait` only if the worker is running, and never assign again unless they say the prompt is empty"
        ),
    )
}

pub fn enter_failed(what: &str, err: &RexError) -> String {
    match err {
        RexError::Failed {
            timed_out: true, ..
        } => format!("{what} is pasted but Enter got no answer"),
        RexError::Other(_) => format!("{what} is pasted but Enter failed ({})", err.cause()),
        _ => format!("{what} is pasted but Enter was refused"),
    }
}

/// Why a paste has no verdict: it got no answer, or failed in a way that leaves its effect unknown.
pub fn paste_unknown(what: &str, err: &RexError) -> Option<String> {
    match err {
        RexError::Failed {
            timed_out: true, ..
        } => Some(format!("`rex` did not answer the paste of {what}")),
        RexError::Other(_) => Some(format!(
            "the paste of {what} failed with its effect unknown ({})",
            err.cause()
        )),
        _ => None,
    }
}

/// `team.py` `Team._press_until_reacted`: None once the worker's status moved
/// at or after `sent`, pressing Enter again up to SUBMIT_RETRIES times; else why
/// it could not be confirmed. `left`, when given, returns the seconds a shared
/// budget still has: each attempt waits an equal part of it.
pub fn press_until_reacted(
    team: &Team<'_>,
    session: &Text,
    worker: &Object,
    sent: Option<Stamp>,
    what: &str,
    left: Option<&dyn Fn() -> f64>,
) -> Result<Option<String>, Failure> {
    let agent = pytext::str_value(worker.get("agent").unwrap_or(&Value::Null)).to_lossy();
    let block = text_field(worker, "block")?;
    let confirm = team.seams.timings.submit_confirm_sec;
    let mut reacted = |status: Option<&Object>| {
        at_or_after(stamp(status.and_then(|s| s.get("updated_at"))), sent)
    };
    for attempt in 0..=SUBMIT_RETRIES {
        let budget = match left {
            None => confirm,
            Some(left) => confirm.min(left() / (SUBMIT_RETRIES + 1 - attempt) as f64),
        };
        match team.rex.wait_status(session, &block, &mut reacted, budget) {
            Ok(_) => return Ok(None),
            Err(RexError::Timeout(_)) => {
                if attempt == SUBMIT_RETRIES {
                    break;
                }
                if let Some(left) = left
                    && left() <= 0.0
                {
                    return Ok(Some(format!(
                        "the --timeout budget ran out before {agent} reacted to {what}"
                    )));
                }
                if let Err(err) = team.rex.keys(session, &block, &["enter"]) {
                    return Ok(Some(enter_failed(what, &err)));
                }
            }
            Err(err) => {
                return Ok(Some(format!(
                    "`rex` could not confirm that {agent} reacted to {what} ({}); check that Rex is running and look at the worker's tab",
                    err.cause()
                )));
            }
        }
    }
    Ok(Some(format!(
        "{agent} did not react to {what} after {} Enter presses",
        SUBMIT_RETRIES + 1
    )))
}

/// `team assign`: paste a brief with its delivery section into a ready worker.
pub fn assign(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    let marked = flag(invocation, "--fix");
    let team = Team::new(ctx);
    let lock = ctx.store.lock(&task, true)?;
    let mut record = ctx.store.load(&task, true)?;
    let worker = records::worker(&record, &role)?.clone();
    let writer = records::is_writer(&worker);
    let spent = records::task_fixes(&record);
    let rounds = spent.unwrap_or(0);
    let fix = writer && (marked || spent.is_some());
    let progress = super::option_text(invocation, "--progress");
    if marked && !writer {
        return Err(Failure::Usage(format!(
            "{role} is a read-only worker; only a writer has fix rounds"
        )));
    }
    if writer {
        verify_diagnoses(&record)?;
        let stopped = records::list(&record, "diagnoses")
            .last()
            .and_then(Value::as_object)
            .and_then(|d| d.get("remedy"))
            .and_then(Value::as_str)
            == Some("stop");
        if stopped {
            return Err(Failure::team(
                "fix_stopped",
                "the judge's remedy is `stop`: implementation on this task has ended — bring the remaining findings to the operator",
            ));
        }
    }
    let allowance = records::allowance(&record);
    if fix && rounds >= allowance {
        records::attend_saved(
            &ctx.store,
            &task,
            "fix_exhausted",
            &role,
            &format!("{role} spent its {allowance} fix rounds with blocking work open"),
            ctx.now(),
        )?;
        return Err(Failure::team(
            "fix_exhausted",
            format!(
                "{role} has had {rounds} fix rounds of {allowance} allowed — stop and bring the remaining findings to the operator"
            ),
        ));
    }
    if fix && rounds == 1 {
        if !progress
            .as_ref()
            .and_then(Text::as_str)
            .is_some_and(|s| !s.trim().is_empty())
        {
            return Err(Failure::team(
                "progress_missing",
                "the last automatic repair needs --progress naming what passed and the remaining reproducible failure",
            ));
        }
    } else if progress.is_some() {
        return Err(Failure::Usage(
            "--progress applies only to the second repair".to_string(),
        ));
    }
    let nonce = ctx.nonce();
    let sent_before = records::dispatches(&worker).len();
    // The nonce keeps a respawned role from overwriting an earlier report.
    let report =
        ctx.store
            .reports(&task)?
            .join(format!("{role}-{}-{}.md", sent_before + 1, tail8(&nonce)));
    let report_text = path_text(&report);
    let brief = invocation.text("--brief").unwrap_or_default();
    let brief = read_text(&crate::store::python_path(brief))?;
    let text = Text::from(brief + &delivery_section(&report_text.to_lossy(), &nonce));
    let session = text_field(&record, "session")?;
    let block = text_field(&worker, "block")?;
    let mut state = team
        .rex
        .status(&session, &block)?
        .and_then(|s| s.get("state").cloned())
        .unwrap_or(Value::Null);
    let ready = |state: &Value| state.as_str().is_some_and(|s| READY.contains(&s));
    if !ready(&state) && sent_before == 0 {
        // Nothing was ever sent, so the work is startup noise: give it a bounded moment to settle.
        let mut settled =
            |r: Option<&Object>| r.is_some_and(|r| !r.is_empty()) && state_in(r, &READY);
        match team.rex.wait_status(
            &session,
            &block,
            &mut settled,
            team.seams.timings.assign_settle_sec,
        ) {
            Ok(status) => {
                state = status
                    .and_then(|s| s.get("state").cloned())
                    .unwrap_or(Value::Null);
            }
            Err(RexError::Timeout(_)) => {}
            Err(err) => return Err(err.into()),
        }
    }
    if !ready(&state) {
        return Err(Failure::team(
            "worker_busy",
            format!(
                "{role} reports {}, not a ready prompt — `team wait` for it, or answer its dialog in tab {task}-{role}",
                pytext::repr_value(&state)
            ),
        ));
    }
    let agent = worker
        .get("agent")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if MODEL_REQUIRED_AGENTS.contains(&agent.as_str()) && sent_before == 0 {
        // The first brief confirms the model, whatever path seated the worker.
        let model = worker
            .get("model")
            .and_then(Value::as_text)
            .cloned()
            .unwrap_or_else(|| Text::from(""));
        confirm_model(
            &team,
            &session,
            &block,
            &agent,
            &model,
            &format!("{task}-{role}"),
            &format!(
                "`team down --task {task} --role {role}`, then spawn again (nothing was removed)"
            ),
        )?;
    }
    let worktree = path_of(&text_field(&worker, "worktree")?)?;
    let head = git::git(&worktree, &["rev-parse", "HEAD"])?;
    let sent_at = ctx.now().isoformat();
    let mut dispatch = object! {
        "nonce" => nonce.as_str(),
        "report" => report_text.clone(),
        "sent_at" => sent_at.as_str(),
        "head" => head,
    };
    if fix {
        extend(&mut dispatch, [("fix", Value::from(true))]);
    }
    if let Some(evidence) = progress {
        extend(&mut dispatch, [("progress", Value::Str(evidence))]);
    }
    push_dispatch(&mut record, &role, dispatch)?;
    ctx.store.save(&record, &lock)?;
    if let Err(err) = team.rex.paste(&session, &block, &text) {
        if let Some(unknown) = paste_unknown("the brief", &err) {
            // The brief may sit in the worker's prompt: the dispatch stays counted and the obligation opens.
            return Err(unconfirmed(ctx, &task, &role, &unknown));
        }
        // Refused: nothing reached the worker, so the dispatch must not count as sent.
        pop_dispatch(&mut record, &role)?;
        ctx.store.save(&record, &lock)?;
        return Err(err.into());
    }
    if let Err(err) = team.rex.keys(&session, &block, &["enter"]) {
        return Err(unconfirmed(
            ctx,
            &task,
            &role,
            &enter_failed("the brief", &err),
        ));
    }
    if SUBMIT_VERIFIED_AGENTS.contains(&agent.as_str()) {
        let worker = records::worker(&record, &role)?.clone();
        if let Some(failure) = press_until_reacted(
            &team,
            &session,
            &worker,
            Stamp::parse(&sent_at),
            "the brief",
            None,
        )? {
            return Err(unconfirmed(ctx, &task, &role, &failure));
        }
    }
    let tab = team.label(&record, &role, Some(&format!("#{}", sent_before + 1)))?;
    let mut out = object! {
        "task" => task,
        "role" => role,
        "report" => report_text,
        "nonce" => nonce,
    };
    extend(&mut out, tab);
    Ok(out)
}

fn dispatches_mut<'r>(record: &'r mut Object, role: &str) -> Result<&'r mut Vec<Value>, Failure> {
    super::workers_mut(record)?
        .get_mut(role)
        .and_then(Value::as_object_mut)
        .and_then(|w| w.get_mut("dispatches"))
        .and_then(Value::as_array_mut)
        .ok_or_else(|| Failure::internal("KeyError"))
}

fn push_dispatch(record: &mut Object, role: &str, dispatch: Value) -> Result<(), Failure> {
    dispatches_mut(record, role)?.push(dispatch);
    Ok(())
}

fn pop_dispatch(record: &mut Object, role: &str) -> Result<(), Failure> {
    dispatches_mut(record, role)?.pop();
    Ok(())
}

/// `team wait`: wait for the worker's turn to end and read its report's delivery.
pub fn wait(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    let timeout = super::int_option(invocation, "--timeout");
    let team = Team::new(ctx);
    let record = ctx.store.load(&task, true)?;
    let worker = records::worker(&record, &role)?;
    let Some(dispatch) = super::last_dispatch(worker) else {
        return Err(Failure::team(
            "not_dispatched",
            format!("{role} has no assignment to wait for — `team assign` first"),
        ));
    };
    let sent = stamp(dispatch.get("sent_at"));
    let report = dispatch.get("report").cloned().unwrap_or(Value::Null);
    let session = text_field(&record, "session")?;
    let block = text_field(worker, "block")?;
    let mut settled = |status: Option<&Object>| {
        at_or_after(stamp(status.and_then(|s| s.get("updated_at"))), sent)
            && state_in(status, &["done", "error", "blocked"])
    };
    let status = match team
        .rex
        .wait_status(&session, &block, &mut settled, timeout as f64)
    {
        Ok(status) => status.unwrap_or_else(Object::new),
        Err(RexError::Timeout(_)) => {
            return Ok(object! {
                "task" => task,
                "role" => role,
                "state" => "timeout",
                "delivered" => false,
                "report" => report,
            });
        }
        Err(err) => return Err(err.into()),
    };
    let state = status.get("state").cloned().unwrap_or(Value::Null);
    let kind = status.get("kind").cloned().unwrap_or(Value::Null);
    let (delivered, reason) = if state.as_str() == Some("done") {
        let (delivered, reason) = records::delivery(dispatch)?;
        (delivered, reason.to_string())
    } else {
        (
            false,
            format!("worker reported {}, not done", pytext::repr_value(&state)),
        )
    };
    let outcome = match state.as_str() {
        Some("blocked") => match &kind {
            Value::Null => "blocked".to_string(),
            Value::Str(kind) if kind.is_empty() => "blocked".to_string(),
            Value::Str(kind) => format!("blocked: {}", kind.to_lossy()),
            v if !v.truthy() => "blocked".to_string(),
            _ => return Err(Failure::internal("TypeError")),
        },
        Some("error") => "error".to_string(),
        _ if delivered => DELIVERED.to_string(),
        _ => UNDELIVERED.to_string(),
    };
    let count = records::dispatches(worker).len();
    let tab = team.label(&record, &role, Some(&format!("#{count} {outcome}")))?;
    let mut result = object! {
        "task" => task.clone(),
        "role" => role.clone(),
        "state" => state.clone(),
        "kind" => kind.clone(),
        "delivered" => delivered,
        "reason" => reason,
        "report" => report,
    };
    extend(&mut result, tab);
    let finished = state.as_str().is_some_and(|s| FINISHED.contains(&s));
    let mut stall_kind = None;
    if !delivered && finished {
        // A stall: no report, a terminal status.
        let worktree = path_of(&text_field(worker, "worktree")?)?;
        let head = dispatch.get("head").and_then(Value::as_str);
        let stall = git::classify_stall(&worktree, head)?;
        stall_kind = stall
            .as_object()
            .and_then(|s| s.get("kind"))
            .and_then(Value::as_str)
            .map(str::to_string);
        extend(&mut result, [("stall", stall)]);
    }
    let attend = |kind: &str, detail: String| {
        records::attend_saved(&ctx.store, &task, kind, &role, &detail, ctx.now())
    };
    match state.as_str() {
        Some("blocked") => {
            // Only a kind this plugin knows is named; Rex's own text never reaches the record.
            let what = if kind.as_str() == Some("permission") {
                "permission"
            } else {
                "dialog"
            };
            attend(
                "blocked",
                format!("{role} is blocked on a {what} prompt in tab {task}-{role}"),
            )?;
        }
        Some("error") => attend(
            "error",
            format!("{role}'s agent reported an error in tab {task}-{role}"),
        )?,
        _ => {
            if let Some(kind) = stall_kind {
                attend(
                    "stall",
                    format!("{role} stopped without a report; its checkout is {kind}"),
                )?;
            }
        }
    }
    Ok(result)
}

/// An argument list of plain strings.
pub fn os_args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}
