//! The lead's Stop gate: `rexlead/supervision_hook.py`, the reader
//! `hooks/rex-team-stop.sh` runs. No handoff while a bound task has a worker
//! whose latest assignment has no delivered report, or an open obligation.
//!
//! Contract (as the Python gate's):
//!   stdin : the agent's Stop JSON; only `stop_hook_active` is read.
//!   env   : `REX_SESSION`, `REX_TEAM_ROLE`, `REX_TEAM_HOME`, `HOME`.
//!   stdout: on a block, one `{"decision": "block", "reason": …}` line; otherwise nothing.
//!   exit  : 0 with a verdict; [`NO_VERDICT_EXIT`] from `rexlead-stop` when its
//!           stdin could not be read, the evaluation could not run, or its
//!           verdict could not be written, which hooks/rex-team-stop.sh
//!           answers with its hold-once fallback.
//!   reads : task records (versions 7 to 12) and `leads/` markers only;
//!           nothing is written, migrated or created.
//!
//! A record, or a task-record directory, it cannot read holds a marked lead
//! once; only a missing directory means no records. The shapes it reads
//! and the ones it calls unreadable follow Python's dynamic typing case by
//! case (the `Unreadable` cases below are Python's caught exceptions).

use crate::context::Env;
use crate::isotime::{self, Stamp};
use crate::json::{self, Text, Value};
use crate::markers::{bare, marked_lead};
use crate::pytext;
use crate::records::{ReadError, delivery_of, read_bytes, sha256_hex};
use crate::schema::SCHEMA_VERSION;
use crate::store::{python_path, stem};
use std::cmp::Ordering;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// The oldest record version the gate reads: an older record has no `lead_session`.
pub const FIRST_VERSION: i64 = 7;

/// The exit status of a `rexlead-stop` that reached no verdict.
pub const NO_VERDICT_EXIT: u8 = 70;

/// Runs `evaluate` on a thread with room for the deepest record: `None` when
/// the thread could not start or panicked, which is no verdict.
pub fn guarded(evaluate: impl FnOnce() -> Verdict + Send + 'static) -> Option<Verdict> {
    std::thread::Builder::new()
        .stack_size(json::STACK_BYTES)
        .spawn(evaluate)
        .ok()?
        // outer-boundary-process-contract: the Stop hook reads empty stdout as "allowed", so a panic is caught here
        // and answered as no verdict (`rexlead-stop` exits NO_VERDICT_EXIT), never as an empty allow or a raw panic text.
        .join()
        .ok()
}

/// What one gate run writes.
#[derive(Debug, Default, PartialEq)]
pub struct Verdict {
    pub stdout: String,
    pub stderr: String,
}

