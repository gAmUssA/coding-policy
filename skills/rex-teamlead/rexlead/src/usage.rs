//! Agent usage read from the optional `openusage` CLI
//! (docs/adr/0050-rex-agent-usage-from-openusage.md): `suggest` ranks and
//! excludes agent kinds by it, `status` and `board` show it.
//!
//! Contract of [`fetch`]: one run of `openusage` with no argument, stdin
//! closed, stderr discarded and the worker API-key variables removed
//! (`WORKER_UNSET_ENV`), bounded by [`OPENUSAGE_TIMEOUT`] and
//! [`OPENUSAGE_MAX_BYTES`]. It reads what the app last fetched and writes
//! nothing. Every failure reads as unknown usage with a fixed [`Reason`]; a
//! spawn or read error or output past the cap also carries a warning the
//! command adds to its `warnings`. Nothing is retried and nothing is installed.
//!
//! Privacy: account ids (the `providers` keys past the kind), `displayName`
//! and `plan` can hold email addresses. Nothing here outputs, logs or stores
//! an openusage string: results carry only this module's own kind, window and
//! reason names, numbers, and times re-emitted through [`Stamp`].

use crate::commands::session::spawn::WORKER_UNSET_ENV;
use crate::isotime::Stamp;
use crate::json::{self, Object, Value};
use crate::object;
use crate::process::{self, Stderr, Timed};
use std::cmp::Ordering;
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

/// The output schema this reader understands; any other is unknown usage.
pub const OPENUSAGE_SCHEMA: &str = "openusage.limits.v2";
/// How long one `openusage` run may take, reading its output included.
pub const OPENUSAGE_TIMEOUT: Duration = Duration::from_secs(5);
/// The most stdout read from one `openusage` run; more is unknown usage.
pub const OPENUSAGE_MAX_BYTES: u64 = 1024 * 1024;
/// A counted window at this utilization or above takes the kind out of `suggest`.
pub const LIMIT_UTILIZATION: f64 = 0.9;

/// The openusage provider kind an agent kind runs on, and the account-wide
/// windows it uses. Per-model windows are left out: `suggest` takes no model.
/// `grok` is Grok Build, which openusage names `cursor`; pi runs locally.
const PROVIDERS: [(&str, &str, &[&str]); 5] = [
    ("agy", "antigravity", &["geminiSession", "geminiWeekly"]),
    ("claude", "claude", &["session", "weekly"]),
    ("codex", "codex", &["session", "weekly"]),
    ("copilot", "copilot", &["premiumCredits", "orgCredits"]),
    ("grok", "cursor", &["totalUsage", "requests"]),
];

/// Agent kinds that run on a local model: usage does not apply to them.
const LOCAL_AGENTS: [&str; 1] = ["pi"];

/// The provider kind and counted windows of `agent`, or `None` for a kind openusage does not cover.
fn provider(agent: &str) -> Option<(&'static str, &'static [&'static str])> {
    PROVIDERS
        .iter()
        .find(|(kind, _, _)| *kind == agent)
        .map(|(_, provider, windows)| (*provider, *windows))
}

/// Why usage is unknown: a fixed name, never openusage output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reason {
    /// No executable resolved, or it could not be started.
    NotFound,
    /// The run passed [`OPENUSAGE_TIMEOUT`].
    Timeout,
    /// A non-zero exit, a signal, or a run that ended in a read error.
    Exit,
    /// Output that is not UTF-8 JSON of the expected shape, past the cap, or a counted window without a valid `utilization`.
    Malformed,
    /// A `schema` other than [`OPENUSAGE_SCHEMA`].
    UnsupportedSchema,
    /// An account that is `stale`, past `expiresAt`, or whose `expiresAt` cannot be read.
    Stale,
    /// No account of the kind, or none of its counted windows reported.
    NoWindow,
}

impl Reason {
    pub fn name(self) -> &'static str {
        match self {
            Reason::NotFound => "not_found",
            Reason::Timeout => "timeout",
            Reason::Exit => "exit",
            Reason::Malformed => "malformed",
            Reason::UnsupportedSchema => "unsupported_schema",
            Reason::Stale => "stale",
            Reason::NoWindow => "no_window",
        }
    }
}

