//! The Stop gate as each published manifest registers it, end to end: the
//! real `hooks/rex-team-stop.sh` at mode 0644 in a copied plugin whose path
//! holds a space, the real `build-rexlead.sh --locate`, and this build's
//! `rexlead` and `rexlead-stop` placed in the cache entry the bootstrap's
//! own key function names. Ported from test_supervision_hook.py Registered.
//! Runs on macOS on Apple Silicon only, the one platform the bootstrap serves.

mod support;

use rexlead::json::{self, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use support::{Scratch, at};

const LEAD: &str = "session:01a1b968-0000-7000-8000-000000000001";
const EARLY: &str = "2026-11-07T12:00:00+00:00";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(3)
        .expect("the repository root")
        .to_path_buf()
}

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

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

fn private(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("chmod");
}

struct Installed {
    scratch: Scratch,
    plugin: PathBuf,
    home: PathBuf,
    project: PathBuf,
}

impl Installed {
    fn new(name: &str) -> Installed {
        let scratch = Scratch::new(name);
        let plugin = scratch.0.join("installed plugin");
        let skill = plugin.join("skills/rex-teamlead");
        let crate_name = crate_dir()
            .file_name()
            .expect("crate dir name")
            .to_os_string();
        let copied = skill.join(&crate_name);
        fs::create_dir_all(&copied).expect("crate copy");
        for file in ["Cargo.toml", "Cargo.lock"] {
            fs::copy(crate_dir().join(file), copied.join(file)).expect("manifest");
        }
        copy_tree(&crate_dir().join("src"), &copied.join("src"));
        fs::copy(
            repo().join("skills/rex-teamlead/build-rexlead.sh"),
            skill.join("build-rexlead.sh"),
        )
        .expect("bootstrap");
        fs::create_dir_all(plugin.join("hooks")).expect("hooks");
        let hook = plugin.join("hooks/rex-team-stop.sh");
        fs::copy(repo().join("hooks/rex-team-stop.sh"), &hook).expect("hook");
        private(&hook, 0o644);
        let home = scratch.0.join("home");
        fs::create_dir_all(&home).expect("home");
        let project = scratch.0.join("project");
        fs::create_dir_all(&project).expect("project");
        let installed = Installed {
            scratch,
            plugin,
            home,
            project,
        };
        installed.place_binaries(&skill, &crate_name);
        installed
    }

    /// This build's binaries in the entry `build-rexlead.sh`'s own key names, private as it requires.
    fn place_binaries(&self, skill: &Path, crate_name: &std::ffi::OsStr) {
        let key = Command::new("bash")
            .args([
                "-c",
                r#"source "$1/build-rexlead.sh" && src="$1/$2" && files="$(source_files "$src")" && source_key "$src" "$files""#,
                "_",
            ])
            .arg(skill)
            .arg(crate_name)
            .output()
            .expect("bash");
        assert!(key.status.success(), "the bootstrap's key function failed");
        let key = String::from_utf8(key.stdout).expect("utf-8");
        let base = self.home.join("Library/Caches/coding-policy");
        let entry = base.join(format!("rexlead/arm64-{}", key.trim()));
        fs::create_dir_all(&entry).expect("entry");
        for dir in [
            self.home.join("Library/Caches"),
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
    }

    fn state(&self) -> PathBuf {
        self.scratch.home()
    }

    /// One v7 task bound to LEAD with one developer dispatch, delivered or not.
    fn write(&self, delivered: bool) {
        let report = self.scratch.0.join("r.md");
        if delivered {
            fs::write(&report, "task-nonce: n1\n").expect("report");
        }
        let record = support::j(&format!(
            r#"{{"schema_version": 7, "task": "t1", "repo": "/r", "base": "b", "session": "session:team",
                "workers": {{"dev": {{"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c",
                  "dispatches": [{{"nonce": "n1", "report": {}, "sent_at": "{EARLY}"}}]}}}},
                "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": "{LEAD}"}}"#,
            json::string(&report.display().to_string())
        ));
        fs::create_dir_all(self.state()).expect("state");
        fs::write(self.state().join("t1.json"), json::dumps(&record)).expect("record");
    }

    /// Every registration of rex-team-stop.sh: (where, the command line to run with `sh -c`).
    fn registrations(&self) -> Vec<(String, String)> {
        let plugin = self.plugin.display().to_string();
        let read = |path: &str| -> Value {
            json::loads(
                &fs::read_to_string(repo().join(path)).expect("manifest"),
                json::Options::default(),
            )
            .expect("JSON")
        };
        let mut found = Vec::new();
        let mut collect = |groups: &Value, variable: &str, label: &str| {
            let mut hits = Vec::new();
            for group in groups.as_array().expect("hook groups") {
                for item in at(group, &["hooks"]).as_array().expect("hooks") {
                    if !json::dumps(item).contains("rex-team-stop.sh") {
                        continue;
                    }
                    let mut line = at(item, &["command"])
                        .as_str()
                        .expect("command")
                        .to_string();
                    for arg in at(item, &["args"]).as_array().into_iter().flatten() {
                        let arg = arg.as_str().expect("arg").replace(variable, &plugin);
                        line.push_str(&format!(" '{}'", arg.replace('\'', r"'\''")));
                    }
                    hits.push((label.to_string(), line.replace(variable, &plugin)));
                }
            }
            assert_eq!(hits.len(), 1, "{label} registers the gate once");
            found.extend(hits);
        };
        let manifest = read(".tessl-plugin/plugin.json");
        for agent in ["claude-code", "codex"] {
            collect(
                at(&manifest, &["nativeHooks", agent, "Stop"]),
                "${TESSL_PLUGIN_DIR}",
                agent,
            );
        }
        let portable = read("hooks/hooks.json");
        collect(
            at(&portable, &["hooks", "Stop"]),
            "${PLUGIN_ROOT}",
            "hooks.json",
        );
        found
    }

    fn run(&self, line: &str, path: &str) -> Output {
        let mut child = Command::new("sh")
            .args(["-c", line])
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.home)
            .env("REX_SESSION", LEAD)
            .env("REX_TEAM_HOME", self.state())
            .current_dir(&self.project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("sh");
        {
            use std::io::Write;
            let mut stdin = child.stdin.take().expect("stdin");
            stdin.write_all(b"{}").expect("the Stop JSON");
        }
        child.wait_with_output().expect("the hook exits")
    }
}

