//! The session-start team status: the live Rex team roster
//! hooks/rex-team-status.sh prints at SessionStart
//! (docs/adr/0052-rex-team-session-start-status-in-rust.md). The `rexlead`
//! binary runs it for the one private argument `--session-start-status`,
//! before the `team` parser, task validation and [`crate::context::Ctx`].
//!
//! Contract of [`run`]:
//!   env   : `REX_TEAM_HOME` (default `~/.rex-team`), `REX_BLOCK` (the caller's
//!           own pane, never listed), `SESSION_START_CHILD_DEADLINE_SEC` (the
//!           budget all `rex` calls share), `REX_TEAM_REX_BIN` (the `rex`
//!           binary, default `rex` on `PATH`).
//!   reads : task records only, as a non-owner: nothing is written, migrated
//!           or locked, and a record of any other version is skipped with a
//!           warning (skills/rex-teamlead/state-schema.md Session-Start Reader).
//!           A symlink, a non-regular file and a record over
//!           [`crate::board::RECORD_MAX_BYTES`] are refused with a warning,
//!           as is a record whose text repeats a key or holds `NaN` or `Infinity`.
//!   stdout: one `{"additionalContext": "Session-start status — rex team: ..."}`
//!           line listing each live worker as `<task>/<role> (<agent>) <state>`,
//!           or nothing. A worker is named only once Rex lists its tab; those
//!           in a session Rex cannot list are counted as unknown. A state Rex
//!           cannot vouch for, including one older than the latest assignment,
//!           is `unknown`. A records directory that exists but cannot be
//!           listed is reported as an unknown state, never as no workers.
//!   stderr: warnings, each `rex-team-status: <message>`; no record body, Rex
//!           output or environment value.
//!   exit  : 0.

use crate::Outcome;
use crate::board::RECORD_MAX_BYTES;
use crate::cli;
use crate::context::Env;
use crate::isotime::Stamp;
use crate::json::{self, Object, ParseError, Text, Value};
use crate::process::{self, Stderr, Timed};
use crate::pytext::str_value;
use crate::regular::{self, Refusal};
use crate::schema::SCHEMA_VERSION;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// The private argument that selects this mode in the `rexlead` binary.
pub const ARGUMENT: &str = "--session-start-status";
/// The states Rex's program status reports; any other is `unknown`.
pub const STATES: [&str; 5] = ["idle", "working", "blocked", "done", "error"];
pub const MARKER: &str = "Session-start status — rex team: ";
/// The budget when the host names none, or one that is not a finite number.
pub const DEFAULT_BUDGET_SEC: f64 = 45.0;
/// Held back from the deadline so the status is printed before the hook is stopped.
pub const MARGIN_SEC: f64 = 5.0;
/// The least budget the `rex` calls get.
pub const MIN_BUDGET_SEC: f64 = 1.0;
/// The most stdout one `rex` call may write before it counts as no answer.
pub const REX_OUTPUT_MAX_BYTES: u64 = 16 * 1024 * 1024;
/// The longest task, role or agent name shown: `[a-z][a-z0-9-]{0,40}`.
const NAME_MAX: usize = 41;
const TERMINAL: &str = "com.superlogical.terminal";
const WARN_PREFIX: &str = "rex-team-status: ";

/// One recorded worker.
struct Row {
    session: Text,
    task: String,
    role: String,
    agent: String,
    block: Text,
    /// The last dispatch's `sent_at`; `None` when the worker has no assignment.
    sent_at: Option<Text>,
}

/// The roster for the environment `env`.
pub fn run(env: &Env) -> Outcome {
    let mut warnings = Vec::new();
    let home = match env.non_empty("REX_TEAM_HOME") {
        Some(home) => PathBuf::from(home),
        None => env.home_dir().join(".rex-team"),
    };
    let line = match recorded(&home, &mut warnings) {
        None => Some(
            "state unknown, the task records could not be listed — check the permissions of the task records directory"
                .to_string(),
        ),
        Some(rows) if rows.is_empty() => None,
        Some(rows) => {
            let rex = Rex {
                binary: env
                    .non_empty("REX_TEAM_REX_BIN")
                    .map_or_else(|| OsString::from("rex"), OsStr::to_os_string),
                deadline: deadline(env.get("SESSION_START_CHILD_DEADLINE_SEC")),
            };
            let own = Text::from_os_bytes(env.get("REX_BLOCK").unwrap_or_default().as_bytes());
            roster(&rows, &rex, &own)
        }
    };
    Outcome {
        code: 0,
        stdout: line.map_or_else(String::new, |line| {
            status_line(&(MARKER.to_string() + &line))
        }),
        stderr: warnings
            .iter()
            .map(|w| format!("{WARN_PREFIX}{w}\n"))
            .collect(),
    }
}

