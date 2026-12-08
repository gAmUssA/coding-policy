//! The lead's own records: `resolve` closes an obligation, `stow` keeps a
//! handoff note, `retro` saves a retrospective after a digest of the record.
//! Each holds the task's lock from before its read to after its one save.

use super::paths::{arg_path, owned_dir, replace_file, shown};
use crate::cli::Invocation;
use crate::commands::records::{optional_text, task};
use crate::context::Ctx;
use crate::error::{Failure, os_error_class};
use crate::json::{Object, Text, Value};
use crate::object;
use crate::pytext;
use crate::records::{dispatches, list, open_attention, sha256_hex, workers};
use crate::schema::{RESOLUTION_MAX, RETRO_SCHEMA_VERSION, STOW_MAX_BYTES};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

fn field_text(entry: &Object, field: &str) -> Text {
    entry
        .get(field)
        .map(pytext::str_value)
        .unwrap_or_else(|| Text::from("None"))
}

/// `team resolve`: close one obligation with what settled it.
pub fn resolve(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let lock = ctx.store.lock(&task, true)?;
    let id = optional_text(invocation, "--id").unwrap_or_else(|| Text::from(""));
    let resolution = optional_text(invocation, "--resolution").unwrap_or_else(|| Text::from(""));
    if !pytext::has_non_space(&resolution) || resolution.len() > RESOLUTION_MAX {
        return Err(Failure::Usage(format!(
            "`--resolution` is one to {RESOLUTION_MAX} characters naming what settled the obligation"
        )));
    }
    let mut record = ctx.store.load(&task, true)?;
    let now = ctx.now().isoformat();
    let Some(Value::Array(attention)) = record.get_mut("attention") else {
        return Err(Failure::internal("KeyError"));
    };
    let Some(entry) = attention
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .find(|e| e.get("id").and_then(Value::as_text) == Some(&id))
    else {
        return Err(Failure::team(
            "no_attention",
            format!(
                "task {task} has no obligation {} — `team attention --task {task}` lists them",
                id.to_lossy()
            ),
        ));
    };
    if !entry.get("resolved_at").is_none_or(Value::is_null) {
        return Err(Failure::team(
            "already_resolved",
            format!(
                "{} was resolved at {}: {}",
                id.to_lossy(),
                field_text(entry, "resolved_at").to_lossy(),
                field_text(entry, "resolution").to_lossy()
            ),
        ));
    }
    entry.insert("resolved_at", Value::str(now.as_str()));
    entry.insert("resolution", Value::Str(resolution));
    ctx.store.save(&record, &lock)?;
    Ok(
        object! { "task" => task, "id" => id, "resolved_at" => now, "open" => open_attention(&record) },
    )
}

