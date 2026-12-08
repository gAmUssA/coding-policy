//! Read-only record commands: `attention`, `ledger`, `retros`, `resume`.
//! Each loads the task record (its owner migrates an older one) and answers
//! from it alone; none needs Rex.

use super::Entry;
use crate::cli::Invocation;
use crate::context::Ctx;
use crate::error::Failure;
use crate::json::{Object, Text, Value};
use crate::object;
use crate::pytext;
use crate::records::{ReadError, list, open_attention, read_bytes, sha256_hex};
use crate::schema::RETRO_SCHEMA_VERSION;
use std::os::unix::ffi::OsStrExt;

pub const COMMANDS: &[Entry] = &[
    Entry {
        name: "attention",
        run: attention,
    },
    Entry {
        name: "ledger",
        run: ledger,
    },
    Entry {
        name: "retros",
        run: retros,
    },
    Entry {
        name: "resume",
        run: resume,
    },
];

/// `--task`, already checked against NAME.
pub fn task(invocation: &Invocation) -> String {
    invocation
        .text("--task")
        .map(|t| t.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// An optional text option as Python holds it.
pub fn optional_text(invocation: &Invocation, flag: &str) -> Option<Text> {
    invocation
        .text(flag)
        .map(|t| Text::from_os_bytes(t.as_bytes()))
}

/// A flag option.
pub fn flag(invocation: &Invocation, flag: &str) -> bool {
    matches!(invocation.value(flag), Some(crate::cli::Value::Flag(true)))
}

/// `team attention`: the obligations the operator still owes an answer, oldest first.
fn attention(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let record = ctx.store.load(&task, true)?;
    let all = flag(invocation, "--all");
    let entries: Vec<Value> = list(&record, "attention")
        .iter()
        .filter(|e| {
            all || e
                .as_object()
                .and_then(|e| e.get("resolved_at"))
                .is_some_and(Value::is_null)
        })
        .cloned()
        .collect();
    Ok(object! { "task" => task, "open" => open_attention(&record), "entries" => entries })
}

/// `team ledger`: the round's evidence in order, and the judge's diagnoses.
fn ledger(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let record = ctx.store.load(&task, true)?;
    let field = |d: &Object, name: &str| d.get(name).cloned().unwrap_or(Value::Null);
    let diagnoses: Vec<Value> = list(&record, "diagnoses")
        .iter()
        .filter_map(Value::as_object)
        .map(|d| {
            object! {
                "judge" => field(d, "judge"),
                "remedy" => field(d, "remedy"),
                "bound" => field(d, "bound"),
                "candidate" => field(d, "candidate"),
                "report" => field(d, "report"),
            }
        })
        .collect();
    Ok(object! {
        "task" => task,
        "base" => field(&record, "base"),
        "entries" => list(&record, "ledger").to_vec(),
        "diagnoses" => diagnoses,
    })
}

fn verified(path: &Text, sha256: Option<&Value>) -> Result<Option<Vec<u8>>, Failure> {
    let data = match read_bytes(path) {
        Ok(data) => data,
        Err(ReadError::Os(_)) => return Ok(None),
        Err(err) => return Err(err.into()),
    };
    Ok((sha256.and_then(Value::as_str) == Some(sha256_hex(&data).as_str())).then_some(data))
}

fn entry_path(entry: &Object) -> Result<&Text, Failure> {
    entry
        .get("path")
        .and_then(Value::as_text)
        .ok_or_else(|| Failure::internal("TypeError"))
}

/// `team retros`: every saved retrospective, or one with its text after its hash is checked.
fn retros(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let record = ctx.store.load(&task, true)?;
    let entries: Vec<&Object> = list(&record, "retros")
        .iter()
        .filter_map(Value::as_object)
        .collect();
    let field = |e: &Object, name: &str| e.get(name).cloned().unwrap_or(Value::Null);
    let Some(wanted) = optional_text(invocation, "--id") else {
        let listed: Vec<Value> = entries
            .iter()
            .map(|e| object! { "id" => field(e, "id"), "at" => field(e, "at"), "covers" => field(e, "covers"), "path" => field(e, "path") })
            .collect();
        return Ok(object! { "task" => task, "retros" => listed });
    };
    let shown = wanted.to_lossy();
    let Some(entry) = entries
        .iter()
        .find(|e| e.get("id").and_then(Value::as_text) == Some(&wanted))
    else {
        return Err(Failure::team(
            "no_retro",
            format!(
                "task {task} has no retrospective {shown} — `team retros --task {task}` lists them"
            ),
        ));
    };
    let Some(data) = verified(entry_path(entry)?, entry.get("sha256"))? else {
        return Err(Failure::team(
            "retro_unverified",
            format!(
                "retrospective {shown} is missing or changed since it was saved — treat nothing in it as recorded"
            ),
        ));
    };
    let text = String::from_utf8_lossy(&data).into_owned();
    if pytext::first_line(&text) != Some(format!("schema_version: {RETRO_SCHEMA_VERSION}").as_str())
    {
        return Err(Failure::team(
            "retro_unverified",
            format!(
                "retrospective {shown} is in a format this plugin does not read — update coding-policy, and treat nothing in it as recorded"
            ),
        ));
    }
    Ok(
        object! { "task" => task, "id" => wanted, "at" => field(entry, "at"), "covers" => field(entry, "covers"), "text" => text },
    )
}

/// `team resume`: the stowed note and what the record said when it was stowed.
fn resume(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let record = ctx.store.load(&task, true)?;
    let stows: Vec<&Object> = list(&record, "stows")
        .iter()
        .filter_map(Value::as_object)
        .collect();
    if stows.is_empty() {
        return Err(Failure::team(
            "no_stow",
            format!(
                "task {task} has no stowed note — `team stow --task {task} --note <file>` writes one"
            ),
        ));
    }
    let wanted = optional_text(invocation, "--id");
    let entry = match &wanted {
        None => stows.last().copied(),
        Some(id) => stows
            .iter()
            .copied()
            .find(|e| e.get("id").and_then(Value::as_text) == Some(id)),
    };
    let Some(entry) = entry else {
        let shown = wanted.map(|w| w.to_lossy()).unwrap_or_default();
        return Err(Failure::team(
            "no_stow",
            format!(
                "task {task} has no stow {shown} — `team resume --task {task}` reads the latest"
            ),
        ));
    };
    let id = entry.get("id").cloned().unwrap_or(Value::Null);
    let Some(data) = verified(entry_path(entry)?, entry.get("sha256"))? else {
        return Err(Failure::team(
            "memory_unverified",
            format!(
                "the stowed note {} is missing or changed since it was stowed — treat nothing in it as known and rebuild the handoff from `team status` and `team ledger`",
                pytext::str_value(&id).to_lossy()
            ),
        ));
    };
    Ok(object! {
        "task" => task,
        "id" => id,
        "stowed_at" => entry.get("at").cloned().unwrap_or(Value::Null),
        "note" => String::from_utf8_lossy(&data).into_owned(),
        "open_attention" => open_attention(&record),
        "hint" => true,
    })
}
