//! Record-level helpers every command shares:
//! a worker's report delivery, fix allowance, ledger facts, obligations and
//! the retrospective cadence. Each reads or edits a validated record; the
//! `*_saved` forms take the task's lock, read the record fresh and save it.

use crate::error::Failure;
use crate::isotime::{self, Stamp};
use crate::json::{Object, Text, Value};
use crate::pytext;
use crate::schema::{self, FIX_ALLOWANCE, RETRO_INTERVAL_SEC, RETRO_SCHEMA_VERSION};
use crate::store::Store;
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::io;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

/// A path string from a record as Python's `Path(text)` opens it: `""` is
/// `.`, a lone surrogate in U+DC80..U+DCFF is its byte (`surrogateescape`).
/// Errs with the Python exception class a NUL or another surrogate raises.
pub fn os_path(text: &Text) -> Result<PathBuf, &'static str> {
    let mut bytes = Vec::new();
    for c in text.code_points() {
        match c {
            0 => return Err("ValueError"),
            0xDC80..=0xDCFF => bytes.push((c - 0xDC00) as u8),
            0xD800..=0xDFFF => return Err("UnicodeEncodeError"),
            _ => {
                let mut buf = [0u8; 4];
                bytes.extend(
                    char::from_u32(c)
                        .unwrap_or('\u{fffd}')
                        .encode_utf8(&mut buf)
                        .as_bytes(),
                );
            }
        }
    }
    if bytes.is_empty() {
        bytes.push(b'.');
    }
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}

/// Largest file a record may name (a report, a note): a bigger one reads as unreadable.
pub const NAMED_FILE_CAP: u64 = 16 * 1024 * 1024;

/// The bytes of the regular file a record names. A worker writes these files, so a symlink, a FIFO,
/// a device or an oversize file is refused (an `OSError` to every caller) instead of hanging the
/// lead's Stop gate or filling memory.
pub fn read_bytes(text: &Text) -> Result<Vec<u8>, ReadError> {
    use crate::regular::{Refusal, read};
    let path = os_path(text).map_err(ReadError::Value)?;
    read(&path, NAMED_FILE_CAP).map_err(|refusal| match refusal {
        Refusal::Missing => ReadError::Os(io::Error::from_raw_os_error(libc::ENOENT)),
        Refusal::Open(err) | Refusal::Read(err) => ReadError::Os(err),
        Refusal::Symlink => ReadError::Os(io::Error::other("a symbolic link is not read")),
        Refusal::NotRegular => ReadError::Os(io::Error::other("not a regular file")),
        Refusal::TooLarge => ReadError::Os(io::Error::other("larger than the read cap")),
    })
}

/// Why a file a record names could not be read.
#[derive(Debug)]
pub enum ReadError {
    /// An `OSError`.
    Os(io::Error),
    /// Another exception, by Python class: the path could not become one.
    Value(&'static str),
}

impl From<ReadError> for Failure {
    fn from(err: ReadError) -> Failure {
        match err {
            ReadError::Os(err) => err.into(),
            ReadError::Value(class) => Failure::internal(class),
        }
    }
}

/// The hex SHA-256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// `team.py` `Team._delivery`: whether the report a dispatch names starts
/// with its nonce line, and why. A missing file is undelivered; any other
/// read failure is the error Python raises.
pub fn delivery(dispatch: &Object) -> Result<(bool, &'static str), Failure> {
    delivery_of(dispatch.get("report"), dispatch.get("nonce"))
}

/// [`delivery`] on raw fields, in Python's order: the report is read before the nonce is looked at.
pub fn delivery_of(
    report: Option<&Value>,
    nonce: Option<&Value>,
) -> Result<(bool, &'static str), Failure> {
    let report = match report {
        Some(Value::Str(text)) => text,
        Some(_) => return Err(Failure::internal("TypeError")),
        None => return Err(Failure::internal("KeyError")),
    };
    let bytes = match read_bytes(report) {
        Ok(bytes) => bytes,
        Err(ReadError::Os(err)) if err.kind() == io::ErrorKind::NotFound => {
            return Ok((false, "report file missing"));
        }
        Err(err) => return Err(err.into()),
    };
    let text = String::from_utf8(bytes).map_err(|_| Failure::internal("UnicodeDecodeError"))?;
    let text = pytext::universal_newlines(&text);
    let nonce = match nonce {
        Some(Value::Str(nonce)) => nonce,
        Some(_) => return Err(Failure::internal("TypeError")),
        None => return Err(Failure::internal("KeyError")),
    };
    let wanted = pytext::concat(&[&Text::from("task-nonce: "), nonce]);
    if pytext::first_line(&text).map(Text::from) != Some(wanted) {
        return Ok((false, "report's first line is not this dispatch's nonce"));
    }
    Ok((true, "report present with this dispatch's nonce"))
}

/// The record's workers.
pub fn workers(record: &Object) -> &Object {
    static EMPTY: std::sync::OnceLock<Object> = std::sync::OnceLock::new();
    record
        .get("workers")
        .and_then(Value::as_object)
        .unwrap_or_else(|| EMPTY.get_or_init(Object::new))
}

/// A validated list field of the record, or empty.
pub fn list<'a>(record: &'a Object, field: &str) -> &'a [Value] {
    record
        .get(field)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// `team.py` `Team._worker`: the worker `role`, or `no_worker`.