/// `{"additionalContext": "<text>"}` and a newline, as Python's
/// `json.dumps(..., ensure_ascii=False)` writes it: non-ASCII stays literal.
pub fn status_line(text: &str) -> String {
    let mut out = String::from("{\"additionalContext\": \"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push_str("\"}\n");
    out
}

/// The budget every `rex` call shares: the host's deadline less
/// [`MARGIN_SEC`], at least [`MIN_BUDGET_SEC`]; [`DEFAULT_BUDGET_SEC`] stands
/// in for a value that is unset, unparsable, not finite or too large.
fn budget(value: Option<&OsStr>) -> Duration {
    let seconds = value
        .filter(|v| !v.is_empty())
        .and_then(|v| std::str::from_utf8(v.as_bytes()).ok())
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(DEFAULT_BUDGET_SEC);
    Duration::try_from_secs_f64((seconds - MARGIN_SEC).max(MIN_BUDGET_SEC))
        .unwrap_or(Duration::from_secs_f64(DEFAULT_BUDGET_SEC - MARGIN_SEC))
}

/// When the shared budget ends; an instant past the clock's range takes the default budget.
fn deadline(value: Option<&OsStr>) -> Instant {
    let now = Instant::now();
    now.checked_add(budget(value))
        .unwrap_or(now + Duration::from_secs_f64(DEFAULT_BUDGET_SEC - MARGIN_SEC))
}

/// A file name for a warning: printable ASCII kept, every other byte `\xNN`.
fn shown(name: &[u8]) -> String {
    name.iter()
        .map(|&b| {
            if (0x20..0x7f).contains(&b) && b != b'\\' {
                char::from(b).to_string()
            } else {
                format!("\\x{b:02x}")
            }
        })
        .collect()
}

/// `[a-z][a-z0-9-]{0,40}` in full.
fn display_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= NAME_MAX
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// What to do about `<stem>.json`: the `team status` command, followed by
/// `purpose`, when the stem is a task name; never a command built from another name.
fn status_hint(stem: &[u8], purpose: &str) -> String {
    match std::str::from_utf8(stem) {
        Ok(task) if cli::valid_name(OsStr::new(task)) => {
            format!("run `team status --task {task}`{purpose}")
        }
        _ => "its name is no task name, so inspect or remove it by hand".to_string(),
    }
}

/// Every recorded worker under `home`, or `None` when `home` exists and cannot be listed.
fn recorded(home: &Path, warnings: &mut Vec<String>) -> Option<Vec<Row>> {
    let entries = match std::fs::read_dir(home) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(err) => {
            warnings.push(format!(
                "cannot list the task records directory ({}) — check its permissions",
                crate::error::strerror(&err)
            ));
            return None;
        }
    };
    let mut names: Vec<OsString> = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) if entry.file_name().as_bytes().ends_with(b".json") => {
                names.push(entry.file_name());
            }
            Ok(_) => {}
            Err(err) => {
                warnings.push(format!(
                    "cannot list the task records directory ({}) — check its permissions",
                    crate::error::strerror(&err)
                ));
                return None;
            }
        }
    }
    names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    let mut rows = Vec::new();
    for name in names {
        read_record(&home.join(&name), name.as_bytes(), &mut rows, warnings);
    }
    Some(rows)
}

/// A record's place in the Python reader's error classes.
type Shape<T> = Result<T, &'static str>;

fn key<'a>(object: &'a Object, name: &str) -> Shape<&'a Value> {
    object.get(name).ok_or("KeyError")
}

/// Python `value[name]` on a value that must be a dict.
fn item<'a>(value: &'a Value, name: &str) -> Shape<&'a Value> {
    key(value.as_object().ok_or("TypeError")?, name)
}

/// Python truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => i.as_i64() != Some(0),
        Value::Float(f) => *f != 0.0,
        Value::Str(t) => !t.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Reads one record's workers into `rows`; a worker read before a failure stays.