/// A failure the gate cannot read past, by Python exception class.
#[derive(Debug, PartialEq)]
pub enum Fault {
    /// One of `UNREADABLE` (OSError, ValueError, KeyError, TypeError,
    /// AttributeError): the record is unreadable.
    Unreadable,
    /// Anything else: the whole gate could not evaluate.
    Other(&'static str),
}

fn unreadable<T>() -> Result<T, Fault> {
    Err(Fault::Unreadable)
}

/// `max(filter(None, [a, b]))`: ordering a naive stamp against an aware one is a TypeError.
fn later(a: Option<Stamp>, b: Option<Stamp>) -> Result<Option<Stamp>, Fault> {
    isotime::latest(a.iter().chain(b.iter())).map_err(|_| Fault::Unreadable)
}

fn parse_time(value: Option<&Value>) -> Option<Stamp> {
    value.and_then(Value::as_str).and_then(Stamp::parse)
}

/// Python `x or []` iterated: its items, or the error iterating raises.
fn items(value: Option<&Value>) -> Result<Vec<Value>, Fault> {
    match value {
        None => Ok(Vec::new()),
        Some(v) if !v.truthy() => Ok(Vec::new()),
        Some(Value::Array(list)) => Ok(list.clone()),
        // A string iterates its characters and a dict its keys: never dicts, so every one is skipped.
        Some(Value::Str(_) | Value::Object(_)) => Ok(Vec::new()),
        Some(_) => unreadable(),
    }
}

/// `supervision_hook._verified`: the stowed note is still the bytes that were stowed.
fn verified(stow: &json::Object) -> Result<bool, Fault> {
    let Some(path) = stow.get("path") else {
        return Ok(false);
    };
    let Some(path) = path.as_text() else {
        return Ok(false);
    };
    let data = match read_bytes(path) {
        Ok(data) => data,
        Err(ReadError::Os(_)) => return Ok(false),
        Err(ReadError::Value(_)) => return unreadable(),
    };
    match stow.get("sha256") {
        None => Ok(false),
        Some(sha) => Ok(sha.as_str() == Some(sha256_hex(&data).as_str())),
    }
}

/// `supervision_hook._task_reason`: why one bound task holds the lead, or None.
fn task_reason(record: &json::Object, path: &Path) -> Result<Option<String>, Fault> {
    let path_stem = path
        .file_name()
        .map(|n| String::from_utf8_lossy(n.as_bytes()).into_owned())
        .unwrap_or_default();
    let task = record
        .get("task")
        .map_or_else(|| Text::from(stem(&path_stem)), pytext::str_value)
        .to_lossy();
    let mut pending: Vec<String> = Vec::new();
    let mut newest: Option<Stamp> = None;
    let workers = match record.get("workers") {
        None => None,
        Some(v) if !v.truthy() => None,
        Some(Value::Object(workers)) => Some(workers),
        Some(_) => return unreadable(),
    };
    for (role, worker) in workers.into_iter().flat_map(|w| w.iter()) {
        // A worker that is not an object can hide undelivered work: unreadable, never skipped.
        let Some(worker) = worker.as_object() else {
            return unreadable();
        };
        let dispatches = worker.get("dispatches");
        let Some(dispatches) = dispatches.filter(|d| d.truthy()) else {
            continue;
        };
        let last = match dispatches {
            Value::Array(list) => list.last().cloned().unwrap_or(Value::Null),
            // A dict has no key -1; any other truthy value is not subscriptable or is a string's last character.
            _ => return unreadable(),
        };
        let Some(last) = last.as_object() else {
            return unreadable();
        };
        newest = later(newest, parse_time(last.get("sent_at")))?;
        match delivery_of(last.get("report"), last.get("nonce")) {
            Ok((false, _)) => pending.push(role.to_lossy()),
            Ok((true, _)) => {}
            Err(_) => return unreadable(),
        }
    }
    let attention = items(record.get("attention"))?;
    let open: Vec<&json::Object> = attention
        .iter()
        .filter_map(Value::as_object)
        .filter(|e| e.get("resolved_at").is_none_or(Value::is_null))
        .collect();
    for entry in &open {
        newest = later(newest, parse_time(entry.get("opened_at")))?;
    }
    if pending.is_empty() && open.is_empty() {
        return Ok(None);
    }
    let mut stowed = Vec::new();
    for stow in items(record.get("stows"))?
        .iter()
        .filter_map(Value::as_object)
    {
        if verified(stow)?
            && let Some(at) = parse_time(stow.get("at"))
        {
            stowed.push(at);
        }
    }
    let stowed = isotime::latest(stowed.iter()).map_err(|_| Fault::Unreadable)?;
    if let (Some(stowed), Some(newest)) = (stowed, newest)
        && stowed.compare(&newest).map_err(|_| Fault::Unreadable)? == Ordering::Greater
    {
        return Ok(None);
    }
    pending.sort();
    let mut parts = Vec::new();
    if !pending.is_empty() {
        parts.push(format!("no delivered report from {}", pending.join(", ")));
    }
    if !open.is_empty() {
        parts.push(format!(
            "{} open obligation(s) in `team attention --task {task}`",
            open.len()
        ));
    }
    Ok(Some(format!("task {task}: {}", parts.join("; "))))
}

fn home(env: &Env) -> PathBuf {
    match env.non_empty("REX_TEAM_HOME") {
        Some(home) => python_path(home),
        None => env.home_dir().join(".rex-team"),
    }
}

/// The sorted `*.json` paths in `home`. A missing home has none; any other
/// listing error is no verdict, never an empty list.
fn records(home: &Path) -> Result<Vec<PathBuf>, Fault> {
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(Fault::Other("OSError")),
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| Fault::Other("OSError"))?;
        if entry.file_name().as_bytes().ends_with(b".json") {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// One record's reason, or why it cannot be read.
fn record_reason(path: &Path, lead: &str, stderr: &mut String) -> Result<Option<String>, Fault> {
    let Ok(bytes) = fs::read(path) else {
        return unreadable();
    };
    let Ok(text) = String::from_utf8(bytes) else {
        return unreadable();
    };
    // Strict: a repeated key would let its last value decide, so the record reads as unreadable.
    let strict = json::Options { strict: true };
    let record = match json::loads(&pytext::universal_newlines(&text), strict) {
        Ok(record) => record,
        Err(err) if err.is_value_error() => return unreadable(),
        Err(err) => return Err(Fault::Other(err.class())),
    };
    let Some(record) = record.as_object() else {
        return Ok(None);
    };
    let version = record.get("schema_version").and_then(Value::as_int);
    let readable = version
        .and_then(json::Int::as_i64)
        .is_some_and(|v| (FIRST_VERSION..=SCHEMA_VERSION).contains(&v));
    if !readable {
        if version.is_some_and(|v| v.gt(SCHEMA_VERSION)) {
            let name = path
                .file_name()
                .map(|n| String::from_utf8_lossy(n.as_bytes()).into_owned())
                .unwrap_or_default();
            stderr.push_str(&format!(
                "rex-team-stop: {name} was written by a newer plugin — update coding-policy to gate it\n"
            ));
        }
        return Ok(None);
    }
    let bound = match record.get("lead_session") {
        Some(Value::Str(session)) => session.as_str().map(bare) == Some(lead),
        _ => false,
    };
    if !bound {
        return Ok(None);
    }
    task_reason(record, path)
}

/// `supervision_hook.evaluate`: the reason a lead in a Rex terminal may not stop yet, or None.
pub fn evaluate(env: &Env, stderr: &mut String) -> Result<Option<String>, Fault> {
    let Some(session) = env.non_empty("REX_SESSION") else {
        return Ok(None);
    };
    let session = Text::from_os_bytes(session.as_bytes());
    let session = session.to_lossy();
    let lead = bare(&session);
    if lead.is_empty() || env.non_empty("REX_TEAM_ROLE").is_some() {
        // No Rex terminal, or a worker spawned by `team spawn`: never a lead.
        return Ok(None);
    }
    let mut reasons = Vec::new();
    let mut unknown = Vec::new();
    for path in records(&home(env))? {
        match record_reason(&path, lead, stderr) {
            Ok(Some(reason)) => reasons.push(reason),
            Ok(None) => {}
            Err(Fault::Unreadable) => {
                let name = path
                    .file_name()
                    .map(|n| String::from_utf8_lossy(n.as_bytes()).into_owned())
                    .unwrap_or_default();
                unknown.push(stem(&name).to_string());
            }
            Err(other) => return Err(other),
        }
    }
    if !unknown.is_empty() && marked_lead(env) {
        reasons.push(format!(
            "could not read {} — run `team status --task <task>` on each",
            unknown.join(", ")
        ));
    }
    if reasons.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "Rex team round still open — {}. Run `team wait` for each worker and `team attention`, or `team stow --task <task> --note <file>` a handoff note that covers them, then stop.",
        reasons.join(" | ")
    )))
}

