//! Lead markers (`<home>/leads/<session id>`, one line `schema_version: 1`):
//! `team.py` `Team._mark_lead`, `_release_lead` and the Stop gate's
//! `marked_lead`. A marker tells the Stop gate's failure paths that this
//! terminal ran `up` as a lead.
//!
//! Lock order (docs/adr/0036): the task's own lock, then `lead-<marker>`,
//! then each other task's lock tried without waiting; a busy one is never
//! read and keeps the marker.

use crate::context::{Ctx, Env};
use crate::error::{Failure, os_error_class};
use crate::json::{self, Text, Value};
use crate::pytext;
use crate::schema::{self, LEAD_MARKER_VERSION, SCHEMA_VERSION};
use crate::store::{LoadError, LockError, stem};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// `session:<id>` less its prefix.
pub fn bare(session: &str) -> &str {
    session.strip_prefix("session:").unwrap_or(session)
}

/// Where the marker of `lead_session` lives, or None outside Rex or for a
/// session id that is not a safe file name.
pub fn marker_path(home: &Path, lead_session: Option<&Text>) -> Option<PathBuf> {
    let session = lead_session?.as_str()?;
    let name = bare(session);
    schema::valid_marker_name(name).then(|| home.join("leads").join(name))
}

/// `team.py` `Team._mark_lead`: write this terminal's marker, best effort:
/// a failure is a warning, never the command's failure.
pub fn mark_lead(ctx: &Ctx) {
    let Some(path) = marker_path(ctx.store.home(), ctx.lead_session.as_ref()) else {
        return;
    };
    let name = marker_name(&path);
    let written = (|| -> io::Result<()> {
        let _lock = ctx
            .store
            .lock(&format!("lead-{name}"), true)
            .map_err(lock_io)?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        crate::commands::gate::paths::replace_file(
            &path,
            format!("schema_version: {LEAD_MARKER_VERSION}\n").as_bytes(),
        )
        .map_err(|failure| io::Error::other(failure.message()))
    })();
    if let Err(err) = written {
        ctx.warn(format!(
            "team: could not write the lead marker {} ({err}) — check the permissions of its directory and run the command again; until then the Stop gate will not hold this terminal",
            path.display()
        ));
    }
}

fn marker_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn lock_io(err: LockError) -> io::Error {
    match err {
        LockError::Io(err) => err,
        LockError::Busy(_) => io::Error::from(io::ErrorKind::WouldBlock),
    }
}

/// Asks Rex which blocks of a session are live; Err carries Rex's message.
pub type LiveBlocks<'a> = dyn FnMut(&Text) -> Result<HashSet<String>, String> + 'a;

/// `team.py` `Team._release_lead`: remove this terminal's marker once no
/// other round it leads still has workers. Warnings explain a kept marker.
pub fn release_lead(
    ctx: &Ctx,
    task: &str,
    live_blocks: &mut LiveBlocks<'_>,
) -> Result<(), Failure> {
    let Some(path) = marker_path(ctx.store.home(), ctx.lead_session.as_ref()) else {
        return Ok(());
    };
    let name = marker_name(&path);
    let outcome = (|| -> Result<(), ReleaseError> {
        // The marker lock covers the scan and the unlink: a concurrent `spawn` is seen here or writes the marker again after.
        let _marker = ctx
            .store
            .lock(&format!("lead-{name}"), true)
            .map_err(|e| ReleaseError::Io(lock_io(e)))?;
        for other in task_files(ctx.store.home()).map_err(ReleaseError::Io)? {
            let other_name = other.file_name().map(OsStr::as_bytes).unwrap_or_default();
            let other_name = String::from_utf8_lossy(other_name).into_owned();
            let other_stem = stem(&other_name).to_string();
            if other_stem == task {
                continue;
            }
            // Tried, never waited for: this `down` holds its own task lock and the marker lock.
            let keep = match ctx.store.lock(&other_stem, false) {
                Err(LockError::Busy(_)) => {
                    ctx.warn(format!(
                        "team: keeping the lead marker: {other_name} is held by another command and was not read — run `team down` again once that command finishes"
                    ));
                    return Ok(());
                }
                Err(LockError::Io(err)) => return Err(ReleaseError::Io(err)),
                Ok(_held) => other_round_holds_the_marker(
                    ctx,
                    &other,
                    &other_name,
                    &other_stem,
                    live_blocks,
                )?,
            };
            if keep {
                return Ok(());
            }
        }
        match fs::remove_file(&path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(ReleaseError::Io(err)),
            _ => Ok(()),
        }
    })();
    match outcome {
        Ok(()) => Ok(()),
        Err(ReleaseError::Io(err)) => {
            ctx.warn(format!(
                "team: could not remove the lead marker {} ({})",
                path.display(),
                os_error_class(&err)
            ));
            Ok(())
        }
        Err(ReleaseError::Os(class)) => {
            ctx.warn(format!(
                "team: could not remove the lead marker {} ({class})",
                path.display()
            ));
            Ok(())
        }
        Err(ReleaseError::Failed(failure)) => Err(failure),
    }
}

