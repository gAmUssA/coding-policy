//! The `board` command: `rexlead/board.py`, a read-only per-project snapshot
//! of every Rex team task (state-schema.md Board, references/board.md).
//!
//! Reads every regular `<home>/*.json` record of the current version, each
//! project's `<main checkout>/.rex-team/board.json`, and `git worktree list`
//! of each record's repo. Writes nothing: it never migrates, locks, creates
//! or caches anything. One bad record or settings file degrades its own row
//! or project and never fails the board. Agent usage is one bounded
//! `openusage` run per board (`crate::usage`); a failing one reads as unknown.
//!
//! Known divergence from Python: a file name that is not UTF-8 is shown
//! with U+FFFD where Python shows `\udcXX`.

use crate::cli::Invocation;
use crate::commands::Entry;
use crate::commands::session::spawn::AGENTS;
use crate::context::Ctx;
use crate::error::Failure;
use crate::isotime::Stamp;
use crate::json::{self, Object, Text, Value};
use crate::object;
use crate::process;
use crate::pytext;
use crate::records::os_path;
use crate::regular::{self, Refusal};
use crate::schema::{self, SCHEMA_VERSION};
use crate::usage::Reader;
use icu_properties::props::GeneralCategory;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const COMMANDS: &[Entry] = &[Entry {
    name: "board",
    run: board_command,
}];

pub const BOARD_SCHEMA_VERSION: i64 = 1;
pub const SETTINGS_SCHEMA_VERSION: i64 = 1;
/// A record file larger than this is not read.
pub const RECORD_MAX_BYTES: u64 = 16 * 1024 * 1024;
/// A settings file larger than this is not read.
pub const SETTINGS_MAX_BYTES: u64 = 64 * 1024;
/// Seconds one `git worktree list` may take before its repository counts as unresolved.
pub const GIT_TIMEOUT_SEC: u64 = 10;
pub const DEFAULT_WIDTH: i64 = 80;
pub const MIN_WIDTH: i64 = 40;
pub const MAX_WIDTH: i64 = 500;
pub const STAGES: [&str; 6] = ["develop", "check", "review", "test", "gate", "needs-human"];
const DEFAULT_LABELS: [&str; 6] = ["Develop", "Check", "Review", "Test", "Gate", "Needs human"];
const MAX_COLUMNS: usize = 6;
const LABEL_MAX: usize = 80;
const UNRESOLVED_NAME: &str = "Unknown project";
/// Variables that make git use another repository than the `-C` path names.
const GIT_REPOSITORY_VARIABLES: [&str; 7] = [
    "GIT_DIR",
    "GIT_COMMON_DIR",
    "GIT_WORK_TREE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
];

/// One record, project or settings file the board cannot use: `board.py` `Unknown`.
#[derive(Clone, Debug, PartialEq)]
pub struct Unknown {
    pub code: &'static str,
    pub message: String,
}

fn unknown(code: &'static str, message: impl Into<String>) -> Unknown {
    Unknown {
        code,
        message: message.into(),
    }
}

/// Why a file was not read: missing, or unusable.
enum ReadFailure {
    Missing,
    Unusable(Unknown),
}

/// `board.py` `read_regular`: a regular file's bytes, never through a symlink, FIFO or device, at most `limit` bytes.
fn read_regular(path: &Path, limit: u64) -> Result<Vec<u8>, ReadFailure> {
    let shown = path.display();
    regular::read(path, limit).map_err(|refusal| match refusal {
        Refusal::Missing => ReadFailure::Missing,
        Refusal::Symlink => ReadFailure::Unusable(unknown(
            "symlink",
            format!(
                "{shown} is a symbolic link, which the board never follows — replace it with a regular file"
            ),
        )),
        Refusal::Open(err) => ReadFailure::Unusable(unknown(
            "unreadable",
            format!(
                "{shown} cannot be opened ({}) — check its permissions",
                crate::error::strerror(&err)
            ),
        )),
        Refusal::NotRegular => ReadFailure::Unusable(unknown(
            "not_regular",
            format!("{shown} is not a regular file — replace it with one"),
        )),
        Refusal::TooLarge => ReadFailure::Unusable(unknown(
            "too_large",
            format!("{shown} is larger than {limit} bytes — the board does not read it"),
        )),
        Refusal::Read(err) => ReadFailure::Unusable(unknown(
            "unreadable",
            format!(
                "{shown} cannot be read ({}) — check its permissions",
                crate::error::strerror(&err)
            ),
        )),
    })
}

/// `board.py` `parse_json(data, path, strict_keys=True)`.
fn parse_json(data: &[u8], path: &str) -> Result<Value, Unknown> {
    let text = std::str::from_utf8(data)
        .map_err(|_| unknown("not_utf8", format!("{path} is not UTF-8 text")))?;
    json::loads(text, json::Options { strict: true }).map_err(|err| {
        unknown(
            "not_json",
            format!("{path} is not valid JSON ({})", err.message()),
        )
    })
}

/// `board.py` `read_record`: `(record, None)` for a current record, else `(hint, problem)`.
fn read_record(path: &Path, task: &str) -> (Option<Value>, Option<Unknown>) {
    let shown = path.display().to_string();
    let data = match read_regular(path, RECORD_MAX_BYTES) {
        Ok(data) => data,
        Err(ReadFailure::Missing) => {
            return (
                None,
                Some(unknown(
                    "record_vanished",
                    format!("{shown} disappeared while the board read it"),
                )),
            );
        }
        Err(ReadFailure::Unusable(problem)) => return (None, Some(problem)),
    };
    let record = match parse_json(&data, &shown) {
        Ok(record) => record,
        Err(problem) => {
            return (
                None,
                Some(unknown(
                    "state_corrupt",
                    format!(
                        "{} — restore it, or remove it and run `team up` again",
                        problem.message
                    ),
                )),
            );
        }
    };
    let Some(object) = record.as_object() else {
        return (
            None,
            Some(unknown(
                "state_corrupt",
                format!(
                    "{shown} is not a JSON object — restore it, or remove it and run `team up` again"
                ),
            )),
        );
    };
    let corrupt = |message: String| Some(unknown("state_corrupt", message));
    let Some(version) = object
        .get("schema_version")
        .and_then(Value::as_int)
        .cloned()
    else {
        return (
            Some(record),
            corrupt(format!(
                "{shown} has no integer schema_version — restore it, or remove it and run `team up` again"
            )),
        );
    };
    if version.gt(SCHEMA_VERSION) {
        let message = format!(
            "{shown} has schema_version {version}, newer than this plugin reads ({SCHEMA_VERSION}) — update coding-policy"
        );
        return (Some(record), Some(unknown("state_newer", message)));
    }
    let small = version.as_i64().unwrap_or(i64::MIN);
    if small < 1 {
        return (
            Some(record),
            corrupt(format!(
                "{shown} has schema_version {version}, which no writer produced — restore it, or remove it and run `team up` again"
            )),
        );
    }
    if small < SCHEMA_VERSION {
        // A non-owner reader never migrates: an older record has no usable prior state until its owner upgrades it.
        let message = format!(
            "{shown} has schema_version {version}, older than the current {SCHEMA_VERSION} — run `team status --task {task}` once so its owner migrates it"
        );
        return (Some(record), Some(unknown("state_older", message)));
    }
    let problem = schema::invalid(object, SCHEMA_VERSION).or_else(|| {
        let recorded = object.get("task");
        (recorded.and_then(Value::as_str) != Some(task)).then(|| {
            format!(
                "it records task {}",
                pytext::repr_value(recorded.unwrap_or(&Value::Null))
            )
        })
    });
    match problem {
        Some(problem) => (
            Some(record),
            corrupt(format!(
                "{shown} is malformed: {problem} — restore it, or remove it and run `team up` again"
            )),
        ),
        None => (Some(record), None),
    }
}