pub fn worker<'a>(record: &'a Object, role: &str) -> Result<&'a Object, Failure> {
    workers(record)
        .get(role)
        .and_then(Value::as_object)
        .ok_or_else(|| {
            let task = record
                .get("task")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Failure::team(
                "no_worker",
                format!("task {task} has no {role} worker — `team spawn --role {role}` first"),
            )
        })
}

/// A worker's dispatches.
pub fn dispatches(worker: &Object) -> &[Value] {
    list(worker, "dispatches")
}

/// Fix rounds a worker has had.
pub fn fix_rounds(worker: &Object) -> usize {
    dispatches(worker)
        .iter()
        .filter(|d| {
            d.as_object()
                .and_then(|d| d.get("fix"))
                .is_some_and(Value::truthy)
        })
        .count()
}

/// Completed writer seats count even when their tabs and dispatch lists are gone.
pub fn prior_fixes(record: &Object) -> Option<i64> {
    record.get("prior_fixes")?.as_int()?.as_i64()
}

/// None means the task has never sent a writer its initial brief.
pub fn task_fixes(record: &Object) -> Option<i64> {
    workers(record)
        .iter()
        .filter_map(|(_, w)| w.as_object())
        .filter(|w| is_writer(w) && !dispatches(w).is_empty())
        .fold(prior_fixes(record), |spent, worker| {
            Some(spent.unwrap_or(0).saturating_add(fix_rounds(worker) as i64))
        })
}

/// Whether the worker is a writer: it has a branch.
pub fn is_writer(worker: &Object) -> bool {
    worker.get("branch").is_some_and(Value::truthy)
}

/// The default budget, spent legacy excess and explicit diagnosis grants.
pub fn allowance(record: &Object) -> i64 {
    let legacy = record
        .get("legacy_fixes")
        .and_then(Value::as_int)
        .and_then(|n| n.as_i64())
        .unwrap_or(0);
    let grants = list(record, "diagnoses")
        .iter()
        .filter_map(|d| d.as_object()?.get("bound")?.as_int()?.as_i64())
        .sum::<i64>();
    (FIX_ALLOWANCE + grants).saturating_add(legacy)
}

fn unresolved(entry: &Value) -> bool {
    entry
        .as_object()
        .and_then(|e| e.get("resolved_at"))
        .is_some_and(Value::is_null)
}

/// Obligations still open.
pub fn open_attention(record: &Object) -> usize {
    list(record, "attention")
        .iter()
        .filter(|e| unresolved(e))
        .count()
}

/// Obligations still open for `role`.
pub fn open_attention_for(record: &Object, role: &str) -> usize {
    list(record, "attention")
        .iter()
        .filter(|e| {
            unresolved(e)
                && e.as_object()
                    .and_then(|e| e.get("role"))
                    .and_then(Value::as_str)
                    == Some(role)
        })
        .count()
}

