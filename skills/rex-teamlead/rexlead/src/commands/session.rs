//! Session commands: `up`, `spawn`, `assign`, `wait`, `down`, `suggest`,
//! `standup` and `status`, which talk to a live Rex.
//!
//! Lock scopes follow Python: `up`, `assign` and `down` hold the task lock
//! throughout; `spawn`, `wait`, `status` and `standup` take it only around
//! the writes they make, never across a wait for a worker.

use super::Entry;
use crate::cli::Invocation;
use crate::context::Ctx;
use crate::error::Failure;
use crate::json::{Object, Text, Value};
use crate::records;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::rc::Rc;

pub mod dispatch;
pub mod rex;
pub mod round;
pub mod spawn;
pub mod standup;

use rex::{ProcessTransport, Rex, RexError, Transport};

pub const COMMANDS: &[Entry] = &[
    Entry {
        name: "up",
        run: round::up,
    },
    Entry {
        name: "spawn",
        run: spawn::spawn,
    },
    Entry {
        name: "assign",
        run: dispatch::assign,
    },
    Entry {
        name: "wait",
        run: dispatch::wait,
    },
    Entry {
        name: "status",
        run: round::status,
    },
    Entry {
        name: "suggest",
        run: round::suggest,
    },
    Entry {
        name: "down",
        run: round::down,
    },
    Entry {
        name: "standup",
        run: standup::standup,
    },
];

/// Injectable deadlines keep the session tests independent of real time.
#[derive(Clone, Copy, Debug)]
pub struct Timings {
    /// `MODEL_CONFIRM_SEC`: how long a pi footer may take to name its model.
    pub model_confirm_sec: f64,
    /// `MODEL_CONFIRM_POLL_SEC`.
    pub model_confirm_poll_sec: f64,
    /// `SUBMIT_CONFIRM_SEC`: how long a copilot worker gets to react to an Enter.
    pub submit_confirm_sec: f64,
    /// `ASSIGN_SETTLE_SEC`: a fresh worker's startup `working` blip settles within this.
    pub assign_settle_sec: f64,
}

impl Default for Timings {
    fn default() -> Timings {
        Timings {
            model_confirm_sec: 15.0,
            model_confirm_poll_sec: 0.5,
            submit_confirm_sec: 20.0,
            assign_settle_sec: 15.0,
        }
    }
}

/// Where the session commands meet the world: Rex, the `PATH` lookup and
/// their waits. Production is [`Seams::production`]; tests inject fakes
/// through [`crate::run_with_seams`].
#[derive(Clone)]
pub struct Seams {
    pub transport: Rc<dyn Transport>,
    pub which: Rc<dyn Fn(&str) -> bool>,
    pub timings: Timings,
    /// How a record save flushes the records directory; `None` is `File::sync_all`.
    pub directory_sync: Option<crate::store::DirectorySync>,
}

impl Seams {
    /// Real `rex` processes, the process `PATH` and the documented waits.
    pub fn production() -> Seams {
        Seams {
            transport: Rc::new(ProcessTransport::default()),
            which: Rc::new(|name| which(name, std::env::var_os("PATH").as_deref())),
            timings: Timings::default(),
            directory_sync: None,
        }
    }
}

/// Python `shutil.which(name) is not None` on POSIX: an existing,
/// executable, non-directory file in a `PATH` entry (`/bin:/usr/bin` when unset).
pub fn which(name: &str, path: Option<&OsStr>) -> bool {
    which_path(OsStr::new(name), path).is_some()
}

/// Python `shutil.which(name)` on POSIX: the first existing, executable,
/// non-directory file `name` names in a `PATH` entry, or `name` itself when it holds a `/`.
pub fn which_path(name: &OsStr, path: Option<&OsStr>) -> Option<std::path::PathBuf> {
    let candidates: Vec<std::path::PathBuf> = if name.as_bytes().contains(&b'/') {
        vec![std::path::PathBuf::from(name)]
    } else {
        let path = path.unwrap_or(OsStr::new("/bin:/usr/bin"));
        path.as_bytes()
            .split(|&b| b == b':')
            .map(|dir| std::path::Path::new(OsStr::from_bytes(dir)).join(name))
            .collect()
    };
    candidates.into_iter().find(|file| {
        let Ok(c) = std::ffi::CString::new(file.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: a NUL-terminated path for the duration of the call.
        let executable = unsafe { libc::access(c.as_ptr(), libc::F_OK | libc::X_OK) } == 0;
        executable && !file.is_dir()
    })
}

/// One command's view of the round: the context, Rex and the seams.
pub struct Team<'a> {
    pub ctx: &'a Ctx,
    pub rex: Rex,
    pub seams: Seams,
}

