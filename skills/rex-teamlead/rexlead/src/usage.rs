//! Agent usage read from the optional `openusage` CLI
//! (docs/adr/0050-rex-agent-usage-from-openusage.md): `suggest` ranks and
//! excludes agent kinds by it, `status` and `board` show it.
//!
//! Contract of [`fetch`]: one run of `openusage` with no argument, stdin
//! closed and stderr discarded, bounded by [`OPENUSAGE_TIMEOUT`] and
//! [`OPENUSAGE_MAX_BYTES`]. It reads what the app last fetched and writes
//! nothing. No executable, the timeout, a non-zero exit, or output that is
//! not UTF-8 JSON of schema [`OPENUSAGE_SCHEMA`] is [`Snapshot::Unavailable`];
//! a spawn or read error or output past the cap is [`Snapshot::Failed`], whose
//! message the command adds to its `warnings`. Both read as unknown usage for
//! every kind. Nothing is retried and nothing is installed.
//!
//! Privacy: account ids (the `providers` keys past the kind), `displayName`
//! and `plan` can hold email addresses. Nothing here outputs, logs or stores
//! an openusage string: results carry only this module's own kind and window
//! names, numbers, and times re-emitted through [`Stamp`].

use crate::isotime::Stamp;
use crate::json::{self, Object, Value};
use crate::object;
use crate::process::{self, Stderr, Timed};
use std::cmp::Ordering;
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

/// What one `openusage` run gave.
#[derive(Clone, Debug, PartialEq)]
pub enum Snapshot {
    /// No usable output: every mapped kind reads as unknown.
    Unavailable,
    /// openusage could not be run or read: unknown usage, and this warning.
    Failed(String),
    /// The `providers` object of an [`OPENUSAGE_SCHEMA`] envelope.
    Fetched(Object),
}

/// Runs `openusage` once at `bin`, bounded by `timeout`; see the module contract.
pub fn fetch(bin: Option<&Path>, timeout: Duration) -> Snapshot {
    let Some(bin) = bin else {
        return Snapshot::Unavailable;
    };
    let ran = process::run_capped(
        &mut Command::new(bin),
        timeout,
        Stderr::Discard,
        OPENUSAGE_MAX_BYTES,
    );
    let stdout = match ran {
        Ok(Timed::Done { status, stdout, .. }) if status.success() => stdout,
        // Exit 2 or 4, a signal or the timeout: the documented ways to have nothing to read.
        Ok(Timed::Done { .. } | Timed::TimedOut) => return Snapshot::Unavailable,
        Err(err) => {
            return Snapshot::Failed(format!(
                "openusage could not be read ({}): agent usage reads as unknown — run `openusage` in a shell to see why",
                crate::error::strerror(&err)
            ));
        }
    };
    let Ok(text) = std::str::from_utf8(&stdout) else {
        return Snapshot::Unavailable;
    };
    let Ok(Value::Object(envelope)) = json::loads(text, json::Options::default()) else {
        return Snapshot::Unavailable;
    };
    if envelope.get("schema").and_then(Value::as_str) != Some(OPENUSAGE_SCHEMA) {
        return Snapshot::Unavailable;
    }
    match envelope.get("providers") {
        Some(Value::Object(providers)) => Snapshot::Fetched(providers.clone()),
        _ => Snapshot::Unavailable,
    }
}

/// One agent kind's usage.
#[derive(Clone, Debug, PartialEq)]
pub enum Usage {
    /// The kind runs locally (pi): never skipped or ranked down.
    NotApplicable,
    /// No fresh reading of every account: usable, ranked last, never counted as free.
    Unknown,
    /// The highest counted window over the kind's accounts.
    Known {
        utilization: f64,
        window: &'static str,
        resets_at: Option<Stamp>,
    },
}

