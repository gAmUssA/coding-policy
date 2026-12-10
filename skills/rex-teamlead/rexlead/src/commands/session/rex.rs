//! The `rex` CLI as the team's execution surface: `rexlead/rex.py`.
//!
//! Every call goes through a [`Transport`] (one argv in, an exit status and
//! stdout out) and every event read through its event stream, so tests
//! never start Rex. Blocks are addressed by their full `block:<uuid>` ids
//! inside one session; nothing here renames, focuses or switches a session
//! the operator did not hand over. Rex's stderr is never read or echoed: it
//! can carry tokens or pasted text.

use crate::error::Failure;
use crate::json::{self, Object, Text, Value};
use crate::process;
use crate::pytext;
use std::collections::HashSet;
use std::ffi::OsString;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::ffi::OsStringExt;
use std::process::{Child, Command, Stdio};
use std::rc::Rc;
use std::time::{Duration, Instant};

pub const TERMINAL: &str = "com.superlogical.terminal";
/// Seconds one `rex` call may take before it counts as unanswered.
pub const CALL_TIMEOUT_SEC: u64 = 30;
/// Program status states (OSC 7501) an agent reports.
pub const READY: [&str; 2] = ["idle", "done"];
pub const FINISHED: [&str; 2] = ["done", "error"];
/// How long an event stream may stay quiet before the status is read again.
const QUIET_SEC: f64 = 1.0;
/// The least a status read inside a wait is given, however little of the wait is left.
const STATUS_READ_FLOOR: Duration = Duration::from_secs(1);
/// How long a terminated `rex events` gets to exit before it is killed.
const TERMINATE_GRACE: Duration = Duration::from_secs(1);
const REAP_POLL: Duration = Duration::from_millis(5);

/// One finished `rex` call: Python's `returncode` (minus the signal for a
/// killed process) and its stdout.
pub struct Done {
    pub code: i32,
    pub stdout: Vec<u8>,
}

/// Why a `rex` call has no [`Done`].
#[derive(Debug)]
pub enum CallError {
    /// The executable does not exist.
    NotFound,
    /// No answer within the call budget; the process was killed.
    TimedOut,
    /// Any other `OSError` starting or reading it.
    Io(io::Error),
}

/// A running `rex events` stream.
pub trait EventStream {
    /// The descriptor its lines arrive on.
    fn fd(&self) -> RawFd;
    /// Stop the stream; never fails the wait that used it.
    fn terminate(&mut self);
}

/// How `rex` is run: real processes in production, a fake in tests.
pub trait Transport {
    fn run(&self, argv: &[OsString]) -> Result<Done, CallError>;
    /// [`Transport::run`] answered within `budget` when that is shorter than the call budget.
    fn run_within(&self, argv: &[OsString], _budget: Duration) -> Result<Done, CallError> {
        self.run(argv)
    }
    fn events(&self, argv: &[OsString]) -> io::Result<Box<dyn EventStream>>;
}

/// `rex.py` `RexError` and `Timeout`, and the failures Python would raise from deeper down.
#[derive(Debug)]
pub enum RexError {
    /// A Rex call failed; `timed_out` means it got no answer, so its effect is unknown.
    Failed { message: String, timed_out: bool },
    /// A wait ran out its budget.
    Timeout(String),
    /// Any other failure (an `OSError`, a malformed answer), as `main()` reports it.
    Other(Failure),
}

impl RexError {
    fn failed(message: impl Into<String>) -> RexError {
        RexError::Failed {
            message: message.into(),
            timed_out: false,
        }
    }

    /// What went wrong, for a message naming it: a non-Rex failure as its `strerror` or exception class.
    pub fn cause(&self) -> String {
        match self {
            RexError::Other(Failure::Io { strerror, .. }) => strerror.clone(),
            RexError::Other(Failure::Internal { class }) => class.clone(),
            other => other.message(),
        }
    }

    /// The message a `RexError` carries; a non-Rex failure has its envelope message.
    pub fn message(&self) -> String {
        match self {
            RexError::Failed { message, .. } | RexError::Timeout(message) => message.clone(),
            RexError::Other(failure) => failure.message(),
        }
    }
}

impl From<RexError> for Failure {
    fn from(err: RexError) -> Failure {
        match err {
            RexError::Failed { message, .. } | RexError::Timeout(message) => Failure::Rex(message),
            RexError::Other(failure) => failure,
        }
    }
}