/// `team.py` `Team._kept`: what an earlier lead left in the record.
pub fn kept(record: &Object) -> [(&'static str, Value); 2] {
    [
        ("open_attention", Value::from(open_attention(record))),
        ("stows", Value::from(list(record, "stows").len())),
    ]
}

/// `team.py` `Team._note`: append one ledger fact unless the latest entry
/// for its subject already says it; true when added.
pub fn note(record: &mut Object, event: &str, fields: &[(&str, Value)], now: Stamp) -> bool {
    let subject = schema::LEDGER_SUBJECTS
        .iter()
        .find(|(name, _)| *name == event)
        .map_or(&[][..], |(_, s)| *s);
    let field = |name: &str| fields.iter().find(|(n, _)| *n == name).map(|(_, v)| v);
    let ledger = list(record, "ledger");
    let latest = ledger
        .iter()
        .rev()
        .filter_map(Value::as_object)
        .find(|entry| {
            entry.get("event").and_then(Value::as_str) == Some(event)
                && subject.iter().all(|name| entry.get(name) == field(name))
        });
    if latest.is_some_and(|latest| {
        fields
            .iter()
            .all(|(name, value)| latest.get(name) == Some(value))
    }) {
        return false;
    }
    let mut entry = Object::new();
    entry.insert("event", Value::str(event));
    entry.insert("at", Value::str(now.isoformat()));
    for (name, value) in fields {
        entry.insert(*name, value.clone());
    }
    if let Some(Value::Array(ledger)) = record.get_mut("ledger") {
        ledger.push(Value::Object(entry));
    }
    true
}

/// `team.py` `Team._open`: add an obligation unless an open one for this kind and role exists; true when added.
pub fn open(record: &mut Object, kind: &str, role: &str, detail: &str, now: Stamp) -> bool {
    let attention = list(record, "attention");
    let exists = attention.iter().filter_map(Value::as_object).any(|e| {
        e.get("kind").and_then(Value::as_str) == Some(kind)
            && e.get("role").and_then(Value::as_str) == Some(role)
            && e.get("resolved_at").is_some_and(Value::is_null)
    });
    if exists {
        return false;
    }
    let id = format!("a{}", attention.len() + 1);
    let entry = crate::object! {
        "id" => id,
        "kind" => kind,
        "role" => role,
        "detail" => detail,
        "opened_at" => now.isoformat(),
        "resolved_at" => Value::Null,
        "resolution" => Value::Null,
    };
    if let Some(Value::Array(list)) = record.get_mut("attention") {
        list.push(entry);
    }
    true
}

/// `team.py` `Team._attend`: open an obligation on a freshly read record, under the task's lock, and save it.
pub fn attend_saved(
    store: &Store,
    task: &str,
    kind: &str,
    role: &str,
    detail: &str,
    now: Stamp,
) -> Result<(), Failure> {
    let lock = store.lock(task, true)?;
    let mut fresh = store.load(task, true)?;
    if open(&mut fresh, kind, role, detail, now) {
        store.save(&fresh, &lock)?;
    }
    Ok(())
}

/// `team.py` `Team._record`: note one ledger fact on a freshly read record, under the task's lock, and save it.
pub fn record_saved(
    store: &Store,
    task: &str,
    event: &str,
    fields: &[(&str, Value)],
    now: Stamp,
) -> Result<(), Failure> {
    let lock = store.lock(task, true)?;
    let mut fresh = store.load(task, true)?;
    if note(&mut fresh, event, fields, now) {
        store.save(&fresh, &lock)?;
    }
    Ok(())
}

/// `team.py` `Team._retro_intact`: the saved retrospective is still the file that was saved, in the format this plugin reads.
pub fn retro_intact(entry: &Object) -> Result<bool, Failure> {
    let Some(path) = entry.get("path").and_then(Value::as_text) else {
        return Err(Failure::internal("TypeError"));
    };
    let bytes = match read_bytes(path) {
        Ok(bytes) => bytes,
        Err(ReadError::Os(_)) => return Ok(false),
        Err(err) => return Err(err.into()),
    };
    let sha = entry.get("sha256").and_then(Value::as_str);
    let text = String::from_utf8_lossy(&bytes);
    let wanted = format!("schema_version: {RETRO_SCHEMA_VERSION}");
    Ok(sha == Some(sha256_hex(&bytes).as_str())
        && pytext::first_line(&text) == Some(wanted.as_str()))
}

fn stamp_of(value: Option<&Value>) -> Option<Stamp> {
    value.and_then(Value::as_str).and_then(Stamp::parse)
}

fn newest_intact_retro(record: &Object) -> Result<Option<Stamp>, Failure> {
    let mut saved = Vec::new();
    for entry in list(record, "retros").iter().filter_map(Value::as_object) {
        if retro_intact(entry)?
            && let Some(at) = stamp_of(entry.get("at"))
        {
            saved.push(at);
        }
    }
    isotime::latest(saved.iter()).map_err(|_| Failure::internal("TypeError"))
}

/// `team.py` `Team._uncovered`: roles with an assignment no intact retrospective saved at or after its latest one covers.
pub fn uncovered(record: &Object, roles: &[String]) -> Result<Vec<String>, Failure> {
    let newest = newest_intact_retro(record)?;
    let mut out = Vec::new();
    for name in roles {
        let Some(last) = workers(record)
            .get(name)
            .and_then(Value::as_object)
            .and_then(|w| dispatches(w).last())
        else {
            continue;
        };
        let sent = stamp_of(last.as_object().and_then(|d| d.get("sent_at")));
        let covered = match (newest, sent) {
            (Some(newest), Some(sent)) => {
                newest
                    .compare(&sent)
                    .map_err(|_| Failure::internal("TypeError"))?
                    != std::cmp::Ordering::Less
            }
            _ => false,
        };
        if !covered {
            out.push(name.clone());
        }
    }
    Ok(out)
}

/// `team.py` `Team._retro_due`: whether a retrospective is due now (advisory).
pub fn retro_due(record: &Object, now: Stamp) -> Result<Value, Failure> {
    let assigned = workers(record)
        .iter()
        .any(|(_, w)| w.as_object().is_some_and(|w| !dispatches(w).is_empty()));
    let last = newest_intact_retro(record)?;
    let last_at = last.map(|l| l.isoformat());
    if !assigned {
        return Ok(crate::object! {
            "due" => false,
            "reason" => "no assignment yet: the first one sets the baseline",
            "last_at" => last_at,
        });
    }
    let Some(last) = last else {
        let reason = if list(record, "retros").is_empty() {
            "work exists and no retrospective has been saved"
        } else {
            "work exists and no saved retrospective verifies (missing, changed or of another format)"
        };
        return Ok(crate::object! { "due" => true, "reason" => reason, "last_at" => Value::Null });
    };
    let (Some(now_us), Some(last_us)) = (now.unix_micros(), last.unix_micros()) else {
        return Err(Failure::internal("TypeError"));
    };
    let age = (now_us - last_us) as f64 / 1e6;
    let hours = (age / 3600.0).floor() as i64;
    let reason = format!(
        "the last retrospective is {hours} hours old (interval {})",
        RETRO_INTERVAL_SEC / 3600
    );
    Ok(crate::object! {
        "due" => age >= RETRO_INTERVAL_SEC as f64,
        "reason" => reason,
        "last_at" => last_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_hashlib() {
        // hashlib.sha256(b"abc").hexdigest()
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_record_path_opens_as_python_opens_it() {
        assert_eq!(os_path(&Text::from("")), Ok(PathBuf::from(".")));
        assert_eq!(os_path(&Text::from("a\u{0}b")), Err("ValueError"));
        assert_eq!(
            os_path(&Text::from_units(vec![0x61, 0xDCFF])),
            Ok(PathBuf::from(OsString::from_vec(vec![b'a', 0xFF])))
        );
        assert_eq!(
            os_path(&Text::from_units(vec![0xD800])),
            Err("UnicodeEncodeError")
        );
    }
}

#[cfg(test)]
mod named_file_tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("rexlead-named-{}-{name}", std::process::id()));
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => panic!("cannot clear {}: {error}", dir.display()),
        }
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    fn remove(dir: &std::path::Path) {
        if let Err(error) = std::fs::remove_dir_all(dir) {
            panic!("cannot remove {}: {error}", dir.display());
        }
    }

    fn text(path: &std::path::Path) -> Text {
        Text::from(path.to_str().expect("utf-8 scratch path"))
    }

    #[test]
    fn a_regular_file_reads_and_a_fifo_a_symlink_and_a_directory_are_refused() {
        let dir = scratch("kinds");
        let file = dir.join("report.md");
        std::fs::write(&file, "task-nonce: n\n").expect("write");
        assert_eq!(
            read_bytes(&text(&file)).expect("regular"),
            b"task-nonce: n\n"
        );

        let fifo = dir.join("fifo.md");
        let c_path = std::ffi::CString::new(fifo.to_str().expect("utf-8")).expect("c string");
        // SAFETY: `c_path` is a valid NUL-terminated path and mkfifo reads it only for the call.
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        assert!(matches!(read_bytes(&text(&fifo)), Err(ReadError::Os(_))));

        let link = dir.join("link.md");
        symlink(&file, &link).expect("symlink");
        assert!(matches!(read_bytes(&text(&link)), Err(ReadError::Os(_))));
        assert!(matches!(read_bytes(&text(&dir)), Err(ReadError::Os(_))));

        let missing = read_bytes(&text(&dir.join("absent.md")));
        assert!(
            matches!(missing, Err(ReadError::Os(ref e)) if e.kind() == io::ErrorKind::NotFound)
        );
        remove(&dir);
    }

    #[test]
    fn a_report_that_is_a_fifo_is_not_delivered_and_never_blocks() {
        let dir = scratch("delivery");
        let fifo = dir.join("report.md");
        let c_path = std::ffi::CString::new(fifo.to_str().expect("utf-8")).expect("c string");
        // SAFETY: `c_path` is a valid NUL-terminated path and mkfifo reads it only for the call.
        assert_eq!(unsafe { libc::mkfifo(c_path.as_ptr(), 0o600) }, 0);
        let mut dispatch = Object::new();
        dispatch.insert("report", Value::Str(text(&fifo)));
        dispatch.insert("nonce", Value::Str(Text::from("n")));
        let result = delivery(&dispatch);
        assert!(result.is_err(), "{result:?}");
        remove(&dir);
    }
}
