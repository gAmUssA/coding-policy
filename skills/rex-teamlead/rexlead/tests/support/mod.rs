//! Shared fixtures for the integration suites: scratch directories, the
//! records `team up` and `team spawn` write, and the CLI run in-process with
//! a fixed clock and counting nonces (the clock is never the wall clock).

// Dead code is allowed here only: each integration suite compiles its own copy of this module and uses only part of it.
#![allow(dead_code)]

use rexlead::context::Env;
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub const SESSION: &str = "session:01a1b968-0889-721b-bfeb-f94b8a6239b3";
/// test_team.py SENT: 2026-11-07T12:00:00Z.
pub const SENT: &str = "2026-11-07T12:00:00+00:00";

/// A directory removed when dropped; unique per test.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("rexlead-it-{}-{n}-{name}", std::process::id()));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear a stale scratch directory");
        }
        fs::create_dir_all(&dir).expect("create the scratch directory");
        Scratch(fs::canonicalize(&dir).expect("canonical scratch"))
    }

    pub fn home(&self) -> PathBuf {
        self.0.join("state")
    }

    pub fn env(&self) -> Env {
        Env::of([
            ("REX_TEAM_HOME", self.home().into_os_string()),
            ("HOME", self.0.join("home").into_os_string()),
        ])
    }

    pub fn record_path(&self, task: &str) -> PathBuf {
        self.home().join(format!("{task}.json"))
    }

    /// Writes `record` as `<task>.json`, compact as `json.dumps` writes it.
    pub fn put(&self, task: &str, record: &Value) {
        fs::create_dir_all(self.home()).expect("home");
        fs::write(self.record_path(task), json::dumps(record)).expect("write the record");
    }

    pub fn put_text(&self, task: &str, text: &str) {
        fs::create_dir_all(self.home()).expect("home");
        fs::write(self.record_path(task), text).expect("write the record");
    }

    pub fn state(&self, task: &str) -> Value {
        let text = fs::read_to_string(self.record_path(task)).expect("read the record");
        json::loads(&text, json::Options::default()).expect("the record is JSON")
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write a fixture file");
        path
    }

    /// The CLI at `now`, in-process: (exit code, stdout JSON or Null, stderr envelope or Null, stderr text).
    pub fn cli_at(&self, now: &str, argv: &[&str]) -> (u8, Value, Value, String) {
        let now = Stamp::parse(now).expect("fixed clock");
        let argv: Vec<OsString> = argv.iter().map(OsString::from).collect();
        let mut counter = 0xA11CE_u64;
        let outcome = rexlead::run_with(
            &argv,
            &self.env(),
            Box::new(move || now),
            Box::new(move || {
                counter += 1;
                format!("{counter:016x}")
            }),
        );
        let out = if outcome.stdout.is_empty() {
            Value::Null
        } else {
            json::loads(&outcome.stdout, json::Options::default()).expect("stdout is JSON")
        };
        let last = outcome.stderr.lines().last().unwrap_or_default();
        let err = if last.starts_with('{') {
            json::loads(last, json::Options::default()).expect("the envelope is JSON")
        } else {
            Value::Null
        };
        (outcome.code, out, err, outcome.stderr)
    }

    pub fn cli(&self, argv: &[&str]) -> (u8, Value, Value, String) {
        self.cli_at(SENT, argv)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.0) {
            eprintln!("warning: could not remove {}: {err}", self.0.display());
        }
    }
}

/// `value[path[0]][path[1]]…`.
pub fn at<'a>(value: &'a Value, path: &[&str]) -> &'a Value {
    let mut here = value;
    for key in path {
        here = match here {
            Value::Object(o) => o.get(key).unwrap_or(&Value::Null),
            Value::Array(a) => key
                .parse::<usize>()
                .ok()
                .and_then(|i| a.get(i))
                .unwrap_or(&Value::Null),
            _ => &Value::Null,
        };
    }
    here
}

pub fn code(err: &Value) -> &str {
    at(err, &["error", "code"]).as_str().unwrap_or_default()
}

pub fn message(err: &Value) -> &str {
    at(err, &["error", "message"]).as_str().unwrap_or_default()
}

/// A JSON value from its text.
pub fn j(text: &str) -> Value {
    json::loads(text, json::Options::default()).expect("fixture JSON")
}

/// The worker `team spawn --role dev --agent claude --model haiku` records.
pub fn dev_worker() -> Value {
    j(
        r#"{"agent": "claude", "model": "haiku", "effort": null, "allow_all": true, "window": "window:dev", "block": "block:dev",
          "worktree": "/w/t1-dev", "branch": "team/t1-dev", "commit": "c0ffee", "dispatches": [], "check": null}"#,
    )
}

/// The record `team up --task t1` and one `spawn` write, schema 12.
pub fn spawned(task: &str, repo: &Path) -> Value {
    let mut record = j(&format!(
        r#"{{"schema_version": 12, "task": "{task}", "repo": {}, "base": "b45e", "session": "{SESSION}", "workers": {{}},
            "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": null, "retros": []}}"#,
        json::string(&repo.display().to_string())
    ));
    if let Some(workers) = record
        .as_object_mut()
        .and_then(|r| r.get_mut("workers"))
        .and_then(Value::as_object_mut)
    {
        workers.insert("dev", dev_worker());
    }
    record
}

/// Sets `record[path...] = value`, creating nothing.
pub fn set(record: &mut Value, path: &[&str], value: Value) {
    let (last, parents) = path.split_last().expect("a path");
    let mut here = record;
    for key in parents {
        here = here
            .as_object_mut()
            .and_then(|o| o.get_mut(key))
            .expect("an existing parent");
    }
    here.as_object_mut()
        .expect("an object")
        .insert(*last, value);
}

/// Removes `record[path...]`.
pub fn del(record: &mut Value, path: &[&str]) {
    let (last, parents) = path.split_last().expect("a path");
    let mut here = record;
    for key in parents {
        here = here
            .as_object_mut()
            .and_then(|o| o.get_mut(key))
            .expect("an existing parent");
    }
    here.as_object_mut().expect("an object").remove(last);
}

/// `record` as schema `version`, without every field a later version added.
pub fn as_version(record: &Value, version: i64) -> Value {
    let mut old = record.clone();
    set(&mut old, &["schema_version"], Value::int(version));
    let removals: &[(i64, &str)] = &[
        (8, "retros"),
        (7, "lead_session"),
        (6, "attention"),
        (6, "stows"),
        (5, "ledger"),
        (4, "diagnoses"),
    ];
    for (since, field) in removals {
        if version < *since {
            del(&mut old, &[field]);
        }
    }
    let roles: Vec<String> = at(&old, &["workers"])
        .as_object()
        .map_or(Vec::new(), |w| w.keys().map(|k| k.to_lossy()).collect());
    for role in roles {
        if version < 9 {
            del(&mut old, &["workers", &role, "allow_all"]);
        }
        if version < 2 {
            del(&mut old, &["workers", &role, "check"]);
        }
    }
    old
}

/// The hex SHA-256 of `bytes`.
pub fn sha256(bytes: &[u8]) -> String {
    rexlead::records::sha256_hex(bytes)
}

/// Writes an executable through a `sh` child, so no descriptor open for
/// writing on it lives in this process for a sibling test's fork to inherit:
/// that would make its exec fail with ETXTBSY.
pub fn install_script(path: &Path, text: &str) {
    use std::io::Write;
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .stdin(std::process::Stdio::piped())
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