impl<'a> Team<'a> {
    pub fn new(ctx: &'a Ctx) -> Team<'a> {
        let seams = ctx.session.clone().unwrap_or_else(Seams::production);
        Team {
            ctx,
            rex: Rex::new(ctx.rex_bin.clone(), seams.transport.clone()),
            seams,
        }
    }

    /// Names the worker tab `<role> · <agent>[ · <suffix>]`.
    /// A record title prefixes it: `<title> · <role> · <agent>[ · <suffix>]`.
    pub fn label(
        &self,
        record: &Object,
        role: &str,
        suffix: Option<&str>,
    ) -> Result<Vec<(&'static str, Value)>, Failure> {
        let worker = records::worker(record, role)?;
        let mut parts = Vec::new();
        if let Some(title) = record.get("title").and_then(Value::as_text)
            && title.as_str().is_some_and(|text| !text.is_empty())
        {
            parts.push(title.clone());
        }
        parts.push(Text::from(role));
        parts.push(pytext_str(worker.get("agent").unwrap_or(&Value::Null)));
        // Python's `[suffix] if suffix else []`: an empty suffix adds nothing.
        if let Some(suffix) = suffix.filter(|s| !s.is_empty()) {
            parts.push(Text::from(suffix));
        }
        let label = join(&parts, " · ");
        let session = text_field(record, "session")?;
        let window = text_field(worker, "window")?;
        match self.rex.set_window_label(&session, &window, &label) {
            Ok(()) => Ok(vec![("tab_label", Value::Str(label))]),
            // The label is cosmetic: a `rex` that cannot even start is reported, never raised.
            Err(RexError::Other(Failure::Io { class, .. })) => Ok(vec![
                ("tab_label", Value::Null),
                (
                    "tab_label_error",
                    Value::str(format!(
                        "`{}` could not be started ({class}) — check that it is Rex and executable, or pass --rex with its path",
                        self.ctx.rex_bin.to_string_lossy()
                    )),
                ),
            ]),
            Err(RexError::Other(failure)) => Err(failure),
            Err(err) => Ok(vec![
                ("tab_label", Value::Null),
                ("tab_label_error", Value::str(err.message())),
            ]),
        }
    }
}

/// `str(value)` of a record value.
pub fn pytext_str(value: &Value) -> Text {
    crate::pytext::str_value(value)
}

/// `sep.join(parts)`.
pub fn join(parts: &[Text], sep: &str) -> Text {
    let sep = Text::from(sep);
    let mut pieces: Vec<&Text> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            pieces.push(&sep);
        }
        pieces.push(part);
    }
    crate::pytext::concat(&pieces)
}

/// A string field of a validated record or worker.
pub fn text_field(object: &Object, field: &str) -> Result<Text, Failure> {
    match object.get(field) {
        Some(Value::Str(text)) => Ok(text.clone()),
        Some(_) => Err(Failure::internal("TypeError")),
        None => Err(Failure::internal("KeyError")),
    }
}

/// An option's text as Python holds it (`surrogateescape`).
pub fn option_text(invocation: &Invocation, flag: &str) -> Option<Text> {
    super::records::optional_text(invocation, flag)
}

/// `--role` as a string; a role that is not UTF-8 shows lossily.
pub fn role(invocation: &Invocation) -> String {
    invocation
        .text("--role")
        .map(|t| t.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// An integer option.
pub fn int_option(invocation: &Invocation, flag: &str) -> i64 {
    match invocation.value(flag) {
        Some(crate::cli::Value::Int(n)) => n.saturating(),
        _ => 0,
    }
}

/// A float option.
pub fn float_option(invocation: &Invocation, flag: &str) -> f64 {
    match invocation.value(flag) {
        Some(crate::cli::Value::Float(n)) => *n,
        Some(crate::cli::Value::Int(n)) => n.saturating() as f64,
        _ => 0.0,
    }
}

/// Every value of an append option.
pub fn list_option(invocation: &Invocation, flag: &str) -> Vec<OsString> {
    match invocation.value(flag) {
        Some(crate::cli::Value::List(items)) => items.clone(),
        _ => Vec::new(),
    }
}

/// A record path string as the path Python opens.
pub fn path_of(text: &Text) -> Result<std::path::PathBuf, Failure> {
    records::os_path(text).map_err(Failure::internal)
}

/// The record's workers, mutable.
pub fn workers_mut(record: &mut Object) -> Result<&mut Object, Failure> {
    record
        .get_mut("workers")
        .and_then(Value::as_object_mut)
        .ok_or_else(|| Failure::internal("KeyError"))
}

/// A worker's last dispatch, when it has one.
pub fn last_dispatch(worker: &Object) -> Option<&Object> {
    records::dispatches(worker)
        .last()
        .and_then(Value::as_object)
}

/// Delivery status of the latest assignment, or null before the first dispatch.
pub fn delivered(worker: &Object) -> Result<Value, Failure> {
    Ok(match last_dispatch(worker) {
        Some(last) => Value::from(records::delivery(last)?.0),
        None => Value::Null,
    })
}

/// A worker's state as `(self.rex.status(...) or {}).get("state", default)`.
pub fn live_state(
    team: &Team<'_>,
    record: &Object,
    worker: &Object,
    default: Value,
) -> Result<Value, Failure> {
    let session = text_field(record, "session")?;
    let block = text_field(worker, "block")?;
    let status = team.rex.status(&session, &block)?;
    Ok(status
        .and_then(|s| s.get("state").cloned())
        .unwrap_or(default))
}

/// Code points of a text, for Python's `sorted` of strings.
pub fn sort_key(text: &Text) -> Vec<u32> {
    text.code_points()
}