fn read_record(path: &Path, name: &[u8], rows: &mut Vec<Row>, warnings: &mut Vec<String>) {
    let show = shown(name);
    let stem = &name[..name.len() - ".json".len()];
    let data = match regular::read(path, RECORD_MAX_BYTES) {
        Ok(data) => data,
        Err(refusal) => {
            let why = match refusal {
                Refusal::Missing => "it disappeared while it was read".to_string(),
                Refusal::Symlink => "a symbolic link, never followed".to_string(),
                Refusal::NotRegular => "not a regular file".to_string(),
                Refusal::TooLarge => format!("larger than {RECORD_MAX_BYTES} bytes"),
                Refusal::Open(err) | Refusal::Read(err) => crate::error::strerror(&err),
            };
            warnings.push(format!(
                "could not read {show} ({why}) — {}",
                status_hint(stem, "")
            ));
            return;
        }
    };
    // A repeated key or NaN/Infinity is refused as the owner refuses it (state-schema.md Contract).
    let record = match std::str::from_utf8(&data) {
        Err(_) => Err("UnicodeDecodeError"),
        Ok(text) => json::loads(text, json::Options { strict: true }).map_err(|err| match err {
            ParseError::Duplicate(_) | ParseError::Constant(_) => "ValueError",
            _ => "JSONDecodeError",
        }),
    };
    let failed = record.and_then(|record| workers(&record, stem, &show, rows, warnings));
    if let Err(class) = failed {
        warnings.push(format!(
            "could not read {show} ({class}) — {}",
            status_hint(stem, "")
        ));
    }
}

/// The current record's workers, appended in role order.
fn workers(
    record: &Value,
    stem: &[u8],
    show: &str,
    rows: &mut Vec<Row>,
    warnings: &mut Vec<String>,
) -> Shape<()> {
    let version = item(record, "schema_version")?;
    let current = match version {
        Value::Int(i) => i.as_i64() == Some(SCHEMA_VERSION),
        Value::Float(f) => *f == SCHEMA_VERSION as f64,
        _ => false,
    };
    if !current {
        let older = matches!(version, Value::Int(i) if i.cmp_value(&json::Int::from_i64(SCHEMA_VERSION)) == Ordering::Less);
        warnings.push(if older {
            format!(
                "{show} is an older record — {}",
                status_hint(stem, " to migrate it")
            )
        } else {
            format!("{show} has an unknown schema_version — update coding-policy to list it")
        });
        return Ok(());
    }
    let record = record.as_object().ok_or("TypeError")?;
    let workers = key(record, "workers")?
        .as_object()
        .ok_or("AttributeError")?;
    let mut roles: Vec<(&Text, &Value)> = workers.iter().collect();
    roles.sort_by_key(|(role, _)| role.code_points());
    let task = std::str::from_utf8(stem).ok().filter(|t| display_name(t));
    for (role, worker) in roles {
        let dispatches = item(worker, "dispatches")?;
        let sent_at = if truthy(dispatches) {
            let last = match dispatches {
                Value::Array(list) => list.last().ok_or("IndexError")?,
                Value::Object(_) => return Err("KeyError"),
                _ => return Err("TypeError"),
            };
            Some(str_value(item(last, "sent_at")?))
        } else {
            None
        };
        let agent = str_value(item(worker, "agent")?);
        let names = (
            task,
            role.as_str().filter(|r| display_name(r)),
            agent.as_str().filter(|a| display_name(a)),
        );
        let (Some(task), Some(role), Some(agent)) = names else {
            warnings.push(format!(
                "{show} names a task, role or agent that does not match [a-z][a-z0-9-]{{0,40}} — skipped; correct that name in the record, or remove the record if it is stale"
            ));
            continue;
        };
        rows.push(Row {
            session: str_value(key(record, "session")?),
            task: task.to_string(),
            role: role.to_string(),
            agent: agent.to_string(),
            block: str_value(item(worker, "block")?),
            sent_at,
        });
    }
    Ok(())
}

/// `rex` with one deadline shared by every call.
struct Rex {
    binary: OsString,
    deadline: Instant,
}