impl From<Failure> for RexError {
    fn from(failure: Failure) -> RexError {
        RexError::Other(failure)
    }
}

/// A record string as the argument Python's `subprocess` passes: UTF-8, a
/// lone surrogate in U+DC80..U+DCFF as its byte. Errs as Python does.
pub fn os_arg(text: &Text) -> Result<OsString, Failure> {
    let mut bytes = Vec::new();
    for c in text.code_points() {
        match c {
            0 => return Err(Failure::internal("ValueError")),
            0xDC80..=0xDCFF => bytes.push((c - 0xDC00) as u8),
            0xD800..=0xDFFF => return Err(Failure::internal("UnicodeEncodeError")),
            _ => {
                let mut buf = [0u8; 4];
                let c = char::from_u32(c).unwrap_or('\u{fffd}');
                bytes.extend(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    Ok(OsString::from_vec(bytes))
}

/// `rex.py` `lua_json`: a Lua expression that decodes `value` from JSON in a long bracket.
pub fn lua_json(value: &Text) -> String {
    let text = json::dumps(&Value::Str(value.clone()));
    let mut level = 0;
    while text.contains(&format!("]{}]", "=".repeat(level))) {
        level += 1;
    }
    let eq = "=".repeat(level);
    format!("rex.json.decode([{eq}[{text}]{eq}])")
}

/// The `rex` client of one command.
pub struct Rex {
    binary: OsString,
    transport: Rc<dyn Transport>,
}

fn missing(class: &str) -> RexError {
    RexError::Other(Failure::internal(class))
}

/// `value[key]` as Python indexes a JSON answer: KeyError or TypeError when it cannot.
fn index<'a>(value: &'a Value, key: &str) -> Result<&'a Value, RexError> {
    match value {
        Value::Object(o) => o.get(key).ok_or_else(|| missing("KeyError")),
        _ => Err(missing("TypeError")),
    }
}

fn first(value: &Value) -> Result<&Value, RexError> {
    match value {
        Value::Array(a) => a.first().ok_or_else(|| missing("IndexError")),
        Value::Object(_) => Err(missing("KeyError")),
        _ => Err(missing("TypeError")),
    }
}

fn text(value: &Value) -> Result<Text, RexError> {
    value.as_text().cloned().ok_or_else(|| missing("TypeError"))
}

impl Rex {
    pub fn new(binary: OsString, transport: Rc<dyn Transport>) -> Rex {
        Rex { binary, transport }
    }

    fn shown(&self) -> String {
        self.binary.to_string_lossy().into_owned()
    }

    /// One call: stdout as text, or why there is none.
    pub fn run(&self, args: &[OsString]) -> Result<String, RexError> {
        self.run_within(args, None)
    }

    /// [`Rex::run`] cut short at `budget`, when one is given and shorter than the call budget.
    fn run_within(&self, args: &[OsString], budget: Option<Duration>) -> Result<String, RexError> {
        let mut argv = vec![self.binary.clone()];
        argv.extend_from_slice(args);
        let verb = args
            .first()
            .map(|a| a.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ran = match budget {
            Some(budget) => self.transport.run_within(&argv, budget),
            None => self.transport.run(&argv),
        };
        let done = match ran {
            Ok(done) => done,
            Err(CallError::NotFound) => {
                return Err(RexError::failed(format!(
                    "`{}` not found — install Rex or pass --rex with its path",
                    self.shown()
                )));
            }
            Err(CallError::TimedOut) => {
                // A bounded call names the bound it actually had, never the full call budget.
                let shown = match budget {
                    Some(budget) if budget < Duration::from_secs(CALL_TIMEOUT_SEC) => {
                        format!("{:.1}", budget.as_secs_f64())
                    }
                    _ => CALL_TIMEOUT_SEC.to_string(),
                };
                return Err(RexError::Failed {
                    message: format!(
                        "`rex {verb}` did not answer within {shown}s — check the server with `rex whoami`"
                    ),
                    timed_out: true,
                });
            }
            Err(CallError::Io(err)) => return Err(RexError::Other(err.into())),
        };
        if done.code != 0 {
            // Rex's stderr is never echoed: it can carry tokens or pasted text.
            return Err(RexError::failed(format!(
                "`rex {verb}` exited {} — check the server with `rex whoami` and the session with `rex ls`",
                done.code
            )));
        }
        let out = String::from_utf8(done.stdout).map_err(|_| missing("UnicodeDecodeError"))?;
        Ok(pytext::universal_newlines(&out))
    }

    /// One call whose stdout is JSON.
    pub fn json(&self, args: &[OsString]) -> Result<Value, RexError> {
        self.json_within(args, None)
    }

    fn json_within(&self, args: &[OsString], budget: Option<Duration>) -> Result<Value, RexError> {
        let out = self.run_within(args, budget)?;
        parse(args, &out)
    }

    /// Every live session, each with a string `session_id`.
    pub fn sessions(&self) -> Result<Vec<Object>, RexError> {
        let value = self.json(&args(&["ls", "--json"]))?;
        let sessions = value
            .as_object()
            .and_then(|v| v.get("sessions"))
            .and_then(Value::as_array);
        let valid = sessions.filter(|list| {
            list.iter().all(|s| {
                s.as_object()
                    .and_then(|s| s.get("session_id"))
                    .is_some_and(|id| id.as_text().is_some())
            })
        });
        let Some(list) = valid else {
            return Err(RexError::failed(
                "`rex ls --json` returned no valid session list — update Rex to 0.1.0 (1853) or later and retry",
            ));
        };
        Ok(list.iter().filter_map(Value::as_object).cloned().collect())
    }

    /// Whether `session` is live.
    pub fn session_live(&self, session: &Text) -> Result<bool, RexError> {
        Ok(self
            .sessions()?
            .iter()
            .any(|s| s.get("session_id").and_then(Value::as_text) == Some(session)))
    }

    /// A new session: `(session_id, window_id, block_id)` of its first window.
    pub fn new_session(&self, label: &str, cwd: &OsString) -> Result<(Text, Text), RexError> {
        let value = self.json(&[
            OsString::from("new"),
            OsString::from(label),
            OsString::from("--cwd"),
            cwd.clone(),
            OsString::from("--json"),
        ])?;
        let session = index(&value, "session_id")?;
        let window = first(index(&value, "initial_windows")?)?;
        let window_id = index(window, "window_id")?;
        first(index(window, "block_ids")?)?;
        Ok((text(session)?, text(window_id)?))
    }

    /// A new window in `session` running `argv` through the login shell;
    /// `label` names its block. Returns `(window_id, block_id)`. An answer
    /// that cannot be read is [`RexError::Other`]: the window may be open.
    pub fn launch(
        &self,
        session: &Text,
        label: &str,
        cwd: &OsString,
        argv: &[OsString],
    ) -> Result<(Text, Text), RexError> {
        let mut call = vec![
            OsString::from("run"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("-c"),
            cwd.clone(),
            OsString::from("--label"),
            OsString::from(label),
            OsString::from("--focus=false"),
            OsString::from("--json"),
            OsString::from("--"),
        ];
        call.extend_from_slice(argv);
        let out = self.run(&call)?;
        // Rex ran the call and answered: an answer that is not JSON is no refusal, as the window may be open.
        let value = parse(&call, &out).map_err(|err| match err {
            RexError::Failed { message, .. } => RexError::Other(Failure::Rex(message)),
            other => other,
        })?;
        let window = index(&value, "window_id")?;
        let block = first(index(&value, "block_ids")?)?;
        Ok((text(window)?, text(block)?))
    }

    pub fn set_window_label(
        &self,
        session: &Text,
        window: &Text,
        label: &Text,
    ) -> Result<(), RexError> {
        let script = format!(
            "return {{rex.session.set_window_label{{window_id = {}, label = {}}}}}",
            lua_json(window),
            lua_json(label)
        );
        self.run(&[
            OsString::from("do"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("-e"),
            OsString::from(script),
        ])
        .map(drop)
    }

    pub fn close(&self, session: &Text, block: &Text) -> Result<(), RexError> {
        self.run(&[
            OsString::from("block"),
            OsString::from("close"),
            OsString::from("-s"),
            os_arg(session)?,
            os_arg(block)?,
        ])
        .map(drop)
    }

    /// Block ids in `session`; empty when the session itself is gone.
    pub fn live_blocks(&self, session: &Text) -> Result<HashSet<String>, RexError> {
        if !self.session_live(session)? {
            return Ok(HashSet::new());
        }
        let value = self.json(&[
            OsString::from("do"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("-e"),
            OsString::from("return rex.session.list_blocks{}"),
        ])?;
        let blocks = value
            .as_object()
            .and_then(|v| v.get("blocks"))
            .and_then(Value::as_array)
            .filter(|list| {
                list.iter().all(|b| {
                    b.as_object()
                        .and_then(|b| b.get("block_id"))
                        .is_some_and(|id| id.as_text().is_some())
                })
            });
        let Some(blocks) = blocks else {
            return Err(RexError::failed(format!(
                "Rex returned no valid block list for {} — update Rex to 0.1.0 (1853) or later and retry",
                session.to_lossy()
            )));
        };
        Ok(blocks
            .iter()
            .filter_map(|b| b.as_object()?.get("block_id")?.as_text())
            .map(Text::to_lossy)
            .collect())
    }

    /// The block's root program status record, or None.
    pub fn status(&self, session: &Text, block: &Text) -> Result<Option<Object>, RexError> {
        self.status_within(session, block, None)
    }

    fn status_within(
        &self,
        session: &Text,
        block: &Text,
        budget: Option<Duration>,
    ) -> Result<Option<Object>, RexError> {
        let script = format!(
            "return rex.block.call('{TERMINAL}', 'program_status', {{block_id = {}}})",
            lua_json(block)
        );
        let value = self.json_within(
            &[
                OsString::from("do"),
                OsString::from("-s"),
                os_arg(session)?,
                OsString::from("-e"),
                OsString::from(script),
            ],
            budget,
        )?;
        let records = value
            .as_object()
            .and_then(|v| v.get("records"))
            .and_then(Value::as_array);
        Ok(records.and_then(|records| {
            records
                .iter()
                .filter_map(Value::as_object)
                .find(|r| !r.get("id").is_some_and(Value::truthy))
                .cloned()
        }))
    }

    /// The `state` of the block's status, when it has one.
    pub fn state(&self, session: &Text, block: &Text) -> Result<Option<Value>, RexError> {
        Ok(self
            .status(session, block)?
            .and_then(|s| s.get("state").cloned()))
    }

    pub fn paste(&self, session: &Text, block: &Text, text: &Text) -> Result<(), RexError> {
        let payload = crate::object! {
            "session_id" => session.clone(),
            "block_id" => block.clone(),
            "event" => crate::object! { "type" => "paste", "payload" => crate::object! { "text" => text.clone() } },
        };
        self.run(&[
            OsString::from("api"),
            OsString::from("call"),
            OsString::from("block.event"),
            OsString::from(json::dumps(&payload)),
        ])
        .map(drop)
    }

    pub fn keys(&self, session: &Text, block: &Text, keys: &[&str]) -> Result<(), RexError> {
        let mut call = vec![
            OsString::from("send-key"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("-b"),
            os_arg(block)?,
        ];
        call.extend(keys.iter().map(OsString::from));
        self.run(&call).map(drop)
    }

    pub fn capture(&self, session: &Text, block: &Text) -> Result<String, RexError> {
        self.run(&[
            OsString::from("capture"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("-b"),
            os_arg(block)?,
            OsString::from("--trim"),
        ])
    }

    /// Blocks until `accept` holds for the block's program status, or the budget ends.
    ///
    /// Events arrive as they happen. The stream subscribes asynchronously, so
    /// a change made before it connects would be missed; the status is also
    /// re-read whenever no event arrives within a second, which bounds that
    /// gap. Returns the accepted record (None when Rex has no status).
    pub fn wait_status(
        &self,
        session: &Text,
        block: &Text,
        accept: &mut dyn FnMut(Option<&Object>) -> bool,
        timeout_sec: f64,
    ) -> Result<Option<Object>, RexError> {
        let argv = vec![
            self.binary.clone(),
            OsString::from("events"),
            OsString::from("-s"),
            os_arg(session)?,
            OsString::from("--json"),
        ];
        let mut stream = self.transport.events(&argv).map_err(|err| {
            RexError::failed(format!(
                "could not start `{} events` ({}) — install Rex or pass its path with `--rex`",
                self.shown(),
                crate::error::strerror(&err)
            ))
        })?;
        // The stream stops on every path; stopping it never changes the outcome.
        let outcome = self.watch(stream.fd(), session, block, accept, timeout_sec);
        stream.terminate();
        outcome
    }

    fn watch(
        &self,
        fd: RawFd,
        session: &Text,
        block: &Text,
        accept: &mut dyn FnMut(Option<&Object>) -> bool,
        timeout_sec: f64,
    ) -> Result<Option<Object>, RexError> {
        // A budget past what the clock can hold never runs out, as Python's float deadline does not.
        let deadline = Instant::now().checked_add(duration(timeout_sec));
        let expired = || {
            RexError::Timeout(format!(
                "block {} did not reach the awaited state within {}s",
                block.to_lossy(),
                pytext::float_repr(timeout_sec)
            ))
        };
        // Each read gets what is left of the wait, never less than the floor: a silent Rex fails the wait on time.
        let read = || {
            let left = deadline.map(|d| d.saturating_duration_since(Instant::now()));
            self.status_within(session, block, left.map(|l| l.max(STATUS_READ_FLOOR)))
        };
        let record = read()?;
        if accept(record.as_ref()) {
            return Ok(record);
        }
        let mut pending: Vec<u8> = Vec::new();
        loop {
            while let Some(end) = pending.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = pending.drain(..=end).collect();
                let line = String::from_utf8_lossy(&line[..line.len() - 1]).into_owned();
                if let Some(record) = status_event(&line, block)
                    && accept(Some(&record))
                {
                    return Ok(Some(record));
                }
            }
            let left = deadline.map_or(Duration::MAX, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            if left.is_zero() {
                return Err(expired());
            }
            if !readable(fd, left.min(duration(QUIET_SEC)))? {
                let record = read()?;
                if record.is_some() && accept(record.as_ref()) {
                    return Ok(record);
                }
                continue;
            }
            let mut chunk = [0u8; 65536];
            // SAFETY: `fd` is the stream's open descriptor and `chunk` is writable for its length.
            let n = unsafe { libc::read(fd, chunk.as_mut_ptr().cast(), chunk.len()) };
            if n < 0 {
                let err = io::Error::last_os_error();
                if err.kind() == io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(RexError::Other(err.into()));
            }
            if n == 0 {
                return Err(RexError::failed(
                    "the Rex event stream closed — check the server with `rex whoami`, then wait again",
                ));
            }
            pending.extend_from_slice(&chunk[..n as usize]);
        }
    }
}

/// The JSON answer of the call `args`; text that is not JSON says to update Rex.
fn parse(args: &[OsString], out: &str) -> Result<Value, RexError> {
    match json::loads(out, json::Options::default()) {
        Ok(value) => Ok(value),
        Err(err) if err.is_value_error() => Err(RexError::failed(format!(
            "`rex {}` returned non-JSON output — update Rex and retry",
            args.first()
                .map(|a| a.to_string_lossy().into_owned())
                .unwrap_or_default()
        ))),
        Err(err) => Err(missing(err.class())),
    }
}

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

/// Seconds as a duration; a negative, NaN or huge budget saturates.
pub fn duration(seconds: f64) -> Duration {
    Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::MAX)
}

/// Whether `fd` has data or end-of-file within `within`.
fn readable(fd: RawFd, within: Duration) -> Result<bool, RexError> {
    let mut poll = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let millis = i32::try_from(within.as_millis().max(1)).unwrap_or(i32::MAX);
    // SAFETY: one valid pollfd for the duration of the call.
    let ready = unsafe { libc::poll(&raw mut poll, 1, millis) };
    if ready < 0 {
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            return Ok(false);
        }
        return Err(RexError::Other(err.into()));
    }
    Ok(ready > 0)
}

/// `rex.py` `_status_event`: the root status record a `program_status_changed`
/// event of `block` carries (`{"state": "cleared"}` when it carries none).
/// A line of another shape is no status event.
pub fn status_event(line: &str, block: &Text) -> Option<Object> {
    let event = json::loads(line, json::Options::default()).ok()?;
    let inner = field(field(Some(&event), "payload"), "event");
    let payload = field(inner, "payload");
    let named = |key: &str| field(payload, key);
    if field(inner, "type").and_then(Value::as_str) != Some("block_event")
        || named("block_id").and_then(Value::as_text) != Some(block)
        || named("name").and_then(Value::as_str) != Some("program_status_changed")
    {
        return None;
    }
    let status = named("payload");
    if field(status, "id").is_some_and(Value::truthy) {
        return None;
    }
    match field(status, "record") {
        Some(Value::Object(record)) if !record.is_empty() => Some(record.clone()),
        _ => Some(Object::from_pairs([("state", Value::str("cleared"))])),
    }
}

fn field<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    value?.as_object()?.get(key).filter(|v| v.truthy())
}

/// The production transport: `rex` as a child process, killed and reaped
/// once it outlives `call_timeout` (CALL_TIMEOUT_SEC).
pub struct ProcessTransport {
    pub call_timeout: Duration,
}

impl Default for ProcessTransport {
    fn default() -> ProcessTransport {
        ProcessTransport {
            call_timeout: Duration::from_secs(CALL_TIMEOUT_SEC),
        }
    }
}

impl Transport for ProcessTransport {
    /// The call budget bounds reading the output too: a descendant that keeps
    /// stdout open past `rex`'s exit runs the call into [`CallError::TimedOut`].
    fn run(&self, argv: &[OsString]) -> Result<Done, CallError> {
        self.run_within(argv, self.call_timeout)
    }

    fn run_within(&self, argv: &[OsString], budget: Duration) -> Result<Done, CallError> {
        let Some((program, rest)) = argv.split_first() else {
            return Err(CallError::NotFound);
        };
        let timed = process::run_with(
            Command::new(program).args(rest),
            self.call_timeout.min(budget),
            process::Stderr::Discard,
        );
        match timed {
            Ok(process::Timed::Done { status, stdout, .. }) => Ok(Done {
                code: returncode(&status),
                stdout,
            }),
            Ok(process::Timed::TimedOut) => Err(CallError::TimedOut),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Err(CallError::NotFound),
            Err(err) => Err(CallError::Io(err)),
        }
    }

    fn events(&self, argv: &[OsString]) -> io::Result<Box<dyn EventStream>> {
        let Some((program, rest)) = argv.split_first() else {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        };
        let child = Command::new(program)
            .args(rest)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Box::new(ProcessStream { child }))
    }
}

/// Python's `returncode`: the exit code, or minus the signal that ended the process.
fn returncode(status: &std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status
        .code()
        .unwrap_or_else(|| -status.signal().unwrap_or(0))
}

struct ProcessStream {
    child: Child,
}

impl EventStream for ProcessStream {
    fn fd(&self) -> RawFd {
        self.child.stdout.as_ref().map_or(-1, AsRawFd::as_raw_fd)
    }

    fn terminate(&mut self) {
        // SIGTERM as Python's `terminate`, then reaped; a stream that ignores it is killed after a grace period.
        let pid = libc::pid_t::try_from(self.child.id()).unwrap_or(0);
        if matches!(self.child.try_wait(), Ok(None)) && pid > 0 {
            // SAFETY: signalling our own unreaped child by its pid.
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
        let deadline = Instant::now() + TERMINATE_GRACE;
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) if Instant::now() >= deadline => break,
                Ok(None) => std::thread::sleep(REAP_POLL),
                Err(_) => break,
            }
        }
        process::kill_and_reap(&mut self.child);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_json_picks_a_long_bracket_the_text_never_closes() {
        assert_eq!(
            lua_json(&Text::from("window:1")),
            "rex.json.decode([[\"window:1\"]])"
        );
        assert_eq!(
            lua_json(&Text::from("a]]b]=]c")),
            "rex.json.decode([==[\"a]]b]=]c\"]==])"
        );
        assert_eq!(
            lua_json(&Text::from("dev · claude")),
            "rex.json.decode([[\"dev \\u00b7 claude\"]])"
        );
    }

    #[test]
    fn only_a_root_status_of_this_block_counts() {
        let block = Text::from("block:a");
        let event = |block: &str, id: &str, record: &str| {
            format!(
                r#"{{"type": "session_event", "payload": {{"session_id": "s", "event": {{"type": "block_event", "payload": {{"block_id": "{block}", "name": "program_status_changed", "payload": {{"id": "{id}", "record": {record}}}}}}}}}}}"#
            )
        };
        let state = |r: Option<Object>| {
            r.and_then(|r| r.get("state").and_then(Value::as_str).map(str::to_string))
        };
        assert_eq!(
            state(status_event(
                &event("block:a", "", r#"{"state": "done"}"#),
                &block
            )),
            Some("done".to_string())
        );
        assert_eq!(
            state(status_event(&event("block:a", "", "null"), &block)),
            Some("cleared".to_string())
        );
        assert_eq!(
            status_event(&event("block:a", "child", r#"{"state": "done"}"#), &block),
            None
        );
        assert_eq!(
            status_event(&event("block:b", "", r#"{"state": "done"}"#), &block),
            None
        );
        assert_eq!(status_event("not json", &block), None);
        assert_eq!(status_event("[1]", &block), None);
    }
}