enum ReleaseError {
    /// An OSError: `_release_lead` warns and keeps the marker.
    Io(io::Error),
    /// An OSError already classed, from a nested save.
    Os(&'static str),
    /// Anything else propagates to the command.
    Failed(Failure),
}

/// `sorted(home.glob("*.json"))`: every entry, hidden ones included, by name.
fn task_files(home: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(found),
        Err(err) => return Err(err),
    };
    for entry in entries {
        let entry = entry?;
        if entry.file_name().as_bytes().ends_with(b".json") {
            found.push(entry.path());
        }
    }
    found.sort();
    Ok(found)
}

/// `team.py` `Team._other_round_holds_the_marker`, under the other task's lock the caller holds.
fn other_round_holds_the_marker(
    ctx: &Ctx,
    other: &Path,
    name: &str,
    other_stem: &str,
    live_blocks: &mut LiveBlocks<'_>,
) -> Result<bool, ReleaseError> {
    let unreadable = || {
        ctx.warn(format!(
            "team: keeping the lead marker: {name} cannot be read — check its permissions, or restore or remove it, then run `team down` again"
        ));
        Ok(true)
    };
    let Ok(bytes) = fs::read(other) else {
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
        Err(err) => return Err(ReleaseError::Failed(Failure::internal(err.class()))),
    };
    let version = record.as_object().and_then(|r| r.get("schema_version"));
    let int = version.and_then(Value::as_int);
    let Some(current) = int
        .and_then(json::Int::as_i64)
        .filter(|v| (1..=SCHEMA_VERSION).contains(v))
    else {
        match int {
            Some(v) if v.gt(SCHEMA_VERSION) => ctx.warn(format!(
                "team: keeping the lead marker: {name} is of schema_version {v}, newer than this plugin reads ({SCHEMA_VERSION}) — update coding-policy, then run `team down` again"
            )),
            _ => ctx.warn(format!(
                "team: keeping the lead marker: {name} has an invalid schema_version ({}) — restore it from a backup, or remove it only if its round is over, then run `team down` again",
                version.map_or_else(|| "None".to_string(), pytext::repr_value)
            )),
        }
        return Ok(true);
    };
    let Some(mut record) = record.as_object().cloned() else {
        return Ok(true);
    };
    let problem = schema::invalid(&record, current).or_else(|| {
        let recorded = record.get("task").and_then(Value::as_text)?;
        (*recorded != *other_stem)
            .then(|| format!("it records task {}", pytext::repr_text(recorded)))
    });
    if let Some(problem) = problem {
        ctx.warn(format!(
            "team: keeping the lead marker: {name} is malformed ({problem}) — restore it from a backup or remove it if its round is over, then run `team down` again"
        ));
        return Ok(true);
    }
    if current < SCHEMA_VERSION {
        // The owner migrates a record it reads, under the lock the caller holds.
        match ctx.store.load(other_stem, true) {
            Ok(migrated) => record = migrated,
            Err(LoadError::Failed(Failure::Team { message, .. })) => {
                ctx.warn(format!(
                    "team: keeping the lead marker: {name} could not be migrated ({message}) — restore it from a backup, or remove it if its round is over, then run `team down` again"
                ));
                return Ok(true);
            }
            Err(LoadError::Failed(Failure::Io { class, .. })) => {
                return Err(ReleaseError::Os(class));
            }
            Err(err) => return Err(ReleaseError::Failed(err.into())),
        }
    }
    let lead = ctx
        .lead_session
        .as_ref()
        .map(|t| Value::Str(t.clone()))
        .unwrap_or(Value::Null);
    let workers = crate::records::workers(&record);
    if record.get("lead_session") != Some(&lead) || workers.is_empty() {
        return Ok(false);
    }
    let session = record
        .get("session")
        .and_then(Value::as_text)
        .cloned()
        .unwrap_or_else(|| Text::from(""));
    let live = match live_blocks(&session) {
        Ok(live) => live,
        Err(message) => {
            ctx.warn(format!(
                "team: keeping the lead marker: Rex could not confirm the workers of {other_stem} ({message}) — check the server with `rex whoami`, then run `team down` again"
            ));
            return Ok(true);
        }
    };
    Ok(workers.iter().any(|(_, w)| {
        w.as_object()
            .and_then(|w| w.get("block"))
            .and_then(Value::as_str)
            .is_some_and(|b| live.contains(b))
    }))
}

/// The Stop gate's `marked_lead`: whether `up` marked this terminal as a lead.
pub fn marked_lead(env: &Env) -> bool {
    let Some(session) = env.non_empty("REX_SESSION") else {
        return false;
    };
    let Some(session) = session.to_str() else {
        return false;
    };
    let lead = bare(session);
    if lead.is_empty()
        || env.non_empty("REX_TEAM_ROLE").is_some()
        || !schema::valid_marker_name(lead)
    {
        return false;
    }
    let home = match env.non_empty("REX_TEAM_HOME") {
        Some(home) => crate::store::python_path(home),
        None => env.home_dir().join(".rex-team"),
    };
    // A marker of another version is no usable state: never read as one, never migrated.
    match fs::read(home.join("leads").join(lead)) {
        Ok(bytes) => String::from_utf8(bytes).is_ok_and(|text| {
            pytext::universal_newlines(&text) == format!("schema_version: {LEAD_MARKER_VERSION}\n")
        }),
        // Something is there but cannot be read: the failure paths hold once rather than guess "not a lead".
        Err(err) => !matches!(
            err.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
        ),
    }
}