/// `board.py` `run_git`: the stdout of `git -C <repo> <args>`, repository selection stripped from the environment.
fn run_git(repo: &Text, args: &[&str]) -> Result<Vec<u8>, Unknown> {
    git_listing(
        OsStr::new("git"),
        repo,
        args,
        Duration::from_secs(GIT_TIMEOUT_SEC),
    )
}

/// [`run_git`] with `program` as git, bounded by `timeout`: reading the
/// output included, as `subprocess.run(…, timeout=…)` bounds `communicate`.
fn git_listing(
    program: &OsStr,
    repo: &Text,
    args: &[&str],
    timeout: Duration,
) -> Result<Vec<u8>, Unknown> {
    let shown = repo.to_lossy();
    let path = os_path(repo).map_err(|_| {
        unknown(
            "repo_invalid",
            "the repo path holds a character no path can contain",
        )
    })?;
    let mut command = Command::new(program);
    command.arg("-C").arg(&path).args(args);
    for name in GIT_REPOSITORY_VARIABLES {
        command.env_remove(name);
    }
    command
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0");
    // stderr is read and dropped, as capture_output keeps it unread.
    let (status, out) = match process::run(&mut command, timeout) {
        Ok(process::Timed::Done { status, stdout, .. }) => (status, stdout),
        Ok(process::Timed::TimedOut) => {
            return Err(unknown(
                "git_timeout",
                format!(
                    "git did not list the worktrees of {shown} within {} s",
                    timeout.as_secs()
                ),
            ));
        }
        Err(err) => {
            return Err(unknown(
                "git_failed",
                format!("git could not run ({})", crate::error::strerror(&err)),
            ));
        }
    };
    if !status.success() {
        return Err(unknown(
            "git_failed",
            format!(
                "git cannot list the worktrees of {shown} — the path is gone or is not a repository"
            ),
        ));
    }
    Ok(out)
}

/// `board.py` `main_checkout`: the canonical path of the main checkout `repo` belongs to.
fn main_checkout(repo: &Value) -> Result<Text, Unknown> {
    let Some(repo) = repo
        .as_text()
        .filter(|r| r.code_points().first() == Some(&u32::from('/')))
    else {
        return Err(unknown(
            "repo_invalid",
            "the record's repo is not an absolute path",
        ));
    };
    let shown = repo.to_lossy();
    let listing = run_git(repo, &["worktree", "list", "--porcelain", "-z"])?;
    let block = split_once(&listing, b"\0\0").map_or(&listing[..], |(first, _)| first);
    let fields: Vec<&[u8]> = block.split(|&b| b == 0).collect();
    let Some(path) = fields.first().and_then(|f| f.strip_prefix(b"worktree ")) else {
        return Err(unknown(
            "git_failed",
            format!("git listed no main worktree for {shown}"),
        ));
    };
    if fields[1..].contains(&&b"bare"[..]) {
        return Err(unknown(
            "bare_repository",
            format!("{shown} belongs to a bare repository, which has no main checkout"),
        ));
    }
    let path = OsStr::from_bytes(path);
    match fs::canonicalize(path) {
        Ok(resolved) => Ok(Text::from_os_bytes(resolved.as_os_str().as_bytes())),
        Err(_) => Err(unknown(
            "repo_missing",
            format!(
                "the main checkout {} of {shown} is gone",
                Path::new(path).display()
            ),
        )),
    }
}

fn split_once<'a>(haystack: &'a [u8], needle: &[u8]) -> Option<(&'a [u8], &'a [u8])> {
    let at = haystack.windows(needle.len()).position(|w| w == needle)?;
    Some((&haystack[..at], &haystack[at + needle.len()..]))
}

fn column(id: &str, label: &Text, includes: Vec<Value>) -> Value {
    object! { "id" => id, "label" => label.clone(), "includes" => includes }
}

fn unknown_column() -> Value {
    column(
        "unknown",
        &Text::from("Unknown"),
        vec![Value::str("unknown")],
    )
}

/// `board.py` `default_columns`.
fn default_columns() -> Vec<Value> {
    let mut columns: Vec<Value> = STAGES
        .iter()
        .zip(DEFAULT_LABELS)
        .map(|(stage, label)| column(stage, &Text::from(label), vec![Value::str(*stage)]))
        .collect();
    columns.push(unknown_column());
    columns
}

fn settings_state(
    path: Option<&str>,
    status: &str,
    version: Option<json::Int>,
    problem: Option<&Unknown>,
) -> Value {
    object! {
        "path" => path,
        "status" => status,
        "schema_version" => version.map(Value::Int),
        "error" => problem.map(|p| object! { "code" => p.code, "message" => p.message.clone() }),
    }
}

/// `board.py` `label_ok`.
fn label_ok(label: &Value) -> bool {
    let Some(text) = label.as_text() else {
        return false;
    };
    let points = text.code_points();
    let stripped_same = points.first().is_none_or(|&c| !pytext::is_space(c))
        && points.last().is_none_or(|&c| !pytext::is_space(c));
    (1..=LABEL_MAX).contains(&points.len())
        && stripped_same
        && !points.iter().any(|&c| {
            matches!(
                pytext::category(c),
                GeneralCategory::Control
                    | GeneralCategory::Format
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
                    | GeneralCategory::Surrogate
            )
        })
}