/// The highest counted window of one account, or `None` when the account is
/// not fresh at `now` or has no counted window with a utilization.
fn account_usage(
    account: &Value,
    windows: &'static [&'static str],
    now: &Stamp,
) -> Option<(f64, &'static str, Option<Stamp>)> {
    let account = account.as_object()?;
    if account.get("stale") != Some(&Value::Bool(false)) {
        return None;
    }
    let expires = account
        .get("expiresAt")
        .and_then(Value::as_str)
        .and_then(Stamp::parse)?;
    if expires.compare(now) != Ok(Ordering::Greater) {
        return None;
    }
    let resources = account.get("resources")?.as_object()?;
    let mut highest: Option<(f64, &'static str, Option<Stamp>)> = None;
    for window in windows {
        let Some(resource) = resources.get(window).and_then(Value::as_object) else {
            continue;
        };
        let Some(utilization) = resource.get("utilization").and_then(number) else {
            continue;
        };
        let resets_at = resource
            .get("resetsAt")
            .and_then(Value::as_str)
            .and_then(Stamp::parse)
            .and_then(|s| s.to_utc());
        if highest.is_none_or(|(u, _, _)| utilization > u) {
            highest = Some((utilization, window, resets_at));
        }
    }
    highest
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
    /// kind are the `providers` keys `<kind>` or `<kind>@<id>`. A fresh
    /// account at the limit makes it known; otherwise any account that is
    /// stale, expired or has no counted utilization makes it unknown.
    pub fn of(snapshot: &Snapshot, agent: &str, now: &Stamp) -> Usage {
        if LOCAL_AGENTS.contains(&agent) {
            return Usage::NotApplicable;
        }
        let Some((kind, windows)) = provider(agent) else {
            return Usage::Unknown;
        };
        let Snapshot::Fetched(providers) = snapshot else {
            return Usage::Unknown;
        };
        let mut highest: Option<(f64, &'static str, Option<Stamp>)> = None;
        let mut unreadable = false;
        for (key, account) in providers.iter() {
            if key.to_lossy().split('@').next() != Some(kind) {
                continue;
            }
            match account_usage(account, windows, now) {
                Some(found) if highest.is_none_or(|(u, _, _)| found.0 > u) => {
                    highest = Some(found);
                }
                Some(_) => {}
                None => unreadable = true,
            }
        }
        match highest {
            Some((utilization, window, resets_at))
                if utilization >= LIMIT_UTILIZATION || !unreadable =>
            {
                Usage::Known {
                    utilization,
                    window,
                    resets_at,
                }
            }
            _ => Usage::Unknown,
        }
    }

    /// Whether a counted window is at [`LIMIT_UTILIZATION`] or above.
    pub fn at_limit(&self) -> bool {
        matches!(self, Usage::Known { utilization, .. } if *utilization >= LIMIT_UTILIZATION)
    }

    /// The used share as a whole percent, when known.
    pub fn used_percent(&self) -> Option<i64> {
        match self {
            Usage::Known { utilization, .. } => Some((utilization * 100.0).round() as i64),
            _ => None,
        }
    }

    /// `suggest`'s order among kinds with equal seats: known or not
    /// applicable first, by whole percent used, then unknown.
    pub fn rank(&self) -> (u8, i64) {
        match self {
            Usage::NotApplicable => (0, 0),
            Usage::Known { .. } => (0, self.used_percent().unwrap_or(0)),
            Usage::Unknown => (1, 0),
        }
    }

    fn state(&self) -> &'static str {
        match self {
            Usage::NotApplicable => "not_applicable",
            Usage::Unknown => "unknown",
            Usage::Known { .. } => "known",
        }
    }

    /// `{state, used_percent, window, resets_at}`; null where not known.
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
        object! {
            "state" => self.state(),
            "used_percent" => self.used_percent().map_or(Value::Null, Value::int),
            "window" => window,
            "resets_at" => resets_at,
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
            Some(Snapshot::Failed(message)) => Some(message),
            _ => None,
        }
    }

    /// `agent`'s usage; the first mapped kind asked runs `openusage`.
    pub fn usage(&mut self, agent: &str) -> Usage {
        if LOCAL_AGENTS.contains(&agent) {
            return Usage::NotApplicable;
        }
        if provider(agent).is_none() {
            return Usage::Unknown;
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
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::time::Instant;

    /// The deadline under test, and the upper bound on a timed-out run: four times the deadline plus fixed slack.
    const DEADLINE: Duration = Duration::from_millis(200);
    const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 200 + 2000);
    const NOW: &str = "2026-12-08T12:00:00+00:00";

    fn now() -> Stamp {
        Stamp::parse(NOW).expect("clock")
    }

    /// A fake `openusage` running `body` under `/bin/sh`, in a scratch directory removed on drop.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, body: &str) -> Fake {
            let dir =
                std::env::temp_dir().join(format!("rexlead-usage-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).expect("scratch");
            let path = dir.join("openusage");
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("fake");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        fn bin(&self) -> PathBuf {
            self.0.join("openusage")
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

    const FRESH: &str = "2026-12-08T12:05:00.000Z";

    #[test]
    fn a_timed_out_openusage_is_unavailable_within_the_bound() {
        let bin = Fake::new("timeout", "exec sleep 30");
        let started = Instant::now();
        assert_eq!(fetch(Some(&bin.bin()), DEADLINE), Snapshot::Unavailable);
        assert!(started.elapsed() < ELAPSED_BOUND);
    }

    #[test]
    fn a_valid_envelope_past_the_cap_is_a_failure_never_read() {
        let bin = Fake::new(
            "flood",
            &format!(
                r#"printf '{{"schema":"openusage.limits.v2","providers":{{}}}}'; head -c {} /dev/zero | tr '\000' ' '"#,
                OPENUSAGE_MAX_BYTES + 1
            ),
        );
        let Snapshot::Failed(message) = fetch(Some(&bin.bin()), Duration::from_secs(30)) else {
            panic!("over the cap");
        };
        assert!(message.contains("bytes"), "{message}");
    }

    #[test]
    fn an_openusage_that_cannot_start_is_a_failure_with_a_warning() {
        let bin = Fake::new("no-interpreter", "");
        std::fs::write(bin.bin(), "#!/nonexistent/interpreter\n").expect("bad shebang");
        let snapshot = fetch(Some(&bin.bin()), Duration::from_secs(30));
        assert!(matches!(snapshot, Snapshot::Failed(_)), "{snapshot:?}");
        assert_eq!(Usage::of(&snapshot, "codex", &now()), Usage::Unknown);
    }

    #[test]
    fn exit_four_with_an_empty_envelope_is_unavailable() {
        let bin = Fake::new(
            "exit4",
            r#"printf '{"schema":"openusage.limits.v2","generatedAt":"2026-12-08T12:00:00Z","providers":{}}'; exit 4"#,
        );
        assert_eq!(
            fetch(Some(&bin.bin()), Duration::from_secs(30)),
            Snapshot::Unavailable
        );
    }

    #[test]
    fn another_schema_or_non_json_is_unavailable() {
        for (name, body) in [
            (
                "schema",
                r#"printf '{"schema":"openusage.limits.v3","providers":{}}'"#,
            ),
            ("text", "printf 'not json'"),
            ("bytes", r"printf '\377\376'"),
        ] {
            let bin = Fake::new(name, body);
            assert_eq!(
                fetch(Some(&bin.bin()), Duration::from_secs(30)),
                Snapshot::Unavailable,
                "{name}"
            );
        }
    }

    #[test]
    fn no_executable_is_unavailable() {
        assert_eq!(fetch(None, Duration::from_secs(30)), Snapshot::Unavailable);
    }

    #[test]
    fn a_fetched_envelope_gives_its_providers() {
        let bin = Fake::new(
            "ok",
            r#"printf '{"schema":"openusage.limits.v2","generatedAt":"2026-12-08T12:00:00Z","providers":{"codex@a1":{}}}'"#,
        );
        assert_eq!(
            fetch(Some(&bin.bin()), Duration::from_secs(30)),
            snapshot(r#"{"codex@a1": {}}"#)
        );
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
        assert_eq!(usage.used_percent(), Some(70));
        assert!(!usage.at_limit());
        assert_eq!(
            usage.to_value(),
            json::loads(
                r#"{"state": "known", "used_percent": 70, "window": "weekly", "resets_at": "2026-12-11T00:00:00+00:00"}"#,
                json::Options::default()
            )
            .expect("JSON")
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
        let snap = snapshot(&format!(
            r#"{{"antigravity@a": {}, "copilot@b": {}}}"#,
            account(false, FRESH, r#"{"geminiWeekly": {"utilization": 1}}"#),
            account(false, FRESH, r#"{"orgCredits": {"utilization": 0.9}}"#),
        ));
        assert!(Usage::of(&snap, "agy", &now()).at_limit());
        let copilot = Usage::of(&snap, "copilot", &now());
        assert!(copilot.at_limit());
        assert_eq!(
            copilot.limit_reason().as_deref(),
            Some("at 90% of its `orgCredits` window, which resets at an unknown time")
        );
    }

    #[test]
    fn a_stale_or_expired_account_is_unknown() {
        for (stale, expires) in [
            (true, FRESH),
            (false, "2026-12-08T12:00:00Z"),
            (false, "2026-12-08T12:05:00"),
        ] {
            let snap = snapshot(&format!(
                r#"{{"codex@a": {}}}"#,
                account(stale, expires, r#"{"weekly": {"utilization": 0.1}}"#)
            ));
            assert_eq!(
                Usage::of(&snap, "codex", &now()),
                Usage::Unknown,
                "{stale} {expires}"
            );
        }
    }

    #[test]
    fn no_entry_or_no_counted_utilization_is_unknown() {
        let snap = snapshot(&format!(
            r#"{{"codex@a": {}}}"#,
            account(
                false,
                FRESH,
                r#"{"spark": {"utilization": 0.1}, "credits": {"available": 3}}"#
            )
        ));
        assert_eq!(Usage::of(&snap, "codex", &now()), Usage::Unknown);
        assert_eq!(Usage::of(&snap, "claude", &now()), Usage::Unknown);
        assert_eq!(
            Usage::of(&Snapshot::Unavailable, "claude", &now()),
            Usage::Unknown
        );
    }

    #[test]
    fn a_stale_account_beside_a_fresh_one_is_unknown_unless_the_fresh_one_is_at_the_limit() {
        let low = snapshot(&format!(
            r#"{{"codex@a": {}, "codex@b": {}}}"#,
            account(true, FRESH, r#"{"weekly": {"utilization": 0.95}}"#),
            account(false, FRESH, r#"{"weekly": {"utilization": 0.1}}"#),
        ));
        assert_eq!(Usage::of(&low, "codex", &now()), Usage::Unknown);
        let high = snapshot(&format!(
            r#"{{"codex@a": {}, "codex@b": {}}}"#,
            account(true, FRESH, r#"{"weekly": {"utilization": 0.1}}"#),
            account(false, FRESH, r#"{"weekly": {"utilization": 0.92}}"#),
        ));
        assert!(Usage::of(&high, "codex", &now()).at_limit());
    }

    #[test]
    fn pi_is_not_applicable_and_never_runs_openusage() {
        let mut reader = Reader::new(Some(Path::new("/nonexistent/openusage")), now());
        assert_eq!(reader.usage("pi"), Usage::NotApplicable);
        assert_eq!(reader.usage("gpt"), Usage::Unknown);
        assert!(reader.snapshot.is_none());
        assert_eq!(
            Usage::NotApplicable.to_value(),
            json::loads(
                r#"{"state": "not_applicable", "used_percent": null, "window": null, "resets_at": null}"#,
                json::Options::default()
            )
            .expect("JSON")
        );
    }

    #[test]
    fn the_limit_is_ninety_percent_of_the_raw_utilization() {
        let at = |u: &str| {
            let snap = snapshot(&format!(
                r#"{{"codex@a": {}}}"#,
                account(
                    false,
                    FRESH,
                    &format!(r#"{{"weekly": {{"utilization": {u}}}}}"#)
                )
            ));
            Usage::of(&snap, "codex", &now()).at_limit()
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
