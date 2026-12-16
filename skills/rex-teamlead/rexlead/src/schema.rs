//! The task record's contract (skills/rex-teamlead/state-schema.md): the
//! constants `team.py` declares and `invalid`, its validator, with the same
//! checks in the same order and the same first-violation messages.

use crate::isotime::Stamp;
use crate::json::{Object, Text, Value};
use crate::pytext;

pub const SCHEMA_VERSION: i64 = 16;
/// Fix rounds after the first developer dispatch before `assign` refuses another.
pub const FIX_ALLOWANCE: i64 = 2;
pub const CHECK_VERDICTS: [&str; 3] = ["pass", "fail", "invalid"];
/// The judge's remedy ladder, in the order a task may descend it.
pub const LADDER: [&str; 3] = ["continue", "restructure", "stop"];
pub const BOUND_CEILING: i64 = 5;
pub const MAX_DIAGNOSES: usize = 5;
pub const ATTENTION_KINDS: [&str; 6] = [
    "blocked",
    "error",
    "stall",
    "fix_exhausted",
    "delivery_unconfirmed",
    "stopped",
];
/// The most characters a resolution or a stowed note may carry.
pub const RESOLUTION_MAX: usize = 500;
pub const STOW_MAX_BYTES: usize = 20000;
pub const LEAD_MARKER_VERSION: i64 = 1;
pub const RETRO_SCHEMA_VERSION: i64 = 1;
/// Seconds after the last retrospective before the next one is due while work exists.
pub const RETRO_INTERVAL_SEC: i64 = 86400;
pub const RETRO_COVERS: [&str; 5] = ["ledger", "diagnoses", "attention", "stows", "workers"];
/// The schema_version that first admits an agent kind; the original three are absent.
pub const AGENT_SINCE: [(&str, i64); 3] = [("pi", 10), ("copilot", 11), ("agy", 12)];
/// The schema_version that first admits `ask-first` for an agent kind.
pub const ASK_FIRST_SINCE: [(&str, i64); 3] = [("claude", 13), ("grok", 15), ("codex", 15)];
/// Worker `launch_mode` at schema 13. `legacy` is a mode this plugin did not record.
pub const LAUNCH_ALLOW_ALL: &str = "allow-all";
pub const LAUNCH_ASK_FIRST: &str = "ask-first";
pub const LAUNCH_LEGACY: &str = "legacy";
pub const LAUNCH_MODES: [&str; 3] = [LAUNCH_ALLOW_ALL, LAUNCH_ASK_FIRST, LAUNCH_LEGACY];
/// The most characters a round title may carry after trimming.
pub const TITLE_MAX: usize = 80;
pub const TITLE_USAGE: &str =
    "title must be one line of 1 to 80 characters after trimming, with no control characters";

/// The type a ledger field holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FieldKind {
    Str,
    Bool,
}

/// The round evidence a ledger entry records, by event, with the fields each carries besides `event` and `at`.
pub const LEDGER_EVENTS: [(&str, &[(&str, FieldKind)]); 4] = [
    (
        "authority",
        &[
            ("repo", FieldKind::Str),
            ("viewer_login", FieldKind::Str),
            ("owner_login", FieldKind::Str),
            ("authorized", FieldKind::Bool),
        ],
    ),
    (
        "check",
        &[
            ("role", FieldKind::Str),
            ("candidate", FieldKind::Str),
            ("verdict", FieldKind::Str),
        ],
    ),
    (
        "package",
        &[("candidate", FieldKind::Str), ("package", FieldKind::Str)],
    ),
    (
        "verdict",
        &[
            ("role", FieldKind::Str),
            ("candidate", FieldKind::Str),
            ("verdict", FieldKind::Str),
            ("report", FieldKind::Str),
        ],
    ),
];
/// The fields that name what a ledger fact is about.
pub const LEDGER_SUBJECTS: [(&str, &[&str]); 4] = [
    ("authority", &["repo"]),
    ("check", &["role", "candidate"]),
    ("package", &["candidate"]),
    ("verdict", &["role", "candidate"]),
];
/// Each agent's reasoning-effort levels, lowest first.
pub const EFFORT_LEVELS: [(&str, &[&str]); 6] = [
    ("claude", &["low", "medium", "high", "xhigh", "max"]),
    ("codex", &["minimal", "low", "medium", "high", "xhigh"]),
    ("grok", &["low", "medium", "high"]),
    ("agy", &["low", "medium", "high", "xhigh", "max"]),
    (
        "copilot",
        &["none", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
    (
        "pi",
        &["off", "minimal", "low", "medium", "high", "xhigh", "max"],
    ),
];

pub fn effort_levels(agent: &str) -> &'static [&'static str] {
    EFFORT_LEVELS
        .iter()
        .find(|(name, _)| *name == agent)
        .map_or(&[], |(_, levels)| levels)
}

/// The fields a ledger event carries besides `event` and `at`.
pub fn ledger_shape(event: &str) -> Option<&'static [(&'static str, FieldKind)]> {
    LEDGER_EVENTS
        .iter()
        .find(|(name, _)| *name == event)
        .map(|(_, shape)| *shape)
}