/// What one `openusage` run gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Snapshot {
    /// No usable output: every mapped kind reads as unknown for this reason.
    Unavailable(Reason),
    /// openusage could not be run or read: unknown usage, and this warning.
    Failed(Reason, String),
    /// The `providers` object of an [`OPENUSAGE_SCHEMA`] envelope.
    Fetched(Object),
}

/// The reason a failed spawn or read gives.
fn failure_reason(err: &io::Error) -> Reason {
    match err.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => Reason::NotFound,
        io::ErrorKind::FileTooLarge => Reason::Malformed,
        _ => Reason::Exit,
    }
}

/// Runs `openusage` once at `bin`, bounded by `timeout`; see the module contract.
pub fn fetch(bin: Option<&Path>, timeout: Duration) -> Snapshot {
    let Some(bin) = bin else {
        return Snapshot::Unavailable(Reason::NotFound);
    };
    let mut command = Command::new(bin);
    for name in WORKER_UNSET_ENV {
        command.env_remove(name);
    }
    let stdout = match process::run_capped(
        &mut command,
        timeout,
        Stderr::Discard,
        OPENUSAGE_MAX_BYTES,
    ) {
        Ok(Timed::Done { status, stdout, .. }) if status.success() => stdout,
        Ok(Timed::Done { .. }) => return Snapshot::Unavailable(Reason::Exit),
        Ok(Timed::TimedOut) => return Snapshot::Unavailable(Reason::Timeout),
        Err(err) => {
            return Snapshot::Failed(
                failure_reason(&err),
                format!(
                    "openusage could not be read ({}): agent usage reads as unknown — run `openusage` in a shell to see why",
                    crate::error::strerror(&err)
                ),
            );
        }
    };
    let Ok(text) = std::str::from_utf8(&stdout) else {
        return Snapshot::Unavailable(Reason::Malformed);
    };
    let Ok(Value::Object(envelope)) = json::loads(text, json::Options::default()) else {
        return Snapshot::Unavailable(Reason::Malformed);
    };
    if envelope.get("schema").and_then(Value::as_str) != Some(OPENUSAGE_SCHEMA) {
        return Snapshot::Unavailable(Reason::UnsupportedSchema);
    }
    match envelope.get("providers") {
        Some(Value::Object(providers)) => Snapshot::Fetched(providers.clone()),
        _ => Snapshot::Unavailable(Reason::Malformed),
    }
}

/// One agent kind's usage.
#[derive(Clone, Debug, PartialEq)]
pub enum Usage {
    /// The kind runs locally (pi): never skipped or ranked down.
    NotApplicable,
    /// No complete fresh reading: usable, ranked last, never counted as free.
    Unknown(Reason),
    /// The highest counted window over the kind's accounts.
    Known {
        utilization: f64,
        window: &'static str,
        resets_at: Option<Stamp>,
    },
}

/// One valid counted window: utilization, name and reset.
type Window = (f64, &'static str, Option<Stamp>);

/// What one account shows: its valid counted windows, and why it is not a complete reading.
struct Account {
    windows: Vec<Window>,
    problem: Option<Reason>,
}

/// Reads one account at `now`. A stale account contributes no window. A
/// counted window the account omits is no problem while another is valid;
/// a present one without a valid `utilization` is [`Reason::Malformed`].
fn read_account(account: &Value, windows: &'static [&'static str], now: &Stamp) -> Account {
    let unusable = |problem| Account {
        windows: Vec::new(),
        problem: Some(problem),
    };
    let Some(account) = account.as_object() else {
        return unusable(Reason::Malformed);
    };
    if account.get("stale") != Some(&Value::Bool(false)) {
        return unusable(Reason::Stale);
    }
    let fresh = account
        .get("expiresAt")
        .and_then(Value::as_str)
        .and_then(Stamp::parse)
        .is_some_and(|expires| expires.compare(now) == Ok(Ordering::Greater));
    if !fresh {
        return unusable(Reason::Stale);
    }
    let Some(resources) = account.get("resources").and_then(Value::as_object) else {
        return unusable(Reason::Malformed);
    };
    let mut found = Vec::new();
    let mut problem = None;
    for window in windows {
        let Some(resource) = resources.get(window) else {
            continue;
        };
        let utilization = resource
            .as_object()
            .and_then(|r| r.get("utilization"))
            .and_then(number);
        let Some(utilization) = utilization else {
            problem = Some(Reason::Malformed);
            continue;
        };
        let resets_at = resource
            .as_object()
            .and_then(|r| r.get("resetsAt"))
            .and_then(Value::as_str)
            .and_then(Stamp::parse)
            .and_then(|s| s.to_utc());
        found.push((utilization, *window, resets_at));
    }
    if found.is_empty() && problem.is_none() {
        problem = Some(Reason::NoWindow);
    }
    Account {
        windows: found,
        problem,
    }
}