impl Rex {
    /// The call's parsed output, or `None` when Rex gave no usable answer in time.
    /// No call starts once the budget is spent.
    fn json(&self, args: &[&str]) -> Option<Value> {
        let left = self.deadline.checked_duration_since(Instant::now())?;
        if left.is_zero() {
            return None;
        }
        let mut command = Command::new(&self.binary);
        command.args(args);
        match process::run_capped(&mut command, left, Stderr::Discard, REX_OUTPUT_MAX_BYTES) {
            Ok(Timed::Done { status, stdout, .. }) if status.success() => {
                let text = std::str::from_utf8(&stdout).ok()?;
                json::loads(text, json::Options { strict: false }).ok()
            }
            _ => None,
        }
    }
}

/// The `field` of each item of `value[key]`; `None` unless that is a list of objects holding it.
fn listed(value: Option<Value>, key: &str, field: &str) -> Option<HashSet<Text>> {
    let value = value?;
    value
        .as_object()?
        .get(key)?
        .as_array()?
        .iter()
        .map(|item| item.as_object()?.get(field).map(str_value))
        .collect()
}

/// The root program status, `unknown` unless it is current for the latest assignment.
fn state_of(value: Option<Value>, sent_at: Option<&Text>) -> &'static str {
    let known = || -> Option<&'static str> {
        let value = value?;
        let records = value.as_object()?.get("records")?.as_array()?;
        let mut root = None;
        for record in records {
            let record = record.as_object()?;
            if !record.get("id").is_some_and(truthy) {
                root = Some(record);
                break;
            }
        }
        let root = root?;
        let state = str_value(root.get("state")?);
        let state = STATES.into_iter().find(|s| state == **s)?;
        if let Some(sent_at) = sent_at {
            let updated = Stamp::parse(str_value(root.get("updated_at")?).as_str()?)?;
            let sent = Stamp::parse(sent_at.as_str()?)?;
            if updated.compare(&sent).ok()? == Ordering::Less {
                return None;
            }
        }
        Some(state)
    };
    known().unwrap_or("unknown")
}

/// A block id safe to place in the `program_status` Lua call.
fn safe_block(block: &Text) -> Option<&str> {
    block.as_str().filter(|b| {
        !b.is_empty()
            && b.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b':' || c == b'-')
    })
}