/// `board.py` `validate_settings`: the columns of a version-1 settings object.
fn validate_settings(settings: &Value) -> Result<Vec<Value>, Unknown> {
    let invalid = |message: String| unknown("settings_invalid", message);
    let Some(settings) = settings.as_object() else {
        return Err(invalid("the file is not a JSON object".to_string()));
    };
    let Some(version) = settings.get("schema_version").and_then(Value::as_int) else {
        return Err(invalid(format!(
            "schema_version is missing or not an integer — set it to {SETTINGS_SCHEMA_VERSION}"
        )));
    };
    if version.gt(SETTINGS_SCHEMA_VERSION) {
        return Err(unknown(
            "settings_newer",
            format!(
                "schema_version {version} is newer than this plugin reads ({SETTINGS_SCHEMA_VERSION}) — update coding-policy or set it to {SETTINGS_SCHEMA_VERSION}"
            ),
        ));
    }
    if version.as_i64() != Some(SETTINGS_SCHEMA_VERSION) {
        return Err(invalid(format!(
            "schema_version {version} was never documented — set it to {SETTINGS_SCHEMA_VERSION}"
        )));
    }
    if !settings.has_exactly(&["schema_version", "stages"]) {
        let mut extra: Vec<&Text> = settings
            .keys()
            .filter(|k| **k != *"schema_version" && **k != *"stages")
            .collect();
        extra.sort_by_key(|k| k.code_points());
        return Err(invalid(match extra.first() {
            Some(first) => format!("unknown field {}", first.to_lossy()),
            None => "field stages is missing".to_string(),
        }));
    }
    let stages = settings
        .get("stages")
        .and_then(Value::as_array)
        .filter(|s| (1..=MAX_COLUMNS).contains(&s.len()));
    let Some(stages) = stages else {
        return Err(invalid(format!(
            "stages is not a list of 1 to {MAX_COLUMNS} columns"
        )));
    };
    let mut columns = Vec::new();
    let mut ids: Vec<&str> = Vec::new();
    let mut covered: Vec<&str> = Vec::new();
    for (position, entry) in stages.iter().enumerate() {
        let position = position + 1;
        let Some(entry) = entry
            .as_object()
            .filter(|c| c.has_exactly(&["id", "label", "includes"]))
        else {
            return Err(invalid(format!(
                "column {position} is not exactly {{id, label, includes}}"
            )));
        };
        let id = entry
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| schema::valid_name(id) && *id != "unknown");
        let Some(id) = id else {
            return Err(invalid(format!(
                "column {position} id is not [a-z][a-z0-9-]{{0,30}} other than `unknown`"
            )));
        };
        if ids.contains(&id) {
            return Err(invalid(format!("column id {id} repeats")));
        }
        let label = entry.get("label").unwrap_or(&Value::Null);
        if !label_ok(label) {
            return Err(invalid(format!(
                "column {id} label is not 1 to {LABEL_MAX} printable characters without control, format or separator characters"
            )));
        }
        let includes = entry.get("includes").and_then(Value::as_array);
        let names: Option<Vec<&str>> = includes.and_then(|list| {
            list.iter()
                .map(|s| s.as_str().filter(|s| STAGES.contains(s)))
                .collect()
        });
        let Some(names) = names
            .filter(|n| !n.is_empty() && n.iter().enumerate().all(|(i, s)| !n[..i].contains(s)))
        else {
            return Err(invalid(format!(
                "column {id} includes is not a non-empty list of distinct stages from {}",
                STAGES.join(", ")
            )));
        };
        ids.push(id);
        covered.extend(&names);
        let label = label.as_text().cloned().unwrap_or_else(|| Text::from(""));
        columns.push(column(
            id,
            &label,
            names.iter().map(|s| Value::str(*s)).collect(),
        ));
    }
    let missing: Vec<&str> = STAGES
        .iter()
        .copied()
        .filter(|s| !covered.contains(s))
        .collect();
    let mut unique = covered.clone();
    unique.sort_unstable();
    unique.dedup();
    if !missing.is_empty() || unique.len() != covered.len() {
        let mut twice: Vec<&str> = covered
            .iter()
            .copied()
            .filter(|s| covered.iter().filter(|c| *c == s).count() > 1)
            .collect();
        twice.sort_unstable();
        twice.dedup();
        return Err(invalid(format!(
            "every stage must appear in exactly one column: {}",
            if missing.is_empty() {
                format!("repeated {}", twice.join(", "))
            } else {
                format!("missing {}", missing.join(", "))
            }
        )));
    }
    Ok(columns)
}

/// `board.py` `load_settings`: the operator's `.rex-team/board.json` or the defaults, never a partial file.
fn load_settings(checkout: &Text) -> (Vec<Value>, Value) {
    let root = os_path(checkout).unwrap_or_default();
    let directory = root.join(".rex-team");
    let path = directory.join("board.json");
    let shown = path.display().to_string();
    let shown_dir = directory.display().to_string();
    let defaults = |status: &str, problem: Option<Unknown>| {
        (
            default_columns(),
            settings_state(Some(&shown), status, None, problem.as_ref()),
        )
    };
    match fs::symlink_metadata(&directory) {
        Err(err) if err.kind() == io::ErrorKind::NotFound => return defaults("default", None),
        Err(err) => {
            return defaults(
                "invalid",
                Some(unknown(
                    "unreadable",
                    format!(
                        "{shown_dir} cannot be read ({})",
                        crate::error::strerror(&err)
                    ),
                )),
            );
        }
        Ok(info) if info.file_type().is_symlink() => {
            return defaults(
                "invalid",
                Some(unknown(
                    "symlink",
                    format!(
                        "{shown_dir} is a symbolic link, which the board never follows — make it a directory"
                    ),
                )),
            );
        }
        Ok(info) if !info.is_dir() => {
            return defaults(
                "invalid",
                Some(unknown(
                    "not_regular",
                    format!("{shown_dir} is not a directory"),
                )),
            );
        }
        Ok(_) => {}
    }
    let data = match read_regular(&path, SETTINGS_MAX_BYTES) {
        Ok(data) => data,
        Err(ReadFailure::Missing) => return defaults("default", None),
        Err(ReadFailure::Unusable(problem)) => return defaults("invalid", Some(problem)),
    };
    let settings = match parse_json(&data, &shown) {
        Ok(settings) => settings,
        Err(problem) => return defaults("invalid", Some(problem)),
    };
    let version = settings
        .as_object()
        .and_then(|s| s.get("schema_version"))
        .and_then(Value::as_int)
        .cloned();
    match validate_settings(&settings) {
        Ok(mut columns) => {
            columns.push(unknown_column());
            (
                columns,
                settings_state(Some(&shown), "loaded", version, None),
            )
        }
        Err(problem) => {
            let problem = unknown(problem.code, format!("{shown}: {}", problem.message));
            (
                default_columns(),
                settings_state(Some(&shown), "invalid", version, Some(&problem)),
            )
        }
    }
}

