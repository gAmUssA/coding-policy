//! Shared fixtures for the integration suites: scratch directories, the
//! records `team up` and `team spawn` write, and the CLI run in-process with
//! a fixed clock and counting nonces (the clock is never the wall clock).

use rexlead::context::Env;
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[allow(dead_code)] // not every suite that mounts this module uses it
pub const SESSION: &str = "session:01a1b968-0889-721b-bfeb-f94b8a6239b3";
/// test_team.py SENT: 2026-11-07T12:00:00Z.
#[allow(dead_code)] // not every suite that mounts this module uses it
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

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn home(&self) -> PathBuf {
        self.0.join("state")
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn env(&self) -> Env {
        Env::of([
            ("REX_TEAM_HOME", self.home().into_os_string()),
            ("HOME", self.0.join("home").into_os_string()),
        ])
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn record_path(&self, task: &str) -> PathBuf {
        self.home().join(format!("{task}.json"))
    }

    /// Writes `record` as `<task>.json`, compact as `json.dumps` writes it.
    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn put(&self, task: &str, record: &Value) {
        fs::create_dir_all(self.home()).expect("home");
        fs::write(self.record_path(task), json::dumps(record)).expect("write the record");
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn put_text(&self, task: &str, text: &str) {
        fs::create_dir_all(self.home()).expect("home");
        fs::write(self.record_path(task), text).expect("write the record");
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn state(&self, task: &str) -> Value {
        let text = fs::read_to_string(self.record_path(task)).expect("read the record");
        json::loads(&text, json::Options::default()).expect("the record is JSON")
    }

    #[allow(dead_code)] // not every suite that mounts this module uses it
    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("write a fixture file");
        path
    }

    /// The CLI at `now`, in-process: (exit code, stdout JSON or Null, stderr envelope or Null, stderr text).
    #[allow(dead_code)] // not every suite that mounts this module uses it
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

    #[allow(dead_code)] // not every suite that mounts this module uses it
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
#[allow(dead_code)] // not every suite that mounts this module uses it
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

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn code(err: &Value) -> &str {
    at(err, &["error", "code"]).as_str().unwrap_or_default()
}

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn message(err: &Value) -> &str {
    at(err, &["error", "message"]).as_str().unwrap_or_default()
}

/// A JSON value from its text.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn j(text: &str) -> Value {
    json::loads(text, json::Options::default()).expect("fixture JSON")
}

/// The worker `team spawn --role dev --agent claude --model haiku` records.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn dev_worker() -> Value {
    j(
        r#"{"agent": "claude", "model": "haiku", "effort": null, "allow_all": true, "launch_mode": "allow-all", "window": "window:dev", "block": "block:dev",
          "worktree": "/w/t1-dev", "branch": "team/t1-dev", "commit": "c0ffee", "dispatches": [], "check": null}"#,
    )
}

/// The record `team up --task t1` and one `spawn` write, schema 16.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn spawned(task: &str, repo: &Path) -> Value {
    let mut record = j(&format!(
        r#"{{"schema_version": 16, "prior_fixes": null, "task": "{task}", "repo": {}, "base": "b45e", "session": "{SESSION}", "workers": {{}},
            "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": null, "retros": [], "title": null}}"#,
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
#[allow(dead_code)] // not every suite that mounts this module uses it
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
#[allow(dead_code)] // not every suite that mounts this module uses it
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
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn as_version(record: &Value, version: i64) -> Value {
    let mut old = record.clone();
    set(&mut old, &["schema_version"], Value::int(version));
    let removals: &[(i64, &str)] = &[
        (16, "prior_fixes"),
        (16, "legacy_fixes"),
        (14, "title"),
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
        if version < 13 {
            del(&mut old, &["workers", &role, "launch_mode"]);
        }
        if version < 2 {
            del(&mut old, &["workers", &role, "check"]);
        }
    }
    old
}

/// The hex SHA-256 of `bytes`.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn sha256(bytes: &[u8]) -> String {
    rexlead::records::sha256_hex(bytes)
}

/// Writes an executable through a `sh` child, so no descriptor open for
/// writing on it lives in this process for a sibling test's fork to inherit:
/// that would make its exec fail with ETXTBSY.
#[allow(dead_code)] // not every suite that mounts this module uses it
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

/// The repository root above this crate.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository root")
        .to_path_buf()
}

#[allow(dead_code)] // not every suite that mounts this module uses it
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("list") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn private(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
}

/// An installed plugin at `<root>/installed plugin` (a path holding a space):
/// the crate's build inputs, the real `build-rexlead.sh`, and each named
/// `hooks/` script at mode 0644, with this build's `rexlead` and `rexlead-stop`
/// placed private in the cache entry under `home` that the bootstrap's own
/// key function names, so `build-rexlead.sh --locate` finds them warm.
#[allow(dead_code)] // not every suite that mounts this module uses it
pub fn installed_plugin(root: &Path, home: &Path, hooks: &[&str]) -> PathBuf {
    let crate_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let plugin = root.join("installed plugin");
    let skill = plugin.join("skills/rex-teamlead");
    let crate_name = crate_dir
        .file_name()
        .expect("crate dir name")
        .to_os_string();
    let copied = skill.join(&crate_name);
    fs::create_dir_all(&copied).expect("crate copy");
    for file in ["Cargo.toml", "Cargo.lock"] {
        fs::copy(crate_dir.join(file), copied.join(file)).expect("manifest");
    }
    copy_tree(&crate_dir.join("src"), &copied.join("src"));
    fs::copy(
        repo().join("skills/rex-teamlead/build-rexlead.sh"),
        skill.join("build-rexlead.sh"),
    )
    .expect("bootstrap");
    fs::create_dir_all(plugin.join("hooks")).expect("hooks");
    for hook in hooks {
        let installed = plugin.join("hooks").join(hook);
        fs::copy(repo().join("hooks").join(hook), &installed).expect("hook");
        private(&installed, 0o644);
    }
    fs::create_dir_all(home).expect("home");
    let key = std::process::Command::new("bash")
        .args([
            "-c",
            r#"source "$1/build-rexlead.sh" && src="$1/$2" && files="$(source_files "$src")" && source_key "$src" "$files""#,
            "_",
        ])
        .arg(&skill)
        .arg(&crate_name)
        .output()
        .expect("bash");
    assert!(key.status.success(), "the bootstrap's key function failed");
    let key = String::from_utf8(key.stdout).expect("utf-8");
    let base = home.join("Library/Caches/coding-policy");
    let entry = base.join(format!("rexlead/arm64-{}", key.trim()));
    fs::create_dir_all(&entry).expect("entry");
    for dir in [
        home.join("Library/Caches"),
        base.clone(),
        base.join("rexlead"),
        entry.clone(),
    ] {
        private(&dir, 0o700);
    }
    for (name, built) in [
        ("rexlead-stop", env!("CARGO_BIN_EXE_rexlead-stop")),
        ("rexlead", env!("CARGO_BIN_EXE_rexlead")),
    ] {
        fs::copy(built, entry.join(name)).expect("binary");
        private(&entry.join(name), 0o700);
    }
    plugin
}