/// Python `bytes.strip()` is non-empty: an ASCII non-whitespace byte remains.
fn has_ascii_non_space(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .any(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
}

fn note_arg(invocation: &Invocation) -> &OsStr {
    invocation.text("--note").unwrap_or_default()
}

fn read_note(note: &OsStr) -> Result<Vec<u8>, std::io::Error> {
    std::fs::read(arg_path(note))
}

fn unreadable(note: &OsStr, class: &str, how: &str) -> Failure {
    Failure::team(
        "note_unreadable",
        format!(
            "the note {} could not be read{how} ({class}) — pass the path of a readable text file",
            Text::from_os_bytes(note.as_bytes()).to_lossy()
        ),
    )
}

fn note_size() -> Failure {
    Failure::Usage(format!("the note is 1 to {STOW_MAX_BYTES} bytes of text"))
}

fn append(record: &mut Object, field: &str, entry: Value) -> Result<usize, Failure> {
    let Some(Value::Array(items)) = record.get_mut(field) else {
        return Err(Failure::internal("KeyError"));
    };
    items.push(entry);
    Ok(items.len())
}

/// `team stow`: keep the lead's handoff note outside its conversation, as a hint for a later lead.
pub fn stow(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let lock = ctx.store.lock(&task, true)?;
    let mut record = ctx.store.load(&task, true)?;
    let note = note_arg(invocation);
    let text = read_note(note).map_err(|err| unreadable(note, os_error_class(&err), ""))?;
    if !has_ascii_non_space(&text) || text.len() > STOW_MAX_BYTES {
        return Err(note_size());
    }
    let id = format!("s{}", list(&record, "stows").len() + 1);
    let path = owned_dir(ctx.store.home(), &task, "memory")?.join(format!("{id}.md"));
    replace_file(&path, &text)?;
    let entry = object! {
        "id" => id.as_str(),
        "path" => shown(&path),
        "sha256" => sha256_hex(&text),
        "at" => ctx.now().isoformat(),
    };
    let stows = append(&mut record, "stows", entry)?;
    ctx.store.save(&record, &lock)?;
    Ok(object! { "task" => task, "id" => id, "path" => shown(&path), "stows" => stows })
}

fn count_fix(worker: &Object) -> usize {
    crate::records::fix_rounds(worker)
}

/// The digest `team.py` `retro` computes from the record, one line each.
fn digest(record: &Object) -> Vec<String> {
    let s = |v: Option<&Value>| {
        v.map_or_else(|| Text::from("None"), pytext::str_value)
            .to_lossy()
    };
    let mut lines = vec![format!("- base `{}`", s(record.get("base")))];
    for (role, worker) in workers(record).iter() {
        let Some(worker) = worker.as_object() else {
            continue;
        };
        lines.push(format!(
            "- worker `{}` ({}): {} assignment(s), {} fix round(s)",
            role.to_lossy(),
            s(worker.get("agent")),
            dispatches(worker).len(),
            count_fix(worker)
        ));
    }
    let mut events: Vec<(String, usize)> = Vec::new();
    for entry in list(record, "ledger").iter().filter_map(Value::as_object) {
        let event = s(entry.get("event"));
        match events.iter_mut().find(|(name, _)| *name == event) {
            Some((_, n)) => *n += 1,
            None => events.push((event, 1)),
        }
    }
    events.sort();
    let counted: Vec<String> = events
        .iter()
        .map(|(name, n)| format!("{n} {name}"))
        .collect();
    lines.push(format!(
        "- ledger: {}",
        if counted.is_empty() {
            "empty".to_string()
        } else {
            counted.join(", ")
        }
    ));
    for (i, diagnosis) in list(record, "diagnoses")
        .iter()
        .filter_map(Value::as_object)
        .enumerate()
    {
        let bound = diagnosis
            .get("bound")
            .map(|b| format!(" (bound {})", s(Some(b))))
            .unwrap_or_default();
        lines.push(format!(
            "- diagnosis {}: `{}`{bound}",
            i + 1,
            s(diagnosis.get("remedy"))
        ));
    }
    let attention = list(record, "attention");
    lines.push(format!(
        "- obligations: {} opened, {} resolved",
        attention.len(),
        attention.len() - open_attention(record)
    ));
    lines
}

/// `team retro`: save the lead's retrospective as an immutable note after a digest of the record.
pub fn retro(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let lock = ctx.store.lock(&task, true)?;
    let mut record = ctx.store.load(&task, true)?;
    let note = note_arg(invocation);
    let bytes =
        read_note(note).map_err(|err| unreadable(note, os_error_class(&err), " as text"))?;
    let conclusions =
        String::from_utf8(bytes).map_err(|_| unreadable(note, "UnicodeDecodeError", " as text"))?;
    if pytext::strip(&conclusions).is_empty() || conclusions.len() > STOW_MAX_BYTES {
        return Err(note_size());
    }
    let covers = object! {
        "ledger" => list(&record, "ledger").len(),
        "diagnoses" => list(&record, "diagnoses").len(),
        "attention" => list(&record, "attention").len(),
        "stows" => list(&record, "stows").len(),
        "workers" => workers(&record).len(),
    };
    let id = format!("r{}", list(&record, "retros").len() + 1);
    let text = format!(
        "schema_version: {RETRO_SCHEMA_VERSION}\n\n# Retrospective {id} — task {task}\n\n## Digest (computed from the task record)\n\n{}\n\n## Lead's conclusions\n\n{}\n",
        digest(&record).join("\n"),
        pytext::strip(&conclusions)
    );
    let path = owned_dir(ctx.store.home(), &task, "retros")?.join(format!("{id}.md"));
    create_exclusive(&path, text.as_bytes())?;
    let entry = object! {
        "id" => id.as_str(),
        "path" => shown(&path),
        "sha256" => sha256_hex(text.as_bytes()),
        "at" => ctx.now().isoformat(),
        "covers" => covers.clone(),
    };
    let retros = append(&mut record, "retros", entry)?;
    ctx.store.save(&record, &lock)?;
    Ok(
        object! { "task" => task, "id" => id, "path" => shown(&path), "covers" => covers, "retros" => retros },
    )
}

/// Exclusive create: a retrospective is never overwritten, even by a concurrent `retro`, and never written through a symlink.
fn create_exclusive(path: &Path, data: &[u8]) -> Result<(), Failure> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .custom_flags(libc::O_NOFOLLOW)
        .mode(0o644)
        .open(path);
    let mut file = match opened {
        Ok(file) => file,
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Failure::team(
                "retro_exists",
                format!(
                    "{} already exists and a retrospective is never overwritten — move it away, then run `team retro` again",
                    path.display()
                ),
            ));
        }
        Err(err) => return Err(err.into()),
    };
    file.write_all(data)?;
    Ok(())
}