/// `team.py` NAME, `[a-z][a-z0-9-]{0,30}`, the whole text.
pub fn valid_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    (1..=31).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[1..]
            .iter()
            .all(|&b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The prefix of the lead-marker lock names: a task id starting with it would share their `<name>.lock`.
pub const LEAD_LOCK_PREFIX: &str = "lead-";

/// `<letter>[0-9]+`, the whole text: ATTENTION_ID, STOW_ID and RETRO_ID.
pub fn numbered_id(text: &Text, letter: char) -> bool {
    text.as_str().is_some_and(|s| {
        s.strip_prefix(letter)
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// `team.py` LEAD_MARKER, `[A-Za-z0-9][A-Za-z0-9._-]*`, the whole text.
pub fn valid_marker_name(text: &str) -> bool {
    let bytes = text.as_bytes();
    !bytes.is_empty()
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// `team.py` `utc_stamp` for a value: a string holding an ISO-8601 UTC timestamp.
pub fn utc_stamp(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(Stamp::is_utc_text)
}

/// `team.py` `model_ok`: `<provider>/<id>`, an optional `:<thinking>` suffix aside.
pub fn model_ok(agent: &str, model: &Text) -> bool {
    let points = model.code_points();
    let colon = points.iter().rposition(|&c| c == u32::from(':'));
    let target: &[u32] = match colon {
        Some(at) if at > 0 => {
            let level: String = points[at + 1..]
                .iter()
                .filter_map(|&c| char::from_u32(c))
                .collect();
            let exact = level.chars().count() == points.len() - at - 1;
            if exact && effort_levels(agent).contains(&level.as_str()) {
                &points[..at]
            } else {
                &points
            }
        }
        _ => &points,
    };
    let Some(slash) = target.iter().position(|&c| c == u32::from('/')) else {
        return false;
    };
    slash > 0 && slash + 1 < target.len() && target.iter().all(|&c| !pytext::is_space(c))
}

fn is_str(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Str(_)))
}

fn forbidden_in_title(c: char) -> bool {
    c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')
}

fn title_chars_ok(text: &str) -> bool {
    let n = text.chars().count();
    (1..=TITLE_MAX).contains(&n) && !text.chars().any(forbidden_in_title)
}

/// The trimmed title, or `None` when it is empty, too long, a control, or not UTF-8.
pub fn normalize_title(raw: &Text) -> Option<Text> {
    let trimmed = pytext::strip(raw.as_str()?);
    if !title_chars_ok(trimmed) {
        return None;
    }
    Some(Text::from(trimmed))
}

fn stored_title_ok(text: &Text) -> bool {
    let Some(s) = text.as_str() else {
        return false;
    };
    s == pytext::strip(s) && title_chars_ok(s)
}

fn title_problem(record: &Object, version: i64) -> Option<String> {
    if record.contains_key("title") && version < 14 {
        return Some("field title predates schema_version 14".to_string());
    }
    if version >= 14 {
        match record.get("title") {
            Some(Value::Null) => {}
            Some(Value::Str(text)) if stored_title_ok(text) => {}
            _ => {
                return Some(
                    "field title is neither null nor one line of 1 to 80 characters with no control characters"
                        .to_string(),
                );
            }
        }
    }
    None
}

fn display(text: &Text) -> String {
    text.to_lossy()
}

/// `team.py` `invalid(record, version)`: the first contract violation, or None.
pub fn invalid(record: &Object, version: i64) -> Option<String> {
    for field in ["task", "repo", "base", "session"] {
        if !is_str(record.get(field)) {
            return Some(format!("field {field} is missing or not a str"));
        }
    }
    if !matches!(record.get("workers"), Some(Value::Object(_))) {
        return Some("field workers is missing or not a dict".to_string());
    }
    if version < 16 && record.contains_key("prior_fixes") {
        return Some("field prior_fixes predates schema_version 16".to_string());
    }
    if version >= 16
        && !record.get("prior_fixes").is_some_and(|v| {
            v.is_null() || v.as_int().and_then(|i| i.as_i64()).is_some_and(|n| n >= 0)
        })
    {
        return Some("field prior_fixes must be null or a nonnegative integer".to_string());
    }
    if let Some(legacy) = record.get("legacy_fixes")
        && (version < 16
            || !legacy.as_int().and_then(|n| n.as_i64()).is_some_and(|n| {
                n > 0 && n <= crate::records::task_fixes(record).unwrap_or(0) - FIX_ALLOWANCE
            }))
    {
        return Some("legacy_fixes must cover only spent repairs from a pre-16 record".to_string());
    }
    for (field, minimum) in [("attention", 6), ("stows", 6)] {
        if record.contains_key(field) && version < minimum {
            return Some(format!("field {field} predates schema_version {minimum}"));
        }
        if version >= minimum && !record.contains_key(field) {
            return Some(format!("field {field} is missing"));
        }
    }
    let empty = Vec::new();
    let mut lists = [&empty, &empty];
    for (slot, field) in lists.iter_mut().zip(["attention", "stows"]) {
        match record.get(field) {
            None => {}
            Some(Value::Array(items)) => *slot = items,
            Some(_) => return Some(format!("field {field} is not a list")),
        }
    }
    let [attention, stows] = lists;
    let mut seen: Vec<&Text> = Vec::new();
    for entry in attention {
        if !attention_ok(entry, &seen) {
            return Some("an attention entry is not {id, kind, role, detail, opened_at, resolved_at, resolution} in the documented shape".to_string());
        }
        if let Some(Value::Str(id)) = entry.as_object().and_then(|e| e.get("id")) {
            seen.push(id);
        }
    }
    let mut seen: Vec<&Text> = Vec::new();
    for entry in stows {
        let ok = entry.as_object().is_some_and(|e| {
            e.has_exactly(&["id", "path", "sha256", "at"])
                && e.get("id")
                    .and_then(Value::as_text)
                    .is_some_and(|id| numbered_id(id, 's') && !seen.contains(&id))
                && is_str(e.get("path"))
                && is_str(e.get("sha256"))
                && utc_stamp(e.get("at"))
        });
        if !ok {
            return Some(
                "a stow is not {id, path, sha256, at} in the documented shape".to_string(),
            );
        }
        if let Some(Value::Str(id)) = entry.as_object().and_then(|e| e.get("id")) {
            seen.push(id);
        }
    }
    if record.contains_key("retros") && version < 8 {
        return Some("field retros predates schema_version 8".to_string());
    }
    if version >= 8 && !record.contains_key("retros") {
        return Some("field retros is missing".to_string());
    }
    let retros = match record.get("retros") {
        None => &empty,
        Some(Value::Array(items)) => items,
        Some(_) => return Some("field retros is not a list".to_string()),
    };
    let mut seen: Vec<&Text> = Vec::new();
    for entry in retros {
        let ok = entry.as_object().is_some_and(|e| {
            e.has_exactly(&["id", "path", "sha256", "at", "covers"])
                && e.get("id")
                    .and_then(Value::as_text)
                    .is_some_and(|id| numbered_id(id, 'r') && !seen.contains(&id))
                && is_str(e.get("path"))
                && is_str(e.get("sha256"))
                && utc_stamp(e.get("at"))
                && e.get("covers")
                    .and_then(Value::as_object)
                    .is_some_and(|covers| {
                        covers.has_exactly(&RETRO_COVERS)
                            && covers
                                .iter()
                                .all(|(_, v)| v.as_int().is_some_and(|i| !i.is_negative()))
                    })
        });
        if !ok {
            return Some(
                "a retrospective is not {id, path, sha256, at, covers} in the documented shape"
                    .to_string(),
            );
        }
        if let Some(Value::Str(id)) = entry.as_object().and_then(|e| e.get("id")) {
            seen.push(id);
        }
    }
    if record.contains_key("lead_session") && version < 7 {
        return Some("field lead_session predates schema_version 7".to_string());
    }
    if version >= 7 {
        match record.get("lead_session") {
            None => return Some("field lead_session is missing".to_string()),
            Some(Value::Null) => {}
            Some(Value::Str(s)) if !s.is_empty() => {}
            Some(_) => {
                return Some(
                    "field lead_session is neither null nor a non-empty string".to_string(),
                );
            }
        }
    }
    if record.contains_key("ledger") && version < 5 {
        return Some("field ledger predates schema_version 5".to_string());
    }
    if version >= 5 && !record.contains_key("ledger") {
        return Some("field ledger is missing".to_string());
    }
    let ledger = match record.get("ledger") {
        None => &empty,
        Some(Value::Array(items)) => items,
        Some(_) => return Some("field ledger is not a list".to_string()),
    };
    for entry in ledger {
        if !ledger_entry_ok(entry) {
            return Some(
                "a ledger entry is not {event, at, and exactly the fields its event names}"
                    .to_string(),
            );
        }
    }
    if let Some(problem) = diagnoses_problem(record, version, &empty) {
        return Some(problem);
    }
    if let Some(problem) = title_problem(record, version) {
        return Some(problem);
    }
    let Some(Value::Object(workers)) = record.get("workers") else {
        return None;
    };
    for (role, worker) in workers.iter() {
        if let Some(problem) = worker_problem(&display(role), worker, version) {
            return Some(problem);
        }
    }
    None
}

fn attention_ok(entry: &Value, seen: &[&Text]) -> bool {
    let Some(e) = entry.as_object() else {
        return false;
    };
    if !e.has_exactly(&[
        "id",
        "kind",
        "role",
        "detail",
        "opened_at",
        "resolved_at",
        "resolution",
    ]) {
        return false;
    }
    let id_ok = e
        .get("id")
        .and_then(Value::as_text)
        .is_some_and(|id| numbered_id(id, 'a') && !seen.contains(&id));
    let kind_ok = e
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|k| ATTENTION_KINDS.contains(&k));
    let resolved = e.get("resolved_at").unwrap_or(&Value::Null);
    let resolution = e.get("resolution").unwrap_or(&Value::Null);
    let closed_ok = resolved.is_null()
        || (utc_stamp(Some(resolved))
            && resolution
                .as_text()
                .is_some_and(|r| pytext::has_non_space(r) && r.len() <= RESOLUTION_MAX));
    id_ok
        && kind_ok
        && is_str(e.get("role"))
        && is_str(e.get("detail"))
        && utc_stamp(e.get("opened_at"))
        && resolved.is_null() == resolution.is_null()
        && closed_ok
}

/// One ledger entry in the documented shape.
pub fn ledger_entry_ok(entry: &Value) -> bool {
    let Some(e) = entry.as_object() else {
        return false;
    };
    let Some(shape) = e
        .get("event")
        .and_then(Value::as_str)
        .and_then(ledger_shape)
    else {
        return false;
    };
    let mut keys = vec!["event", "at"];
    keys.extend(shape.iter().map(|(name, _)| *name));
    e.has_exactly(&keys)
        && utc_stamp(e.get("at"))
        && shape.iter().all(|(name, kind)| {
            matches!(
                (kind, e.get(name)),
                (FieldKind::Str, Some(Value::Str(_))) | (FieldKind::Bool, Some(Value::Bool(_)))
            )
        })
}

fn ladder_index(remedy: &str) -> usize {
    LADDER.iter().position(|r| *r == remedy).unwrap_or(0)
}

fn diagnoses_problem(record: &Object, version: i64, empty: &Vec<Value>) -> Option<String> {
    if record.contains_key("diagnoses") && version < 4 {
        return Some("field diagnoses predates schema_version 4".to_string());
    }
    if version >= 4 && !record.contains_key("diagnoses") {
        return Some("field diagnoses is missing".to_string());
    }
    let diagnoses = match record.get("diagnoses") {
        None => empty,
        Some(Value::Array(items)) => items,
        Some(_) => return Some("field diagnoses is not a list".to_string()),
    };
    let fields = [
        "judge",
        "nonce",
        "remedy",
        "candidate",
        "assessment",
        "report",
        "report_sha256",
        "recorded_at",
    ];
    for entry in diagnoses {
        let ok = entry.as_object().is_some_and(|e| {
            let remedy = e.get("remedy").and_then(Value::as_str);
            let bound = e.get("bound");
            fields.iter().all(|f| is_str(e.get(f)))
                && remedy.is_some_and(|r| LADDER.contains(&r))
                && utc_stamp(e.get("recorded_at"))
                && bound.is_some() != (remedy == Some("stop"))
                && bound.is_none_or(|b| b.as_int().is_some_and(|i| i.within(1, BOUND_CEILING)))
        });
        if !ok {
            return Some("a diagnosis is not {judge, nonce, remedy, candidate, assessment, report, report_sha256, recorded_at, bound for a non-stop remedy only}".to_string());
        }
    }
    if diagnoses.len() > MAX_DIAGNOSES {
        return Some(format!("more than {MAX_DIAGNOSES} diagnoses"));
    }
    let remedies: Vec<&str> = diagnoses
        .iter()
        .filter_map(|d| d.as_object()?.get("remedy")?.as_str())
        .collect();
    let mut nonces: Vec<&Text> = diagnoses
        .iter()
        .filter_map(|d| d.as_object()?.get("nonce")?.as_text())
        .collect();
    nonces.sort_by_key(|t| pytext::units(t));
    nonces.dedup();
    if nonces.len() != diagnoses.len() {
        return Some("two diagnoses share a nonce".to_string());
    }
    for (position, remedy) in remedies.iter().enumerate() {
        if position > 0 && remedies[position - 1] == "stop" {
            return Some("a diagnosis follows a `stop` remedy".to_string());
        }
        if position > 0 && ladder_index(remedy) < ladder_index(remedies[position - 1]) {
            return Some("the diagnoses run the remedy ladder backwards".to_string());
        }
        if position > 1 && *remedy == remedies[position - 1] && *remedy == remedies[position - 2] {
            return Some("a rung is repeated more than once".to_string());
        }
    }
    None
}

fn worker_problem(role: &str, worker: &Value, version: i64) -> Option<String> {
    let Some(w) = worker.as_object() else {
        return Some(format!("worker {role} is not an object"));
    };
    for field in ["agent", "window", "block", "worktree", "commit"] {
        if !is_str(w.get(field)) {
            return Some(format!(
                "worker {role} field {field} is missing or not a str"
            ));
        }
    }
    let Some(Value::Array(dispatches)) = w.get("dispatches") else {
        return Some(format!(
            "worker {role} field dispatches is missing or not a list"
        ));
    };
    for field in ["branch", "model", "effort"] {
        if w.get(field)
            .is_some_and(|v| !v.is_null() && !is_str(Some(v)))
        {
            return Some(format!(
                "worker {role} field {field} is not a string or null"
            ));
        }
    }
    let agent = w.get("agent").and_then(Value::as_text);
    let agent_str = agent.and_then(Text::as_str);
    if let Some(since) = agent_str
        .and_then(|a| AGENT_SINCE.iter().find(|(name, _)| *name == a))
        .map(|(_, v)| *v)
        && version < since
    {
        return Some(format!(
            "worker {role} agent {} predates schema_version {since}",
            agent_str.unwrap_or_default()
        ));
    }
    if agent_str == Some("pi") {
        let model_ok = w
            .get("model")
            .and_then(Value::as_text)
            .is_some_and(|m| model_ok("pi", m));
        if !model_ok || !is_str(w.get("branch")) {
            return Some(format!(
                "worker {role} is a pi worker without a <provider>/<id> model or a writer branch"
            ));
        }
    }
    if w.contains_key("allow_all") && version < 9 {
        return Some(format!(
            "worker {role} field allow_all predates schema_version 9"
        ));
    }
    if version >= 9 && !matches!(w.get("allow_all"), Some(Value::Bool(_))) {
        return Some(format!(
            "worker {role} field allow_all is missing or not a boolean"
        ));
    }
    if w.contains_key("launch_mode") && version < 13 {
        return Some(format!(
            "worker {role} field launch_mode predates schema_version 13"
        ));
    }
    if version >= 13
        && !w
            .get("launch_mode")
            .and_then(Value::as_str)
            .is_some_and(|mode| LAUNCH_MODES.contains(&mode))
    {
        return Some(format!(
            "worker {role} field launch_mode is missing or not allow-all, ask-first or legacy"
        ));
    }
    // Pair: `allow-all` iff `allow_all`. Ask-first kinds are `ASK_FIRST_SINCE` at this version.
    if version >= 13 {
        let mode = w.get("launch_mode").and_then(Value::as_str);
        let allow_all = w.get("allow_all") == Some(&Value::Bool(true));
        if mode == Some(LAUNCH_ALLOW_ALL) && !allow_all {
            return Some(format!(
                "worker {role} field launch_mode allow-all disagrees with allow_all false"
            ));
        }
        if let Some(shown) = mode
            && (shown == LAUNCH_ASK_FIRST || shown == LAUNCH_LEGACY)
            && allow_all
        {
            return Some(format!(
                "worker {role} field launch_mode {shown} disagrees with allow_all true"
            ));
        }
        if mode == Some(LAUNCH_ASK_FIRST)
            && !agent_str.is_some_and(|agent| {
                ASK_FIRST_SINCE
                    .iter()
                    .any(|(name, since)| *name == agent && version >= *since)
            })
        {
            return Some(format!(
                "worker {role} agent {} has no ask-first launch_mode",
                agent_str.unwrap_or("unknown")
            ));
        }
    }
    for dispatch in dispatches {
        let Some(d) = dispatch.as_object().filter(|d| {
            ["nonce", "report", "sent_at"]
                .iter()
                .all(|f| is_str(d.get(f)))
        }) else {
            return Some(format!(
                "worker {role} has a dispatch without nonce, report and sent_at"
            ));
        };
        if !utc_stamp(d.get("sent_at")) {
            return Some(format!(
                "worker {role} has a dispatch whose sent_at is not an ISO-8601 UTC timestamp"
            ));
        }
        if (d.contains_key("head") || d.contains_key("fix")) && version < 3 {
            return Some(format!(
                "worker {role} has a dispatch whose head or fix predates schema_version 3"
            ));
        }
        if d.get("fix").is_some_and(|f| *f != Value::Bool(true)) {
            return Some(format!(
                "worker {role} has a dispatch whose fix is not true"
            ));
        }
        if let Some(progress) = d.get("progress")
            && (version < 16
                || !d.contains_key("fix")
                || !progress.as_str().is_some_and(|s| !s.trim().is_empty()))
        {
            return Some(format!("worker {role} has invalid repair progress"));
        }
        if d.get("head").is_some_and(|h| !is_str(Some(h))) {
            return Some(format!(
                "worker {role} has a dispatch whose head is not a string"
            ));
        }
    }
    if w.contains_key("check") && version < 2 {
        return Some(format!(
            "worker {role} field check predates schema_version 2"
        ));
    }
    let check = w.get("check").unwrap_or(&Value::Null);
    if !check.is_null() {
        let ok = check.as_object().is_some_and(|c| {
            is_str(c.get("candidate"))
                && c.get("verdict")
                    .and_then(Value::as_str)
                    .is_some_and(|v| CHECK_VERDICTS.contains(&v))
                && utc_stamp(c.get("checked_at"))
        });
        if !ok {
            return Some(format!(
                "worker {role} field check is not {{candidate, verdict, checked_at}} with a UTC checked_at"
            ));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_ok_matches_team_py() {
        // team.model_ok("pi", m) for each m.
        let cases = [
            ("ollama/qwen3:27b", true),
            ("ollama/qwen3:high", true),
            ("ollama/qwen3", true),
            ("ollama/", false),
            ("/qwen", false),
            ("qwen", false),
            ("a b/c", false),
            ("a/b c", false),
            ("a/b/c", true),
            (":high", false),
            ("a/b:", true),
        ];
        for (model, ok) in cases {
            assert_eq!(model_ok("pi", &Text::from(model)), ok, "{model}");
        }
    }

    /// Kinds `safe_flags` launches and kinds `ASK_FIRST_SINCE` admits are the same set.
    #[test]
    fn safe_flags_kinds_match_ask_first_since() {
        use crate::commands::session::spawn::{AGENTS, safe_flags};
        for agent in AGENTS {
            let flagged = safe_flags(agent).is_some();
            let gated = ASK_FIRST_SINCE.iter().any(|(name, _)| *name == agent);
            assert_eq!(
                flagged, gated,
                "{agent}: safe_flags returns flags == {flagged}, ASK_FIRST_SINCE lists it == {gated}"
            );
        }
        for (name, since) in ASK_FIRST_SINCE {
            assert!(
                safe_flags(name).is_some(),
                "{name} is in ASK_FIRST_SINCE at {since} and safe_flags returns no flags"
            );
        }
    }
}