fn block(reason: &str) -> String {
    json::dumps(&crate::object! { "decision" => "block", "reason" => reason }) + "\n"
}

/// `supervision_hook.main`: the gate on the Stop payload `stdin`.
pub fn run(stdin: &[u8], env: &Env) -> Verdict {
    let mut verdict = Verdict::default();
    let outcome = (|| -> Result<Option<String>, &'static str> {
        let text = std::str::from_utf8(stdin).map_err(|_| "UnicodeDecodeError")?;
        let text = pytext::universal_newlines(text);
        let payload = match json::loads(
            if text.is_empty() { "{}" } else { &text },
            json::Options::default(),
        ) {
            Ok(payload) => payload,
            Err(json::ParseError::Decode { .. }) => Value::Object(json::Object::new()),
            Err(err) => return Err(err.class()),
        };
        if payload
            .as_object()
            .and_then(|p| p.get("stop_hook_active"))
            .is_some_and(Value::truthy)
        {
            return Ok(None);
        }
        evaluate(env, &mut verdict.stderr).map_err(|fault| match fault {
            Fault::Unreadable => "OSError",
            Fault::Other(class) => class,
        })
    })();
    match outcome {
        Ok(Some(reason)) => verdict.stdout = block(&reason),
        Ok(None) => {}
        Err(class) => {
            verdict
                .stderr
                .push_str(&format!("rex-team-stop: could not evaluate ({class})\n"));
            if marked_lead(env) {
                verdict.stdout = block(&format!(
                    "The Rex team Stop gate could not evaluate ({class}) — run `team status --task <task>` for each task of this round, then stop; the next stop is allowed."
                ));
            }
        }
    }
    verdict
}

#[cfg(test)]
mod guarded_tests {
    use super::*;

    #[test]
    fn a_panicking_evaluation_is_no_verdict_and_a_finished_one_is_kept() {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let panicked = guarded(|| panic!("the evaluator failed"));
        std::panic::set_hook(previous);
        assert_eq!(panicked, None);
        let block = Verdict {
            stdout: "{}\n".into(),
            stderr: String::new(),
        };
        assert_eq!(
            guarded(|| Verdict {
                stdout: "{}\n".into(),
                stderr: String::new()
            }),
            Some(block)
        );
    }
}