fn roster(rows: &[Row], rex: &Rex, own_block: &Text) -> Option<String> {
    let Some(sessions) = listed(rex.json(&["ls", "--json"]), "sessions", "session_id") else {
        return Some(format!(
            "state unknown, `rex ls` gave no answer ({} recorded workers)",
            rows.len()
        ));
    };
    let mut blocks: HashMap<&Text, Option<HashSet<Text>>> = HashMap::new();
    let mut live = Vec::new();
    let mut unverified = 0;
    for row in rows {
        if !sessions.contains(&row.session) || row.block == *own_block {
            continue;
        }
        let session = row.session.to_lossy();
        let present = blocks.entry(&row.session).or_insert_with(|| {
            listed(
                rex.json(&[
                    "do",
                    "-s",
                    &session,
                    "-e",
                    "return rex.session.list_blocks{}",
                ]),
                "blocks",
                "block_id",
            )
        });
        let Some(present) = present else {
            // A record alone never names a live worker.
            unverified += 1;
            continue;
        };
        if !present.contains(&row.block) {
            continue;
        }
        let state = match safe_block(&row.block) {
            Some(block) => {
                let script = format!(
                    "return rex.block.call('{TERMINAL}', 'program_status', {{block_id = '{block}'}})"
                );
                state_of(
                    rex.json(&["do", "-s", &session, "-e", &script]),
                    row.sent_at.as_ref(),
                )
            }
            None => "unknown",
        };
        live.push(format!("{}/{} ({}) {state}", row.task, row.role, row.agent));
    }
    if unverified > 0 {
        live.push(format!(
            "{unverified} recorded worker(s) unknown, Rex did not list their tabs"
        ));
    }
    (!live.is_empty()).then(|| live.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Option<Value> {
        Some(json::loads(text, json::Options { strict: false }).expect("json"))
    }

    #[test]
    fn the_status_line_keeps_non_ascii_literal_and_escapes_json_specials() {
        assert_eq!(
            status_line("a — \"b\"\\\n\u{1}"),
            "{\"additionalContext\": \"a — \\\"b\\\"\\\\\\n\\u0001\"}\n"
        );
    }

    #[test]
    fn an_equal_instant_is_current_and_an_earlier_one_is_unknown() {
        let sent = Text::from("2026-01-01T11:30:00+00:00");
        let at = |updated: &str| {
            state_of(
                j(&format!(
                    r#"{{"records":[{{"id":"child","state":"done"}},{{"state":"working","updated_at":"{updated}"}}]}}"#
                )),
                Some(&sent),
            )
        };
        assert_eq!(at("2026-01-01T06:30:00-05:00"), "working");
        assert_eq!(at("2026-01-01T11:29:59+00:00"), "unknown");
        assert_eq!(at("2026-01-01T11:30:00"), "unknown", "naive against aware");
        assert_eq!(at("not a time"), "unknown");
    }

    #[test]
    fn without_an_assignment_no_update_time_is_needed() {
        assert_eq!(
            state_of(j(r#"{"records":[{"state":"idle"}]}"#), None),
            "idle"
        );
        assert_eq!(
            state_of(j(r#"{"records":[{"state":"asleep"}]}"#), None),
            "unknown"
        );
        assert_eq!(
            state_of(j(r#"{"records":["x",{"state":"idle"}]}"#), None),
            "unknown"
        );
        assert_eq!(state_of(j(r#"{"records":[]}"#), None), "unknown");
        assert_eq!(state_of(None, None), "unknown");
    }

    #[test]
    fn only_a_list_of_objects_holding_the_field_is_an_answer() {
        let ids = listed(
            j(r#"{"sessions":[{"session_id":"a"},{"session_id":7}]}"#),
            "sessions",
            "session_id",
        );
        assert_eq!(ids, Some(HashSet::from([Text::from("a"), Text::from("7")])));
        assert_eq!(
            listed(j(r#"{"sessions":[]}"#), "sessions", "session_id"),
            Some(HashSet::new())
        );
        for bad in [
            r#"{"sessions":{}}"#,
            r#"{"sessions":[1]}"#,
            r#"{"sessions":[{}]}"#,
            "[]",
        ] {
            assert_eq!(listed(j(bad), "sessions", "session_id"), None, "{bad}");
        }
    }

    #[test]
    fn a_block_id_outside_the_allowlist_never_reaches_lua() {
        assert_eq!(safe_block(&Text::from("block:01a-b")), Some("block:01a-b"));
        for bad in ["", "b'); os.exit() --", "block 1", "blöck"] {
            assert_eq!(safe_block(&Text::from(bad)), None, "{bad}");
        }
    }

    #[test]
    fn names_are_lowercase_letters_digits_and_hyphens_up_to_41() {
        assert!(display_name("a"));
        assert!(display_name(&format!("a{}", "-".repeat(40))));
        assert!(!display_name(&format!("a{}", "-".repeat(41))));
        for bad in ["", "1a", "A", "a_b", "a b", "a\n"] {
            assert!(!display_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_file_name_is_shown_as_printable_ascii() {
        assert_eq!(shown(b"ok-1.json"), "ok-1.json");
        assert_eq!(shown("a\n\\é".as_bytes()), "a\\x0a\\x5c\\xc3\\xa9");
    }

    #[test]
    fn a_hint_names_a_command_only_for_a_task_name() {
        assert_eq!(
            status_hint(b"alpha", " to migrate it"),
            "run `team status --task alpha` to migrate it"
        );
        // A record saved before `up` refused the `lead-` prefix is still a task `status` reads.
        assert_eq!(
            status_hint(b"lead-x", " to migrate it"),
            "run `team status --task lead-x` to migrate it"
        );
        assert_eq!(
            status_hint(b"x;rm -rf ~", " to migrate it"),
            "its name is no task name, so inspect or remove it by hand"
        );
    }

    #[test]
    fn the_budget_is_the_host_deadline_less_the_margin_and_never_below_the_minimum() {
        let of = |value: Option<&str>| budget(value.map(OsStr::new)).as_secs_f64();
        assert_eq!(of(Some("20")), 15.0);
        assert_eq!(of(Some(" 20.5 ")), 15.5);
        assert_eq!(of(Some("2")), 1.0);
        assert_eq!(of(Some("-9")), 1.0);
        for fallback in [
            None,
            Some(""),
            Some("soon"),
            Some("inf"),
            Some("nan"),
            Some("1e300"),
        ] {
            assert_eq!(of(fallback), 40.0, "{fallback:?}");
        }
    }
}