fn utc(text: Option<&Value>) -> Stamp {
    // Every stamp derive reads was validated as an aware UTC timestamp.
    text.and_then(Value::as_str)
        .and_then(Stamp::parse)
        .unwrap_or(Stamp::from_unix_micros(0))
}

fn iso(stamp: Stamp) -> String {
    stamp.to_utc().unwrap_or(stamp).isoformat()
}

fn role_matches(role: &str, family: &str) -> bool {
    match role.strip_prefix(family) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// `board.py` `latest_verdict`.
fn latest_verdict<'a>(ledger: &'a [Value], family: &str, candidate: &Value) -> Option<&'a Object> {
    ledger.iter().filter_map(Value::as_object).rfind(|e| {
        e.get("event").and_then(Value::as_str) == Some("verdict")
            && e.get("role")
                .and_then(Value::as_str)
                .is_some_and(|r| role_matches(r, family))
            && e.get("candidate") == Some(candidate)
    })
}

struct Derived {
    stage: &'static str,
    stage_at: Option<String>,
    reason: String,
    signals: [(&'static str, Value); 4],
}

/// `board.py` `derive`: stage, its time, why, and the check and verdict signals, from recorded activity only.
fn derive(record: &Object) -> Derived {
    let workers = crate::records::workers(record);
    let writers: Vec<(&Text, &Object)> = workers
        .iter()
        .filter_map(|(role, w)| Some((role, w.as_object()?)))
        .filter(|(_, w)| crate::records::is_writer(w))
        .collect();
    let ledger = crate::records::list(record, "ledger");
    let mut signals = [
        ("check", Value::Null),
        ("check_candidate", Value::Null),
        ("review", Value::Null),
        ("test", Value::Null),
    ];
    let (mut review, mut test) = (None, None);
    if let [(_, writer)] = writers[..]
        && let Some(check) = writer.get("check").and_then(Value::as_object)
    {
        let candidate = check.get("candidate").unwrap_or(&Value::Null);
        review = latest_verdict(ledger, "review", candidate);
        test = latest_verdict(ledger, "test", candidate);
        let verdict = |e: Option<&Object>| {
            e.and_then(|e| e.get("verdict"))
                .cloned()
                .unwrap_or(Value::Null)
        };
        signals = [
            (
                "check",
                check.get("verdict").cloned().unwrap_or(Value::Null),
            ),
            ("check_candidate", candidate.clone()),
            ("review", verdict(review)),
            ("test", verdict(test)),
        ];
    }
    let open: Vec<&Object> = crate::records::list(record, "attention")
        .iter()
        .filter_map(Value::as_object)
        .filter(|e| e.get("resolved_at").is_some_and(Value::is_null))
        .collect();
    if !open.is_empty() {
        let latest = open.iter().map(|e| utc(e.get("opened_at"))).reduce(|a, b| {
            if b.compare(&a) == Ok(std::cmp::Ordering::Greater) {
                b
            } else {
                a
            }
        });
        let mut kinds: Vec<&str> = open
            .iter()
            .filter_map(|e| e.get("kind").and_then(Value::as_str))
            .collect();
        kinds.sort_unstable();
        kinds.dedup();
        return Derived {
            stage: "needs-human",
            stage_at: latest.map(iso),
            reason: format!("{} open obligation(s): {}", open.len(), kinds.join(", ")),
            signals,
        };
    }
    if workers.is_empty() {
        return Derived {
            stage: "unknown",
            stage_at: None,
            reason: "no workers are recorded: the round is closed or has not spawned anyone"
                .to_string(),
            signals,
        };
    }
    if let [(role, writer)] = writers[..] {
        let check = writer.get("check").and_then(Value::as_object);
        let last = crate::records::dispatches(writer)
            .last()
            .and_then(Value::as_object);
        let says = |e: Option<&Object>, v: &str| {
            e.and_then(|e| e.get("verdict")).and_then(Value::as_str) == Some(v)
        };
        if let (Some(check), Some(review), Some(test), Some(last)) = (check, review, test, last)
            && says(Some(check), "pass")
            && says(Some(review), "approve")
            && says(Some(test), "pass")
            && utc(last.get("sent_at")).compare(&utc(check.get("checked_at")))
                != Ok(std::cmp::Ordering::Greater)
        {
            let mut evidence = vec![
                utc(check.get("checked_at")),
                utc(review.get("at")),
                utc(test.get("at")),
            ];
            let candidate = check.get("candidate").unwrap_or(&Value::Null);
            for family in ["architect", "design"] {
                let verdict = latest_verdict(ledger, family, candidate);
                if let Some(entry) = verdict {
                    let at = utc(entry.get("at"));
                    if !says(verdict, "approve") {
                        let adviser = text_of(entry.get("role")).to_lossy();
                        return Derived {
                            stage: "review",
                            stage_at: Some(iso(at)),
                            reason: format!("{adviser} requested changes on the checked candidate"),
                            signals,
                        };
                    }
                    evidence.push(at);
                } else if workers.keys().any(|r| role_matches(&r.to_lossy(), family)) {
                    return Derived {
                        stage: "review",
                        stage_at: Some(iso(utc(check.get("checked_at")))),
                        reason: format!("waiting for {family} approval on the checked candidate"),
                        signals,
                    };
                }
            }
            let earliest = evidence.iter().copied().reduce(|a, b| {
                if b.compare(&a) == Ok(std::cmp::Ordering::Less) {
                    b
                } else {
                    a
                }
            });
            let newest = evidence.iter().copied().reduce(|a, b| {
                if b.compare(&a) == Ok(std::cmp::Ordering::Greater) {
                    b
                } else {
                    a
                }
            });
            // A ledger `at` is the first time of a run of identical entries, never later than the fact: this errs toward no gate.
            if earliest.is_some_and(|e| {
                utc(last.get("sent_at")).compare(&e) != Ok(std::cmp::Ordering::Greater)
            }) {
                return Derived {
                    stage: "gate",
                    stage_at: newest.map(iso),
                    reason: format!(
                        "{} passed its checks, review approved and tests passed on its candidate",
                        role.to_lossy()
                    ),
                    signals,
                };
            }
        }
    }
    let mut roles: Vec<(&Text, &Object)> = workers
        .iter()
        .filter_map(|(r, w)| Some((r, w.as_object()?)))
        .collect();
    roles.sort_by_key(|(r, _)| r.code_points());
    let mut observations: Vec<(Stamp, &'static str, String)> = Vec::new();
    for (role, worker) in roles {
        let Some(last) = crate::records::dispatches(worker).last() else {
            continue;
        };
        let name = role.to_lossy();
        let sent = utc(last.as_object().and_then(|d| d.get("sent_at")));
        if crate::records::is_writer(worker) {
            observations.push((sent, "develop", format!("{name} was assigned")));
            if let Some(check) = worker.get("check").and_then(Value::as_object) {
                let at = utc(check.get("checked_at"));
                if at.compare(&sent) != Ok(std::cmp::Ordering::Less) {
                    let verdict = check
                        .get("verdict")
                        .map(pytext::str_value)
                        .unwrap_or_else(|| Text::from("None"));
                    observations.push((
                        at,
                        "check",
                        format!("{name}'s check recorded {}", verdict.to_lossy()),
                    ));
                }
            }
        } else if role_matches(&name, "review") {
            observations.push((sent, "review", format!("{name} was assigned")));
        } else if role_matches(&name, "test") {
            observations.push((sent, "test", format!("{name} was assigned")));
        } else {
            observations.push((
                sent,
                "unknown",
                format!("{name} was assigned, and its mode is not recorded"),
            ));
        }
    }
    let Some(newest) = observations.iter().map(|(m, _, _)| *m).reduce(|a, b| {
        if b.compare(&a) == Ok(std::cmp::Ordering::Greater) {
            b
        } else {
            a
        }
    }) else {
        return Derived {
            stage: "unknown",
            stage_at: None,
            reason: "workers are spawned but none has an assignment".to_string(),
            signals,
        };
    };
    let latest: Vec<&(Stamp, &'static str, String)> = observations
        .iter()
        .filter(|(m, _, _)| m.same_instant(&newest))
        .collect();
    let whys = latest
        .iter()
        .map(|(_, _, why)| why.as_str())
        .collect::<Vec<_>>()
        .join("; ");
    let mut stages: Vec<&str> = latest.iter().map(|(_, stage, _)| *stage).collect();
    stages.sort_unstable();
    stages.dedup();
    if stages.len() > 1 {
        return Derived {
            stage: "unknown",
            stage_at: Some(iso(newest)),
            reason: format!("activities tie at the same time: {whys}"),
            signals,
        };
    }
    Derived {
        stage: latest[0].1,
        stage_at: Some(iso(newest)),
        reason: format!("latest recorded activity: {whys}"),
        signals,
    }
}

/// `board.py` `task_row`.
fn task_row(task: &str, record: Option<&Value>, problem: Option<&Unknown>) -> Object {
    let mut row = Object::from_pairs([
        ("task", Value::str(task)),
        ("title", Value::Null),
        ("record_schema_version", Value::Null),
        ("session", Value::Null),
        ("stage", Value::str("unknown")),
        ("column", Value::str("unknown")),
        ("stage_at", Value::Null),
        ("reason", Value::str("")),
        ("open_attention", Value::Null),
        ("check", Value::Null),
        ("check_candidate", Value::Null),
        ("review", Value::Null),
        ("test", Value::Null),
        ("error", Value::Null),
    ]);
    if let Some(problem) = problem {
        if let Some(version) = record
            .and_then(Value::as_object)
            .and_then(|r| r.get("schema_version"))
            .and_then(Value::as_int)
        {
            row.insert("record_schema_version", Value::Int(version.clone()));
        }
        row.insert(
            "reason",
            Value::str(format!("the record cannot be read: {}", problem.code)),
        );
        row.insert(
            "error",
            object! { "code" => problem.code, "message" => problem.message.clone() },
        );
        return row;
    }
    let Some(record) = record.and_then(Value::as_object) else {
        return row;
    };
    let derived = derive(record);
    for (name, value) in derived.signals {
        row.insert(name, value);
    }
    row.insert(
        "record_schema_version",
        record.get("schema_version").cloned().unwrap_or(Value::Null),
    );
    row.insert(
        "session",
        record.get("session").cloned().unwrap_or(Value::Null),
    );
    row.insert("stage", Value::str(derived.stage));
    row.insert("stage_at", Value::from(derived.stage_at));
    row.insert("reason", Value::str(derived.reason));
    row.insert(
        "open_attention",
        Value::from(crate::records::open_attention(record)),
    );
    let title = match record.get("title") {
        Some(Value::Str(text)) => Value::Str(text.clone()),
        _ => Value::Null,
    };
    row.insert("round", crate::round_view::snapshot(record));
    row.insert("title", title);
    row
}

/// Why the board as a whole failed: `board.py` `BoardError`.
fn board_error(code: &str, message: String) -> Failure {
    Failure::team(code, message)
}

/// Python `os.path.join(home, name)`.
fn join(home: &OsStr, name: &OsStr) -> PathBuf {
    let mut bytes = home.as_bytes().to_vec();
    if !bytes.is_empty() && !bytes.ends_with(b"/") {
        bytes.push(b'/');
    }
    bytes.extend_from_slice(name.as_bytes());
    PathBuf::from(OsStr::from_bytes(&bytes))
}

/// `board.py` `list_records`: sorted `(task, path)` of the direct `*.json` children of `home`.
fn list_records(home: &OsStr) -> Result<Vec<(String, PathBuf)>, Failure> {
    let entries = match fs::read_dir(home) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => {
            return Err(board_error(
                "board_unreadable",
                format!(
                    "cannot list REX_TEAM_HOME {} ({}) — check that it is a readable directory",
                    Path::new(home).display(),
                    crate::error::strerror(&err)
                ),
            ));
        }
    };
    let mut names: Vec<OsString> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|err| {
            board_error(
                "board_unreadable",
                format!(
                    "cannot list REX_TEAM_HOME {} ({}) — check that it is a readable directory",
                    Path::new(home).display(),
                    crate::error::strerror(&err)
                ),
            )
        })?;
        if entry.file_name().as_bytes().ends_with(b".json") {
            names.push(entry.file_name());
        }
    }
    names.sort();
    Ok(names
        .into_iter()
        .map(|name| {
            let bytes = name.as_bytes();
            let task = String::from_utf8_lossy(&bytes[..bytes.len() - ".json".len()]).into_owned();
            (task, join(home, &name))
        })
        .collect())
}

/// `board.py` `collect`: the board object for every record under `home`, or only `project` plus the unresolved bucket.
pub fn collect(home: &OsStr, now: Stamp, project: Option<&OsStr>) -> Result<Value, Failure> {
    let selected = match project {
        None => None,
        Some(project) => {
            let target = absolute(project);
            let directory = if target.is_file() {
                target.parent().map(Path::to_path_buf).unwrap_or(target)
            } else {
                target
            };
            let repo = Value::Str(Text::from_os_bytes(directory.as_os_str().as_bytes()));
            match main_checkout(&repo) {
                Ok(checkout) => Some(checkout),
                Err(problem) => {
                    return Err(board_error(
                        "project_unresolved",
                        format!(
                            "--project {} does not resolve to a main checkout: {} — pass a path inside a git checkout",
                            Path::new(project).display(),
                            problem.message
                        ),
                    ));
                }
            }
        }
    };
    let mut resolved: Vec<(Text, Option<Text>)> = Vec::new();
    let mut groups: Vec<(Option<Text>, Vec<Object>)> = Vec::new();
    for (task, path) in list_records(home)? {
        let (record, problem) = if schema::valid_name(&task) {
            read_record(&path, &task)
        } else {
            let message = format!(
                "{} is not named <task>.json with a task id [a-z][a-z0-9-]{{0,30}}",
                path.display()
            );
            (None, Some(unknown("name_invalid", message)))
        };
        let repo = record
            .as_ref()
            .and_then(Value::as_object)
            .and_then(|r| r.get("repo"))
            .and_then(Value::as_text)
            .cloned();
        let key = match &repo {
            Some(repo) => match resolved.iter().find(|(r, _)| r == repo) {
                Some((_, key)) => key.clone(),
                None => {
                    let key = main_checkout(&Value::Str(repo.clone())).ok();
                    resolved.push((repo.clone(), key.clone()));
                    key
                }
            },
            None => None,
        };
        let row = task_row(&task, record.as_ref(), problem.as_ref());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, rows)) => rows.push(row),
            None => groups.push((key, vec![row])),
        }
    }
    if let Some(selected) = &selected {
        groups.retain(|(k, _)| k.is_none() || k.as_ref() == Some(selected));
        if !groups.iter().any(|(k, _)| k.as_ref() == Some(selected)) {
            groups.push((Some(selected.clone()), Vec::new()));
        }
    }
    groups.sort_by(|(a, _), (b, _)| match (a, b) {
        (Some(a), Some(b)) => a.code_points().cmp(&b.code_points()),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    let mut projects = Vec::new();
    for (key, mut tasks) in groups {
        let (columns, settings) = match &key {
            None => (
                default_columns(),
                settings_state(None, "unavailable", None, None),
            ),
            Some(key) => load_settings(key),
        };
        let placed = |stage: &Value| -> Value {
            columns
                .iter()
                .filter_map(Value::as_object)
                .find(|c| {
                    c.get("includes")
                        .and_then(Value::as_array)
                        .is_some_and(|i| i.contains(stage))
                })
                .and_then(|c| c.get("id").cloned())
                .unwrap_or_else(|| Value::str("unknown"))
        };
        tasks.sort_by_key(|row| {
            row.get("task")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        });
        for row in &mut tasks {
            let column = placed(row.get("stage").unwrap_or(&Value::Null));
            row.insert("column", column);
        }
        let name = match &key {
            Some(key) => Value::str(basename(key)),
            None => Value::str(UNRESOLVED_NAME),
        };
        projects.push(object! {
            "repo" => key.map(Value::Str),
            "name" => name,
            "settings" => settings,
            "columns" => columns,
            "tasks" => tasks.into_iter().map(Value::Object).collect::<Vec<_>>(),
        });
    }
    Ok(object! {
        "schema_version" => BOARD_SCHEMA_VERSION,
        "generated_at" => iso(now),
        "projects" => projects,
    })
}

/// Python `os.path.basename(path)`.
fn basename(path: &Text) -> Text {
    let points = path.code_points();
    let start = points
        .iter()
        .rposition(|&c| c == u32::from('/'))
        .map_or(0, |i| i + 1);
    let rest: Vec<u16> = points[start..]
        .iter()
        .flat_map(|&c| match char::from_u32(c) {
            Some(ch) => {
                let mut buf = [0u16; 2];
                ch.encode_utf16(&mut buf).to_vec()
            }
            None => vec![c as u16],
        })
        .collect();
    Text::from_units(rest)
}

/// Python `Path(p).absolute()`: relative to the working directory, without resolving links or `..`.
fn absolute(path: &OsStr) -> PathBuf {
    let normalized = crate::store::python_path(path);
    if normalized.is_absolute() {
        return normalized;
    }
    match std::env::current_dir() {
        Ok(cwd) if normalized.as_os_str() == "." => cwd,
        Ok(cwd) => cwd.join(normalized),
        Err(_) => normalized,
    }
}

/// `board.py` `visible`: every character that could steer a terminal shown as a visible escape; backslash doubles.
pub fn visible(text: &Text) -> String {
    let mut out = String::new();
    for c in text.code_points() {
        let escape = c < 0x20
            || (0x7F..=0x9F).contains(&c)
            || matches!(
                pytext::category(c),
                GeneralCategory::Format
                    | GeneralCategory::LineSeparator
                    | GeneralCategory::ParagraphSeparator
                    | GeneralCategory::Surrogate
                    | GeneralCategory::PrivateUse
                    | GeneralCategory::Unassigned
            );
        if c == u32::from('\\') {
            out.push_str("\\\\");
        } else if escape {
            out.push_str(&if c < 0x100 {
                format!("\\x{c:02x}")
            } else if c < 0x10000 {
                format!("\\u{c:04x}")
            } else {
                format!("\\U{c:08x}")
            });
        } else {
            out.push(char::from_u32(c).unwrap_or('\u{fffd}'));
        }
    }
    out
}

fn cell_width(c: char) -> usize {
    let code = u32::from(c);
    if pytext::combining(code) != 0 {
        0
    } else if pytext::wide(code) {
        2
    } else {
        1
    }
}

/// `board.py` `cells`: terminal cells `text` takes.
pub fn cells(text: &str) -> usize {
    text.chars().map(cell_width).sum()
}

/// `board.py` `chop`: the longest prefix of `text` that fits `width` cells, and the rest.
fn chop(text: &str, width: usize) -> (&str, &str) {
    let mut used = 0;
    for (index, c) in text.char_indices() {
        used += cell_width(c);
        if used > width {
            return (&text[..index], &text[index..]);
        }
    }
    (text, "")
}

fn wrap(text: &Text, width: usize, indent: &str) -> Vec<String> {
    wrap_visible(&visible(text), width, indent)
}

fn wrap_str(text: &str, width: usize, indent: &str) -> Vec<String> {
    wrap(&Text::from(text), width, indent)
}

/// `board.py` `_wrap`: `text` wrapped at spaces to `width` cells; a word longer than a line is split.
fn wrap_visible(text: &str, width: usize, indent: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut lead = String::new();
    for word in text.split(' ') {
        if word.is_empty() {
            continue;
        }
        let mut word = word.to_string();
        loop {
            let room = width.saturating_sub(cells(&lead));
            let candidate = if current.is_empty() {
                word.clone()
            } else {
                format!("{current} {word}")
            };
            if cells(&candidate) <= room {
                current = candidate;
                break;
            }
            if !current.is_empty() {
                lines.push(format!("{lead}{current}"));
                current.clear();
                lead = indent.to_string();
                continue;
            }
            let (head, rest) = chop(&word, room);
            // A character wider than the whole room still takes a line of its own.
            let (head, rest) = if head.is_empty() {
                let first = word.chars().next().map_or(0, char::len_utf8);
                (&word[..first], &word[first..])
            } else {
                (head, rest)
            };
            lines.push(format!("{lead}{head}"));
            lead = indent.to_string();
            word = rest.to_string();
            if word.is_empty() {
                break;
            }
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(format!("{lead}{current}"));
    }
    lines
}

/// `board.py` `pair`: `left` and `right` on one line when both fit, `right` flush right.
fn pair(left: &Text, right: &str, width: usize) -> Vec<String> {
    let (left, right) = (visible(left), visible(&Text::from(right)));
    if right.is_empty() {
        return wrap_visible(&left, width, "  ");
    }
    let used = cells(&left) + cells(&right);
    if width > used {
        return vec![format!("{left}{}{right}", " ".repeat(width - used))];
    }
    let mut lines = wrap_visible(&left, width, "  ");
    lines.extend(wrap_visible(&right, width, "  "));
    lines
}

fn text_of(value: Option<&Value>) -> Text {
    value
        .map(pytext::str_value)
        .unwrap_or_else(|| Text::from("None"))
}

fn or_dash(value: Option<&Value>) -> String {
    match value {
        Some(v) if v.truthy() => pytext::str_value(v).to_lossy(),
        _ => "-".to_string(),
    }
}

fn glyph(stage: &str) -> &'static str {
    match stage {
        "needs-human" => "[!]",
        "gate" => "[o]",
        "unknown" => "[?]",
        _ => "[*]",
    }
}

/// `board.py` `render_task`.
fn render_task(row: &Object, width: usize, combined: bool) -> Vec<String> {
    let error = row.get("error").and_then(Value::as_object);
    let stage = row
        .get("stage")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let task = text_of(row.get("task"));
    let mark = if error.is_some() { "[x]" } else { glyph(stage) };
    let at = row
        .get("stage_at")
        .and_then(Value::as_str)
        .and_then(Stamp::parse)
        .map_or_else(String::new, |s| s.short());
    let mut lines = pair(
        &pytext::concat(&[&Text::from(format!("{mark} ")), &task]),
        &at,
        width,
    );
    let mut facts = Vec::new();
    if combined {
        facts.push(format!("stage:{stage}"));
    }
    if stage == "needs-human" {
        facts.push(format!(
            "attn:{}",
            text_of(row.get("open_attention")).to_lossy()
        ));
    }
    facts.push(format!("chk:{}", or_dash(row.get("check"))));
    facts.push(format!("rev:{}", or_dash(row.get("review"))));
    facts.push(format!("test:{}", or_dash(row.get("test"))));
    let detail_width = width.saturating_sub(4);
    let mut detail = if error.is_some() {
        Vec::new()
    } else {
        wrap_str(&facts.join(" "), detail_width, "")
    };
    if matches!(stage, "unknown" | "needs-human") {
        detail.extend(wrap(&text_of(row.get("reason")), detail_width, "  "));
    }
    if let Some(error) = error {
        detail.extend(wrap(&text_of(error.get("message")), detail_width, "  "));
    }
    lines.extend(detail.into_iter().map(|line| format!("    {line}")));
    lines
}

/// `board.py` `render_project`.
fn render_project(project: &Object, generated_at: &Stamp, width: usize) -> Vec<String> {
    let name = text_of(project.get("name"));
    let mut lines = pair(
        &pytext::concat(&[&Text::from("BOARD "), &name]),
        &generated_at.long(),
        width,
    );
    if let Some(repo) = project.get("repo").and_then(Value::as_text) {
        lines.extend(wrap(repo, width, "  "));
    }
    let settings = project.get("settings").and_then(Value::as_object);
    let status = settings
        .and_then(|s| s.get("status"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if status == "invalid" {
        let message = settings
            .and_then(|s| s.get("error"))
            .and_then(Value::as_object)
            .map(|e| text_of(e.get("message")))
            .unwrap_or_else(|| Text::from("None"));
        let line = pytext::concat(&[
            &Text::from("[x] SETTINGS INVALID, defaults shown: "),
            &message,
        ]);
        lines.extend(wrap(&line, width, "    "));
    } else {
        lines.extend(wrap_str(&format!("settings: {status}"), width, "  "));
    }
    lines.extend(wrap_str(
        "from recorded activity, not live state",
        width,
        "",
    ));
    let tasks: Vec<&Object> = project
        .get("tasks")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |t| {
            t.iter().filter_map(Value::as_object).collect()
        });
    let human: Vec<String> = tasks
        .iter()
        .filter(|r| r.get("stage").and_then(Value::as_str) == Some("needs-human"))
        .map(|r| text_of(r.get("task")).to_lossy())
        .collect();
    if !human.is_empty() {
        lines.extend(wrap_str(
            &format!("! {} need(s) a human: {}", human.len(), human.join(", ")),
            width,
            "  ",
        ));
    }
    lines.push("=".repeat(width));
    let mut empty = Vec::new();
    for column in project
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
    {
        let id = column.get("id");
        let rows: Vec<&&Object> = tasks.iter().filter(|r| r.get("column") == id).collect();
        let label = text_of(column.get("label"));
        if rows.is_empty() {
            empty.push(label.to_lossy());
            continue;
        }
        let upper = label.to_lossy().to_uppercase();
        lines.extend(wrap_str(&format!("{upper} ({})", rows.len()), width, "  "));
        let combined = column
            .get("includes")
            .and_then(Value::as_array)
            .is_some_and(|i| i.len() > 1);
        for row in rows {
            lines.extend(render_task(row, width, combined));
        }
        lines.push("-".repeat(width));
    }
    if tasks.is_empty() {
        lines.extend(wrap_str("No task records for this project.", width, ""));
    }
    if !empty.is_empty() {
        lines.extend(wrap_str(
            &format!("Empty: {}", empty.join(", ")),
            width,
            "  ",
        ));
    }
    lines
}

/// The usage section: one line per agent kind, live now, never from a record.
fn render_usage(board: &Object, width: usize) -> Vec<String> {
    let mut lines = wrap_str("USAGE now, from openusage", width, "");
    for (kind, usage) in board
        .get("usage")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(Object::iter)
    {
        let kind = visible(kind);
        let field = |name: &str| usage.as_object().and_then(|u| u.get(name));
        let text = |name: &str| field(name).and_then(Value::as_str);
        let percent = field("used_percent")
            .and_then(Value::as_int)
            .and_then(json::Int::as_i64);
        let line = match (text("state"), percent, text("window")) {
            (Some("known"), Some(percent), Some(window)) => {
                let resets = text("resets_at")
                    .and_then(Stamp::parse)
                    .map(|s| format!(" {}", s.short()));
                format!(
                    "{kind:<7} {percent:>3}% {}{}",
                    visible(&Text::from(window)),
                    resets.as_deref().unwrap_or("")
                )
            }
            (Some("not_applicable"), _, _) => format!("{kind:<7} not applicable"),
            _ => match text("reason") {
                Some(reason) => format!("{kind:<7} unknown ({})", visible(&Text::from(reason))),
                None => format!("{kind:<7} unknown"),
            },
        };
        // Wrapping joins words with one space: a line that fits keeps its column padding.
        if cells(&line) <= width {
            lines.push(line);
        } else {
            lines.extend(wrap_str(&line, width, "  "));
        }
    }
    lines
}

/// `board.py` `render`: the board as plain fixed-width text, no line wider
/// than `width` cells, then the usage section.
pub fn render(board: &Object, width: usize) -> String {
    let usage = render_usage(board, width).join("\n");
    format!("{}\n\n{usage}", render_records(board, width))
}

fn render_records(board: &Object, width: usize) -> String {
    let generated = board
        .get("generated_at")
        .and_then(Value::as_str)
        .and_then(Stamp::parse)
        .unwrap_or(Stamp::from_unix_micros(0));
    let projects: Vec<&Object> = board
        .get("projects")
        .and_then(Value::as_array)
        .map_or(Vec::new(), |p| {
            p.iter().filter_map(Value::as_object).collect()
        });
    if projects.is_empty() {
        let mut lines = pair(&Text::from("BOARD"), &generated.long(), width);
        lines.extend(wrap_str("No Rex team task records found.", width, ""));
        return lines.join("\n");
    }
    projects
        .iter()
        .map(|p| render_project(p, &generated, width).join("\n"))
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// `team.py` `board`: the board for `home`, no task, no Rex and no lock;
/// `usage` holds every agent kind's usage, read through `usage`.
pub fn board(
    home: &OsStr,
    project: Option<&OsStr>,
    width: i64,
    now: Stamp,
    usage: &mut Reader<'_>,
) -> Result<Value, Failure> {
    if !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
        return Err(Failure::Usage(format!(
            "--width must be {MIN_WIDTH} to {MAX_WIDTH} cells — pass the pane's width, at least {MIN_WIDTH}"
        )));
    }
    let mut result = collect(home, now, project)?;
    let usage = Object::from_pairs(
        AGENTS
            .iter()
            .map(|kind| (*kind, usage.usage(kind).to_value())),
    );
    if let Value::Object(o) = &mut result {
        o.insert("usage", Value::Object(usage));
    }
    let markdown = render(result.as_object().unwrap_or(&Object::new()), width as usize);
    if let Value::Object(o) = &mut result {
        o.insert("markdown", Value::str(markdown));
    }
    Ok(result)
}

fn board_command(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let width = match invocation.value("--width") {
        Some(crate::cli::Value::Int(width)) => width.saturating(),
        _ => DEFAULT_WIDTH,
    };
    let mut usage = Reader::new(ctx.openusage_bin.as_deref(), ctx.now());
    let result = board(
        &ctx.board_home,
        invocation.text("--project"),
        width,
        ctx.now(),
        &mut usage,
    );
    if let Some(problem) = usage.problem() {
        ctx.warn(problem);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The git budget under test, and the upper bound on the listing: four times the budget plus fixed slack.
    const GIT_BUDGET: Duration = Duration::from_millis(300);
    const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 300 + 8_000);

    #[test]
    fn a_git_whose_descendant_holds_stdout_is_a_timeout_never_a_hang() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("rexlead-board-{}-descendant", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch");
        let pid = dir.join("sleep.pid");
        let git = dir.join("git");
        fs::write(
            &git,
            format!(
                "#!/bin/sh\nsleep 30 & echo $! > '{}'\nexit 0\n",
                pid.display()
            ),
        )
        .expect("fake git");
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).expect("chmod");
        let started = std::time::Instant::now();
        let listed = git_listing(
            git.as_os_str(),
            &Text::from(dir.to_string_lossy().as_ref()),
            &["worktree", "list"],
            GIT_BUDGET,
        );
        let elapsed = started.elapsed();
        let sleeper: i32 = fs::read_to_string(&pid)
            .expect("pid")
            .trim()
            .parse()
            .expect("a pid");
        // SAFETY: kill has no memory preconditions; the target is this test's own background sleep.
        unsafe { libc::kill(sleeper, libc::SIGKILL) };
        fs::remove_dir_all(&dir).expect("clean");
        assert_eq!(listed.map_err(|u| u.code), Err("git_timeout"));
        assert!(elapsed < ELAPSED_BOUND, "{elapsed:?}");
    }

    #[test]
    fn visible_escapes_what_could_steer_a_terminal() {
        // board.visible("a\\b\x1b[31m\u200b\u2028é")
        assert_eq!(
            visible(&Text::from("a\\b\u{1b}[31m\u{200b}\u{2028}é")),
            "a\\\\b\\x1b[31m\\u200b\\u2028é"
        );
    }

    #[test]
    fn wide_and_combining_characters_count_as_python_counts_them() {
        // board.cells("aア́") == 3
        assert_eq!(cells("aア\u{301}"), 3);
    }

    #[test]
    fn wrap_splits_at_spaces_and_breaks_long_words() {
        // board._wrap("aaa bbb cccccccccc", 5, "  ")
        assert_eq!(
            wrap_visible("aaa bbb cccccccccc", 5, "  "),
            ["aaa", "  bbb", "  ccc", "  ccc", "  ccc", "  c"]
        );
    }
}