/// A finite, non-negative JSON number.
fn number(value: &Value) -> Option<f64> {
    let n = match value {
        Value::Int(n) => n.as_i64()? as f64,
        Value::Float(f) => *f,
        _ => return None,
    };
    (n.is_finite() && n >= 0.0).then_some(n)
}

impl Usage {
    /// `agent`'s usage in `snapshot` at `now`. The accounts of its provider
    /// kind are the `providers` keys `<kind>` or `<kind>@<id>`. A valid window
    /// of a fresh account at the limit makes the kind known at it; otherwise
    /// any account problem makes it unknown, else its highest window counts.
    pub fn of(snapshot: &Snapshot, agent: &str, now: &Stamp) -> Usage {
        if LOCAL_AGENTS.contains(&agent) {
            return Usage::NotApplicable;
        }
        let Some((kind, windows)) = provider(agent) else {
            return Usage::Unknown(Reason::NoWindow);
        };
        let providers = match snapshot {
            Snapshot::Fetched(providers) => providers,
            Snapshot::Unavailable(reason) | Snapshot::Failed(reason, _) => {
                return Usage::Unknown(*reason);
            }
        };
        let mut highest: Option<Window> = None;
        let mut problem: Option<Reason> = None;
        let mut accounts = 0;
        for (key, account) in providers.iter() {
            if key.to_lossy().split('@').next() != Some(kind) {
                continue;
            }
            accounts += 1;
            let read = read_account(account, windows, now);
            for window in read.windows {
                if highest.is_none_or(|(u, _, _)| window.0 > u) {
                    highest = Some(window);
                }
            }
            // The lowest-ordered reason wins, so the answer never depends on account order.
            problem = match (problem, read.problem) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            };
        }
        if accounts == 0 {
            problem = Some(Reason::NoWindow);
        }
        match (highest, problem) {
            (Some((utilization, window, resets_at)), problem)
                if utilization >= LIMIT_UTILIZATION || problem.is_none() =>
            {
                Usage::Known {
                    utilization,
                    window,
                    resets_at,
                }
            }
            (_, problem) => Usage::Unknown(problem.unwrap_or(Reason::NoWindow)),
        }
    }

    /// Whether a counted window is at [`LIMIT_UTILIZATION`] or above.
    pub fn at_limit(&self) -> bool {
        matches!(self, Usage::Known { utilization, .. } if *utilization >= LIMIT_UTILIZATION)
    }

    /// The used share as a whole percent, when known; for display only.
    pub fn used_percent(&self) -> Option<i64> {
        match self {
            Usage::Known { utilization, .. } => Some((utilization * 100.0).round() as i64),
            _ => None,
        }
    }

    /// `suggest`'s order among kinds with equal seats: known or not
    /// applicable first, by raw utilization, then unknown.
    pub fn rank_cmp(&self, other: &Usage) -> Ordering {
        let key = |usage: &Usage| match usage {
            Usage::NotApplicable => (0, 0.0),
            Usage::Known { utilization, .. } => (0, *utilization),
            Usage::Unknown(_) => (1, 0.0),
        };
        let (a, b) = (key(self), key(other));
        a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
    }

    fn state(&self) -> &'static str {
        match self {
            Usage::NotApplicable => "not_applicable",
            Usage::Unknown(_) => "unknown",
            Usage::Known { .. } => "known",
        }
    }

    /// `{state, used_percent, window, resets_at, reason}`; `reason` names
    /// why usage is unknown and is null otherwise, as are the other fields
    /// unless known.
    pub fn to_value(&self) -> Value {
        let (window, resets_at) = match self {
            Usage::Known {
                window, resets_at, ..
            } => (
                Value::str(*window),
                resets_at.map_or(Value::Null, |s| Value::str(s.isoformat())),
            ),
            _ => (Value::Null, Value::Null),
        };
        let reason = match self {
            Usage::Unknown(reason) => Value::str(reason.name()),
            _ => Value::Null,
        };
        object! {
            "state" => self.state(),
            "used_percent" => self.used_percent().map_or(Value::Null, Value::int),
            "window" => window,
            "resets_at" => resets_at,
            "reason" => reason,
        }
    }

    /// Why `suggest` leaves the kind out, when a counted window is at the limit.
    pub fn limit_reason(&self) -> Option<String> {
        match self {
            Usage::Known {
                window, resets_at, ..
            } if self.at_limit() => Some(format!(
                "at {}% of its `{window}` window, which resets {}",
                self.used_percent().unwrap_or(100),
                resets_at.map_or("at an unknown time".to_string(), |s| s.isoformat())
            )),
            _ => None,
        }
    }
}