fn system_path() -> String {
    std::env::var("PATH").unwrap_or_default()
}

fn decision(out: &Output) -> String {
    let text = String::from_utf8_lossy(&out.stdout);
    let value = json::loads(text.trim(), json::Options::default()).unwrap_or(Value::Null);
    at(&value, &["decision"])
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// test_supervision_hook.py Registered.test_every_registration_blocks_a_bound_lead_with_an_open_worker
#[test]
fn test_every_registration_blocks_a_bound_lead_with_an_open_worker() {
    let i = Installed::new("reg-blocks");
    i.write(false);
    for (agent, line) in i.registrations() {
        let out = i.run(&line, &system_path());
        assert_eq!(
            (out.status.code(), decision(&out).as_str()),
            (Some(0), "block"),
            "{agent}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(String::from_utf8_lossy(&out.stdout).contains("no delivered report from dev"));
    }
}

/// test_supervision_hook.py Registered.test_every_registration_lets_a_lead_with_nothing_open_stop
#[test]
fn test_every_registration_lets_a_lead_with_nothing_open_stop() {
    let i = Installed::new("reg-allows");
    i.write(true);
    for (agent, line) in i.registrations() {
        let out = i.run(&line, &system_path());
        assert_eq!(
            (out.status.code(), out.stdout.as_slice()),
            (Some(0), b"".as_slice()),
            "{agent}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// test_supervision_hook.py Registered.test_a_file_in_the_project_directory_named_like_an_imported_module_never_runs,
/// for a hook that imports nothing: the project's own tools named like the ones the hook runs never run.
#[test]
fn test_a_file_in_the_project_directory_named_like_a_tool_the_hook_runs_never_runs() {
    let i = Installed::new("reg-decoys");
    i.write(false);
    let ran = i.scratch.0.join("decoy-ran");
    for name in [
        "build-rexlead.sh",
        "rexlead-stop",
        "cargo",
        "rex-team-stop.sh",
    ] {
        let decoy = i.project.join(name);
        fs::write(
            &decoy,
            format!("#!/bin/sh\ntouch {}\necho shadowed\n", ran.display()),
        )
        .expect("decoy");
        private(&decoy, 0o755);
    }
    let path = format!(".:{}:{}", i.project.display(), system_path());
    for (agent, line) in i.registrations() {
        let out = i.run(&line, &path);
        assert_eq!(decision(&out), "block", "{agent}");
        assert!(
            !String::from_utf8_lossy(&out.stdout).contains("shadowed") && !ran.exists(),
            "{agent}: a project file ran"
        );
    }
}

/// Every path and file under `root` with its size and modification time.
fn snapshot(root: &Path) -> Vec<(PathBuf, u64, i128)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("list").filter_map(Result::ok) {
            let info = fs::symlink_metadata(entry.path()).expect("lstat");
            let modified = info
                .modified()
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos() as i128);
            out.push((entry.path(), info.len(), modified));
            if info.is_dir() {
                stack.push(entry.path());
            }
        }
    }
    out.sort();
    out
}

/// test_supervision_hook.py Registered.test_the_hook_leaves_no_bytecode_cache_in_the_installed_tree,
/// widened to anything: the hook writes nothing into the installed plugin or the build cache.
#[test]
fn test_the_hook_writes_nothing_into_the_installed_tree_or_the_cache() {
    let i = Installed::new("reg-readonly");
    i.write(false);
    let plugin = snapshot(&i.plugin);
    let cache = snapshot(&i.home);
    let (_, line) = i.registrations().remove(0);
    let out = i.run(&line, &system_path());
    assert_eq!(decision(&out), "block");
    assert_eq!(snapshot(&i.plugin), plugin);
    assert_eq!(snapshot(&i.home), cache);
}