/// Every kind's usage, fetched once on first need.
pub struct Reader<'a> {
    bin: Option<&'a Path>,
    now: Stamp,
    snapshot: Option<Snapshot>,
}

impl<'a> Reader<'a> {
    pub fn new(bin: Option<&'a Path>, now: Stamp) -> Reader<'a> {
        Reader {
            bin,
            now,
            snapshot: None,
        }
    }

    /// The warning of a run that could not be read, once `openusage` ran.
    pub fn problem(&self) -> Option<&str> {
        match &self.snapshot {
            Some(Snapshot::Failed(_, message)) => Some(message),
            _ => None,
        }
    }

    /// `agent`'s usage; the first mapped kind asked runs `openusage`.
    pub fn usage(&mut self, agent: &str) -> Usage {
        if LOCAL_AGENTS.contains(&agent) {
            return Usage::NotApplicable;
        }
        if provider(agent).is_none() {
            return Usage::Unknown(Reason::NoWindow);
        }
        let bin = self.bin;
        let snapshot = self
            .snapshot
            .get_or_insert_with(|| fetch(bin, OPENUSAGE_TIMEOUT));
        Usage::of(snapshot, agent, &self.now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;
    use std::process::Stdio;
    use std::time::Instant;

    /// The deadline under test, and the upper bound on a timed-out run: four times the deadline plus fixed slack.
    const DEADLINE: Duration = Duration::from_millis(200);
    const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 200 + 2000);
    const NOW: &str = "2026-12-08T12:00:00+00:00";
    const FRESH: &str = "2026-12-08T12:05:00.000Z";

    fn now() -> Stamp {
        Stamp::parse(NOW).expect("clock")
    }

    /// Writes an executable through a `sh` child, so no descriptor open for
    /// writing on it lives in this process for a sibling test's fork to
    /// inherit: that would make its exec fail with ETXTBSY.
    fn install_script(path: &Path, text: &str) {
        let mut child = Command::new("/bin/sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .expect("sh starts");
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(text.as_bytes())
            .expect("script text");
        assert!(
            child.wait().expect("sh ends").success(),
            "install {}",
            path.display()
        );
    }

    /// A fake `openusage` running `body` under `/bin/sh`, in a scratch directory removed on drop.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, body: &str) -> Fake {
            Fake::script(name, &format!("#!/bin/sh\n{body}\n"))
        }

        fn script(name: &str, text: &str) -> Fake {
            let dir =
                std::env::temp_dir().join(format!("rexlead-usage-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("scratch");
            install_script(&dir.join("openusage"), text);
            Fake(dir)
        }

        fn bin(&self) -> PathBuf {
            self.0.join("openusage")
        }

        fn fetch(&self) -> Snapshot {
            fetch(Some(&self.bin()), Duration::from_secs(30))
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            if let Err(err) = std::fs::remove_dir_all(&self.0) {
                eprintln!("could not remove {} ({err})", self.0.display());
            }
        }
    }

    fn snapshot(providers: &str) -> Snapshot {
        match json::loads(providers, json::Options::default()) {
            Ok(Value::Object(o)) => Snapshot::Fetched(o),
            _ => panic!("fixture providers"),
        }
    }

    fn account(stale: bool, expires: &str, resources: &str) -> String {
        format!(
            r#"{{"displayName": "x", "plan": "p", "fetchedAt": "2026-12-08T11:55:00Z", "expiresAt": "{expires}", "stale": {stale}, "resources": {resources}}}"#
        )
    }

    /// `agent`'s usage over one fresh account of `kind` with `resources`.
    fn one(kind: &str, agent: &str, resources: &str) -> Usage {
        let snap = snapshot(&format!(
            r#"{{"{kind}@a": {}}}"#,
            account(false, FRESH, resources)
        ));
        Usage::of(&snap, agent, &now())
    }

    #[test]
    fn a_timed_out_openusage_is_unknown_with_reason_timeout_within_the_bound() {
        let bin = Fake::new("timeout", "exec sleep 30");
        let started = Instant::now();
        assert_eq!(
            fetch(Some(&bin.bin()), DEADLINE),
            Snapshot::Unavailable(Reason::Timeout)
        );
        assert!(started.elapsed() < ELAPSED_BOUND);
    }

    #[test]
    fn a_valid_envelope_past_the_cap_is_a_malformed_failure_never_read() {
        let bin = Fake::new(
            "flood",
            &format!(
                r#"printf '{{"schema":"openusage.limits.v2","providers":{{}}}}'; head -c {} /dev/zero | tr '\000' ' '"#,
                OPENUSAGE_MAX_BYTES + 1
            ),
        );
        let Snapshot::Failed(Reason::Malformed, message) = bin.fetch() else {
            panic!("over the cap");
        };
        assert!(message.contains("bytes"), "{message}");
    }

    #[test]
    fn an_openusage_that_cannot_start_is_not_found_with_a_warning() {
        let bin = Fake::script("no-interpreter", "#!/nonexistent/interpreter\n");
        let snapshot = bin.fetch();
        assert!(
            matches!(snapshot, Snapshot::Failed(Reason::NotFound, _)),
            "{snapshot:?}"
        );
        assert_eq!(
            Usage::of(&snapshot, "codex", &now()),
            Usage::Unknown(Reason::NotFound)
        );
    }

    #[test]
    fn each_documented_failure_has_its_fixed_reason() {
        for (name, body, reason) in [
            (
                "exit4",
                r#"printf '{"schema":"openusage.limits.v2","providers":{}}'; exit 4"#,
                Reason::Exit,
            ),
            ("exit2", "exit 2", Reason::Exit),
            ("killed", "kill -9 $$", Reason::Exit),
            (
                "schema",
                r#"printf '{"schema":"openusage.limits.v3","providers":{}}'"#,
                Reason::UnsupportedSchema,
            ),
            ("text", "printf 'not json'", Reason::Malformed),
            ("bytes", r"printf '\377\376'", Reason::Malformed),
            (
                "no-providers",
                r#"printf '{"schema":"openusage.limits.v2","providers":[]}'"#,
                Reason::Malformed,
            ),
        ] {
            assert_eq!(
                Fake::new(name, body).fetch(),
                Snapshot::Unavailable(reason),
                "{name}"
            );
        }
        assert_eq!(
            fetch(None, Duration::from_secs(30)),
            Snapshot::Unavailable(Reason::NotFound)
        );
    }

    #[test]
    fn a_fetched_envelope_gives_its_providers() {
        let bin = Fake::new(
            "ok",
            r#"printf '{"schema":"openusage.limits.v2","generatedAt":"2026-12-08T12:00:00Z","providers":{"codex@a1":{}}}'"#,
        );
        assert_eq!(bin.fetch(), snapshot(r#"{"codex@a1": {}}"#));
    }

    #[test]
    fn the_highest_counted_window_over_every_account_counts() {
        let snap = snapshot(&format!(
            r#"{{"claude@a": {}, "claude@b": {}}}"#,
            account(
                false,
                FRESH,
                r#"{"session": {"utilization": 0.2}, "weekly": {"utilization": 0.5, "resetsAt": "2026-12-10T00:00:00.000Z"}}"#
            ),
            account(
                false,
                FRESH,
                r#"{"weekly": {"utilization": 0.7, "resetsAt": "2026-12-11T00:00:00Z"}, "fable": {"utilization": 0.99}}"#
            ),
        ));
        let usage = Usage::of(&snap, "claude", &now());
        assert!(!usage.at_limit());
        assert_eq!(
            usage.to_value(),
            json::loads(
                r#"{"state": "known", "used_percent": 70, "window": "weekly", "resets_at": "2026-12-11T00:00:00+00:00", "reason": null}"#,
                json::Options::default()
            )
            .expect("JSON")
        );
    }

    #[test]
    fn an_omitted_counted_window_beside_a_valid_one_stays_known() {
        let usage = one("codex", "codex", r#"{"weekly": {"utilization": 0.3}}"#);
        assert_eq!(usage.used_percent(), Some(30));
    }

    #[test]
    fn a_present_but_unreadable_counted_window_makes_the_kind_unknown() {
        for weekly in [
            r#"{"utilization": "high"}"#,
            r#"{"utilization": -0.1}"#,
            r#"{"used": 4}"#,
            r#"[]"#,
        ] {
            let usage = one(
                "claude",
                "claude",
                &format!(r#"{{"session": {{"utilization": 0.1}}, "weekly": {weekly}}}"#),
            );
            assert_eq!(usage, Usage::Unknown(Reason::Malformed), "{weekly}");
        }
    }

    #[test]
    fn an_unreadable_window_beside_one_at_the_limit_stays_at_the_limit() {
        let usage = one(
            "claude",
            "claude",
            r#"{"session": {"utilization": 0.95}, "weekly": {"utilization": null}}"#,
        );
        assert!(usage.at_limit());
    }

    #[test]
    fn every_counted_window_omitted_is_unknown_no_window() {
        assert_eq!(
            one(
                "codex",
                "codex",
                r#"{"spark": {"utilization": 0.1}, "credits": {"available": 3}}"#
            ),
            Usage::Unknown(Reason::NoWindow)
        );
        assert_eq!(
            one("codex", "claude", r#"{"weekly": {"utilization": 0.1}}"#),
            Usage::Unknown(Reason::NoWindow)
        );
    }

    #[test]
    fn grok_reads_the_cursor_entry_and_ignores_the_grok_one() {
        let snap = snapshot(&format!(
            r#"{{"grok@a": {}, "cursor@b": {}}}"#,
            account(false, FRESH, r#"{"weekly": {"utilization": 0.95}}"#),
            account(
                false,
                FRESH,
                r#"{"totalUsage": {"utilization": 0.3}, "onDemand": {"used": 4}}"#
            ),
        ));
        assert_eq!(Usage::of(&snap, "grok", &now()).used_percent(), Some(30));
    }

    #[test]
    fn agy_reads_antigravity_and_copilot_its_org_credits() {
        assert!(
            one(
                "antigravity",
                "agy",
                r#"{"geminiWeekly": {"utilization": 1}}"#
            )
            .at_limit()
        );
        let copilot = one(
            "copilot",
            "copilot",
            r#"{"orgCredits": {"utilization": 0.9}}"#,
        );
        assert_eq!(
            copilot.limit_reason().as_deref(),
            Some("at 90% of its `orgCredits` window, which resets at an unknown time")
        );
    }

    #[test]
    fn a_stale_or_expired_account_is_unknown_stale() {
        for (stale, expires) in [
            (true, FRESH),
            (false, "2026-12-08T12:00:00Z"),
            (false, "2026-12-08T12:05:00"),
            (false, "tomorrow"),
        ] {
            let snap = snapshot(&format!(
                r#"{{"codex@a": {}}}"#,
                account(stale, expires, r#"{"weekly": {"utilization": 0.1}}"#)
            ));
            assert_eq!(
                Usage::of(&snap, "codex", &now()),
                Usage::Unknown(Reason::Stale),
                "{stale} {expires}"
            );
        }
    }

    #[test]
    fn no_snapshot_passes_its_reason_to_every_mapped_kind() {
        assert_eq!(
            Usage::of(&Snapshot::Unavailable(Reason::Timeout), "claude", &now()),
            Usage::Unknown(Reason::Timeout)
        );
        assert_eq!(
            Usage::Unknown(Reason::UnsupportedSchema).to_value(),
            json::loads(
                r#"{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "unsupported_schema"}"#,
                json::Options::default()
            )
            .expect("JSON")
        );
    }

    #[test]
    fn a_stale_account_beside_a_fresh_one_is_unknown_unless_the_fresh_one_is_at_the_limit() {
        let low = snapshot(&format!(
            r#"{{"codex@a": {}, "codex@b": {}}}"#,
            account(true, FRESH, r#"{"weekly": {"utilization": 0.95}}"#),
            account(false, FRESH, r#"{"weekly": {"utilization": 0.1}}"#),
        ));
        assert_eq!(
            Usage::of(&low, "codex", &now()),
            Usage::Unknown(Reason::Stale)
        );
        let high = snapshot(&format!(
            r#"{{"codex@a": {}, "codex@b": {}}}"#,
            account(true, FRESH, r#"{"weekly": {"utilization": 0.1}}"#),
            account(false, FRESH, r#"{"weekly": {"utilization": 0.92}}"#),
        ));
        assert!(Usage::of(&high, "codex", &now()).at_limit());
    }

    #[test]
    fn ranking_compares_raw_utilization_below_a_whole_percent() {
        let low = one("codex", "codex", r#"{"weekly": {"utilization": 0.401}}"#);
        let high = one("codex", "codex", r#"{"weekly": {"utilization": 0.404}}"#);
        assert_eq!(low.used_percent(), high.used_percent());
        assert_eq!(low.rank_cmp(&high), Ordering::Less);
        assert_eq!(
            high.rank_cmp(&Usage::Unknown(Reason::Stale)),
            Ordering::Less
        );
    }

    #[test]
    fn pi_is_not_applicable_and_never_runs_openusage() {
        let mut reader = Reader::new(Some(Path::new("/nonexistent/openusage")), now());
        assert_eq!(reader.usage("pi"), Usage::NotApplicable);
        assert_eq!(reader.usage("gpt"), Usage::Unknown(Reason::NoWindow));
        assert!(reader.snapshot.is_none());
    }

    #[test]
    fn the_limit_is_ninety_percent_of_the_raw_utilization() {
        let at = |u: &str| {
            one(
                "codex",
                "codex",
                &format!(r#"{{"weekly": {{"utilization": {u}}}}}"#),
            )
            .at_limit()
        };
        assert!(!at("0.899"));
        assert!(at("0.9"));
        assert!(at("1"));
    }

    #[test]
    fn nothing_from_openusage_but_numbers_and_times_reaches_the_output() {
        let snap = snapshot(&format!(
            r#"{{"codex@secret-id": {}}}"#,
            account(
                false,
                FRESH,
                r#"{"weekly": {"utilization": 0.95, "resetsAt": "2026-12-10T00:00:00Z", "unit": "someone@example.com"}}"#
            )
        ));
        let usage = Usage::of(&snap, "codex", &now());
        let text = format!(
            "{} {}",
            json::dumps(&usage.to_value()),
            usage.limit_reason().unwrap_or_default()
        );
        assert!(
            !text.contains("secret-id") && !text.contains("example.com"),
            "{text}"
        );
    }
}
