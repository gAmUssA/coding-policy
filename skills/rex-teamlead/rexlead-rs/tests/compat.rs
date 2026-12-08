//! Cross-language compatibility: Python `rexlead` (the live implementation)
//! and the Rust port read and write the same task records and take the same
//! locks. Each case runs both languages as separate processes on identical
//! fixtures and compares exit codes, stdout, stderr and the files left.
//!
//! Needs Python 3.11+: `$REXLEAD_TEST_PYTHON`, else the first 3.11+ of
//! `python3.13`, `python3.12`, `python3.11`, `python3` on PATH. A missing or
//! older interpreter fails the suite with the fix, never skips it.
//! Rust runs through `examples/driver.rs` (fixed clock, test-only).

mod support;

use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use support::{Scratch, at, j};

const NOW: &str = "2026-12-07T14:32:05+00:00";

/// Runs `team.main` with a fixed clock, as the Rust driver's `cli` does.
const PY_CLI: &str = "import sys, datetime as dt\nfrom rexlead import team\nnow = dt.datetime.fromisoformat(sys.argv[1])\nsys.exit(team.main(sys.argv[2:], now=lambda: now))\n";

fn python() -> PathBuf {
    let candidate = std::env::var_os("REXLEAD_TEST_PYTHON")
        .map_or_else(|| PathBuf::from("python3"), PathBuf::from);
    let probe = Command::new(&candidate)
        .args(["-c", "import sys; print(sys.version_info >= (3, 11))"])
        .output();
    match probe {
        Ok(out) if String::from_utf8_lossy(&out.stdout).trim() == "True" => candidate,
        _ => panic!(
            "the compatibility suite needs Python 3.11+: set REXLEAD_TEST_PYTHON to one, or run through `uv run --no-project --python '>=3.11'` so python3 is it"
        ),
    }
}

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits in the skill")
        .to_path_buf()
}

/// `examples/driver`, which `cargo test` builds beside this test's profile directory.
fn driver() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable");
    exe.ancestors()
        .map(|dir| dir.join("examples").join("driver"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("examples/driver is not built near {} — run `cargo test` (it builds the examples) or `cargo build --examples` first", exe.display()))
}

struct Pair {
    scratch: Scratch,
    python: PathBuf,
    driver: PathBuf,
}

/// One side's world: its own REX_TEAM_HOME under the scratch directory.
impl Pair {
    fn new(name: &str) -> Pair {
        Pair {
            scratch: Scratch::new(name),
            python: python(),
            driver: driver(),
        }
    }

    fn home(&self, side: &str) -> PathBuf {
        let home = self.scratch.0.join(side);
        fs::create_dir_all(&home).expect("home");
        home
    }

    fn env(&self, command: &mut Command, home: &Path, extra: &[(&str, &str)]) {
        command
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("HOME", self.scratch.0.join("user"))
            .env("REX_TEAM_HOME", home)
            .env("PYTHONPATH", skill_dir())
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("LC_ALL", "C.UTF-8");
        for (k, v) in extra {
            command.env(k, v);
        }
    }

    fn py(&self, home: &Path, args: &[&str], extra: &[(&str, &str)]) -> Command {
        let mut command = Command::new(&self.python);
        command.arg("-P").args(args);
        self.env(&mut command, home, extra);
        command
    }

    fn rs(&self, home: &Path, args: &[&str], extra: &[(&str, &str)]) -> Command {
        let mut command = Command::new(&self.driver);
        command.args(args);
        self.env(&mut command, home, extra);
        command
    }

    fn py_cli(&self, home: &Path, argv: &[&str]) -> Output {
        let mut args = vec!["-c", PY_CLI, NOW];
        args.extend_from_slice(argv);
        self.py(home, &args, &[]).output().expect("run python")
    }

    fn rs_cli(&self, home: &Path, argv: &[&str]) -> Output {
        let mut args = vec!["cli", NOW];
        args.extend_from_slice(argv);
        self.rs(home, &args, &[]).output().expect("run the driver")
    }

    /// The same command in both languages, each on a fresh copy of the same home at the same path: outputs and files must match.
    fn same(&self, name: &str, setup: impl Fn(&Path), argv: &[&str]) {
        let home = self.home(name);
        let run = |python: bool| {
            writable(&home);
            fs::remove_dir_all(&home).expect("clear the home");
            fs::create_dir_all(&home).expect("home");
            setup(&home);
            let out = if python {
                self.py_cli(&home, argv)
            } else {
                self.rs_cli(&home, argv)
            };
            let shown = (
                out.status.code(),
                String::from_utf8_lossy(&out.stdout).into_owned(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            );
            (shown, files(&home))
        };
        let (python, rust) = (run(true), run(false));
        writable(&home);
        assert_eq!(python.0, rust.0, "{name}: {argv:?}");
        assert_eq!(python.1, rust.1, "{name}: the files each side left");
    }
}

/// Restores write permission under `home`, which a failure case may have removed.
fn writable(home: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut stack = vec![home.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).is_err() {
            continue; // not there yet: nothing to restore
        }
        stack.extend(
            fs::read_dir(&dir)
                .into_iter()
                .flatten()
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir()),
        );
    }
}

/// Every regular file under `home` by relative path, with its bytes; lock files are empty either way.
fn files(home: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![home.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("list").filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path
                    .strip_prefix(home)
                    .expect("inside")
                    .display()
                    .to_string();
                out.push((relative, fs::read(&path).unwrap_or_default()));
            }
        }
    }
    out.sort();
    out
}

/// A record of `version` whose every level carries keys no writer knows, plus Python-only JSON corners.
fn rich_record(version: i64) -> String {
    let mut record = support::as_version(&support::spawned("t1", Path::new("/r")), version);
    support::set(
        &mut record,
        &["x-top"],
        j(
            r#"{"é": [1.5, 1e16, -0.0, 12345678901234567890123, "\udcff", "😀"], "deep": [[[{"k": null}]]]}"#,
        ),
    );
    support::set(
        &mut record,
        &["workers", "dev", "x-worker"],
        j(r#"{"n": 1e-7, "big": -99999999999999999999}"#),
    );
    let dispatch = format!(
        r#"[{{"nonce": "n", "report": "/r", "sent_at": "{}", "x-dispatch": true}}]"#,
        support::SENT
    );
    support::set(&mut record, &["workers", "dev", "dispatches"], j(&dispatch));
    let text = json::dumps(&record);
    // A repeated key: Python keeps the first position and the last value.
    text.replacen(
        "\"base\": \"b45e\"",
        "\"base\": \"first\", \"base\": \"b45e\"",
        1,
    )
}

fn put(home: &Path, task: &str, text: &str) {
    fs::write(home.join(format!("{task}.json")), text).expect("record");
}

/// Python writes every version 1 to 12; Rust reads and migrates it; both leave the same bytes and answer the same.
#[test]
fn rust_migrates_every_python_version_byte_identically() {
    let pair = Pair::new("migrate");
    for version in 1..=12 {
        let text = rich_record(version);
        for command in ["ledger", "attention"] {
            pair.same(
                &format!("v{version}-{command}"),
                |home| put(home, "t1", &text),
                &[command, "--task", "t1"],
            );
        }
    }
}

/// A record Rust wrote (by migrating it) is one Python reads as valid and current.
#[test]
fn python_reads_every_record_rust_wrote() {
    let pair = Pair::new("readback");
    let home = pair.home("rs");
    let check = "import sys, json\nfrom rexlead import team\nstore = team.Store(sys.argv[1])\nrecord, version = store._read('t1')\nprint(json.dumps([version, team.invalid(record, version)]))\n";
    for version in 1..=11 {
        put(&home, "t1", &rich_record(version));
        let migrated = pair.rs_cli(&home, &["ledger", "--task", "t1"]);
        assert_eq!(
            migrated.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&migrated.stderr)
        );
        let out = pair
            .py(&home, &["-c", check, &home.display().to_string()], &[])
            .output()
            .expect("python");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "[12, null]",
            "version {version}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let record = json::loads(
            &fs::read_to_string(home.join("t1.json")).expect("read"),
            json::Options::default(),
        )
        .expect("JSON");
        assert_eq!(
            at(&record, &["x-top", "é", "4"])
                .as_text()
                .map(|t| t.code_points()),
            Some(vec![0xDCFF]),
            "version {version}"
        );
    }
}

/// The record commands answer byte for byte as Python does, failures included.
#[test]
fn record_commands_answer_as_python_does() {
    let pair = Pair::new("commands");
    let note_dir = pair.scratch.0.join("notes");
    fs::create_dir_all(&note_dir).expect("notes");
    let note = note_dir.join("s1.md");
    fs::write(&note, "handoff é\n").expect("note");
    let retro = note_dir.join("r1.md");
    fs::write(&retro, "schema_version: 1\n\n# Retro\n").expect("retro");
    let mut full = support::spawned("t1", Path::new("/r"));
    support::set(
        &mut full,
        &["stows"],
        j(&format!(
            r#"[{{"id": "s1", "path": {}, "sha256": "{}", "at": "{}"}}]"#,
            json::string(&note.display().to_string()),
            support::sha256("handoff é\n".as_bytes()),
            support::SENT
        )),
    );
    support::set(
        &mut full,
        &["retros"],
        j(&format!(
            r#"[{{"id": "r1", "path": {}, "sha256": "{}", "at": "{}", "covers": {{"ledger": 0, "diagnoses": 0, "attention": 1, "stows": 1, "workers": 1}}}}]"#,
            json::string(&retro.display().to_string()),
            support::sha256(b"schema_version: 1\n\n# Retro\n"),
            support::SENT
        )),
    );
    support::set(
        &mut full,
        &["attention"],
        j(&format!(
            r#"[{{"id": "a1", "kind": "stall", "role": "dev", "detail": "dé", "opened_at": "{0}", "resolved_at": null, "resolution": null}},
            {{"id": "a2", "kind": "error", "role": "dev", "detail": "e", "opened_at": "{0}", "resolved_at": "{0}", "resolution": "ok"}}]"#,
            support::SENT
        )),
    );
    support::set(
        &mut full,
        &["ledger"],
        j(&format!(
            r#"[{{"event": "package", "at": "{}", "candidate": "c", "package": "/p"}}]"#,
            support::SENT
        )),
    );
    let text = json::dumps(&full);
    let cases: &[&[&str]] = &[
        &["attention", "--task", "t1"],
        &["attention", "--task", "t1", "--all"],
        &["ledger", "--task", "t1"],
        &["retros", "--task", "t1"],
        &["retros", "--task", "t1", "--id", "r1"],
        &["retros", "--task", "t1", "--id", "r9"],
        &["resume", "--task", "t1"],
        &["resume", "--task", "t1", "--id", "s1"],
        &["resume", "--task", "t1", "--id", ""],
        &["ledger", "--task", "t2"],
        &["ledger", "--task", "Bad"],
        &["status", "--task", "t1"],
    ];
    for (n, argv) in cases.iter().enumerate() {
        if argv[0] == "status" {
            continue; // status needs a live Rex: it stays Python's until the session port.
        }
        pair.same(&format!("cmd{n}"), |home| put(home, "t1", &text), argv);
    }
    let broken: &[(&str, &str)] = &[
        ("notjson", "{"),
        ("bom", "\u{feff}{}"),
        ("array", "[]"),
        ("newer", r#"{"schema_version": 99999999999999999999999}"#),
        ("string", r#"{"schema_version": "1"}"#),
        ("float", r#"{"schema_version": 12.0}"#),
        (
            "other-task",
            &text.replace("\"task\": \"t1\"", "\"task\": \"t\\u00e9\""),
        ),
        ("deep", &format!("{}{}", "[".repeat(9999), "]".repeat(9999))),
    ];
    for (name, body) in broken {
        pair.same(
            &format!("broken-{name}"),
            |home| put(home, "t1", body),
            &["ledger", "--task", "t1"],
        );
    }
}

/// The board answers byte for byte as Python's, from the same records and settings.
#[test]
fn board_answers_as_python_does() {
    let pair = Pair::new("board");
    let repo = pair.scratch.0.join("proj");
    fs::create_dir_all(&repo).expect("repo");
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    };
    git(&["init", "-q", "-b", "main"]);
    git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@example.com",
        "commit",
        "-q",
        "--allow-empty",
        "-m",
        "init",
    ]);
    let repo = fs::canonicalize(&repo)
        .expect("canonical")
        .display()
        .to_string();
    let mut one = support::spawned("t1", Path::new(&repo));
    support::set(
        &mut one,
        &["workers", "dev", "dispatches"],
        j(&format!(
            r#"[{{"nonce": "n", "report": "/r", "sent_at": "{}"}}]"#,
            support::SENT
        )),
    );
    let two = support::as_version(&support::spawned("t2", Path::new(&repo)), 9);
    let setup = |home: &Path| {
        put(home, "t1", &json::dumps(&one));
        put(home, "t2", &json::dumps(&two));
        put(home, "t3", "{\"a\": 1, \"a\": 2}");
        put(home, "Bad", "{}");
    };
    for width in ["40", "80", "123"] {
        pair.same(
            &format!("board-{width}"),
            setup,
            &["board", "--width", width],
        );
    }
    pair.same("board-project", setup, &["board", "--project", &repo]);
}

/// The Stop gate answers as Python's for bound, unbound, unreadable and malformed records.
#[test]
fn the_stop_gate_answers_as_python_does() {
    let pair = Pair::new("stop");
    let lead = "session:lead-1";
    let missing = pair.scratch.0.join("missing.md").display().to_string();
    let cases: Vec<(&str, String, bool)> = vec![
        (
            "pending",
            format!(
                r#"{{"schema_version": 7, "task": "t1", "lead_session": "{lead}", "workers": {{"dev": {{"dispatches": [{{"nonce": "n", "report": {}, "sent_at": "{}"}}]}}}}}}"#,
                json::string(&missing),
                support::SENT
            ),
            false,
        ),
        ("unreadable", "{".to_string(), true),
        (
            "workers-list",
            format!(
                r#"{{"schema_version": 12, "task": "t1", "lead_session": "{lead}", "workers": [1]}}"#
            ),
            true,
        ),
        (
            "naive",
            format!(
                r#"{{"schema_version": 12, "task": {{"x": 1.5}}, "lead_session": "{lead}", "workers": {{"dev": {{"dispatches": [{{"nonce": "n", "report": {}, "sent_at": "2026-11-07T12:00:00"}}]}}}}, "attention": [{{"opened_at": "{}"}}]}}"#,
                json::string(&missing),
                support::SENT
            ),
            true,
        ),
        ("deep", "[".repeat(20000), true),
        (
            "newer",
            r#"{"schema_version": 13, "lead_session": "session:lead-1"}"#.to_string(),
            false,
        ),
    ];
    for (name, body, mark) in cases {
        let run = |side: &str| -> (String, String) {
            let home = pair.home(&format!("stop-{name}-{side}"));
            put(&home, "t1", &body);
            if mark {
                fs::create_dir_all(home.join("leads")).expect("leads");
                fs::write(home.join("leads").join("lead-1"), "schema_version: 1\n")
                    .expect("marker");
            }
            let mut command = if side == "py" {
                pair.py(
                    &home,
                    &["-m", "rexlead.supervision_hook"],
                    &[("REX_SESSION", lead)],
                )
            } else {
                pair.rs(&home, &["stop"], &[("REX_SESSION", lead)])
            };
            let mut child = command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn");
            child
                .stdin
                .take()
                .expect("stdin")
                .write_all(b"{}")
                .expect("write stdin");
            let out = child.wait_with_output().expect("wait");
            assert_eq!(out.status.code(), Some(0), "{name} {side}");
            (
                String::from_utf8_lossy(&out.stdout).into_owned(),
                String::from_utf8_lossy(&out.stderr).into_owned(),
            )
        };
        assert_eq!(run("py"), run("rs"), "{name}");
    }
}

fn wait_for(path: &Path, child: &mut Child) {
    // The holder creates `path` once it holds the lock; a holder that exits first has failed.
    loop {
        if path.exists() {
            return;
        }
        if let Some(status) = child.try_wait().expect("poll the holder") {
            panic!("the lock holder exited before it held the lock ({status})");
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

const PY_HOLD: &str = "import sys\nfrom rexlead import team\nstore = team.Store(sys.argv[1])\nwith store.locked(sys.argv[2]):\n    open(sys.argv[3], 'w').write('held')\n    sys.stdin.read()\n    if len(sys.argv) > 4:\n        t = team.Team(None, store, '/w')\n        t._record(sys.argv[2], 'package', candidate=sys.argv[4], package='/p.diff')\n";
const PY_TRY: &str = "import sys\nfrom rexlead import team\nstore = team.Store(sys.argv[1])\ntry:\n    with store.locked(sys.argv[2], wait=False):\n        print('taken')\nexcept team.Busy:\n    print('busy')\n";

fn candidates(record: &Value) -> Vec<String> {
    at(record, &["ledger"])
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            at(e, &["candidate"])
                .as_str()
                .unwrap_or_default()
                .to_string()
        })
        .collect()
}

/// A Python holder makes Rust's try Busy and Rust's waiting writer wait, then re-read: Python's entry comes first and survives.
#[test]
fn a_python_lock_holder_excludes_rust_writers_until_it_releases() {
    let pair = Pair::new("pylock");
    let home = pair.home("h");
    put(
        &home,
        "t1",
        &json::dumps(&support::spawned("t1", Path::new("/r"))),
    );
    let ready = pair.scratch.0.join("ready");
    let mut holder = pair
        .py(
            &home,
            &[
                "-c",
                PY_HOLD,
                &home.display().to_string(),
                "t1",
                &ready.display().to_string(),
                "python",
            ],
            &[],
        )
        .stdin(Stdio::piped())
        .spawn()
        .expect("python holder");
    wait_for(&ready, &mut holder);
    let tried = pair
        .rs(&home, &["try", &home.display().to_string(), "t1"], &[])
        .output()
        .expect("try");
    assert_eq!(String::from_utf8_lossy(&tried.stdout).trim(), "busy");
    let mut writer = pair
        .rs(
            &home,
            &["note", &home.display().to_string(), "t1", "1", "rust"],
            &[],
        )
        .spawn()
        .expect("rust writer");
    // The holder writes its own fact under the lock, then releases it by closing stdin.
    drop(holder.stdin.take());
    assert!(holder.wait().expect("holder").success());
    assert!(writer.wait().expect("writer").success());
    let record = json::loads(
        &fs::read_to_string(home.join("t1.json")).expect("read"),
        json::Options::default(),
    )
    .expect("JSON");
    assert_eq!(candidates(&record), ["python", "rust-0"]);
}

/// A Rust holder makes Python's try Busy; a killed holder of either language releases the lock.
#[test]
fn a_rust_lock_holder_excludes_python_and_a_killed_holder_releases() {
    let pair = Pair::new("rslock");
    let home = pair.home("h");
    let ready = pair.scratch.0.join("ready");
    let mut holder = pair
        .rs(
            &home,
            &[
                "hold",
                &home.display().to_string(),
                "t1",
                &ready.display().to_string(),
            ],
            &[],
        )
        .stdin(Stdio::piped())
        .spawn()
        .expect("rust holder");
    wait_for(&ready, &mut holder);
    let py_try = || {
        let out = pair
            .py(
                &home,
                &["-c", PY_TRY, &home.display().to_string(), "t1"],
                &[],
            )
            .output()
            .expect("python try");
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    assert_eq!(py_try(), "busy");
    holder.kill().expect("kill the holder");
    holder.wait().expect("reap");
    assert_eq!(py_try(), "taken");
    let ready = pair.scratch.0.join("ready-py");
    let mut holder = pair
        .py(
            &home,
            &[
                "-c",
                PY_HOLD,
                &home.display().to_string(),
                "t1",
                &ready.display().to_string(),
            ],
            &[],
        )
        .stdin(Stdio::piped())
        .spawn()
        .expect("python holder");
    wait_for(&ready, &mut holder);
    let rs_try = || {
        String::from_utf8_lossy(
            &pair
                .rs(&home, &["try", &home.display().to_string(), "t1"], &[])
                .output()
                .expect("try")
                .stdout,
        )
        .trim()
        .to_string()
    };
    assert_eq!(rs_try(), "busy");
    holder.kill().expect("kill the holder");
    holder.wait().expect("reap");
    assert_eq!(rs_try(), "taken");
}

const PY_NOTES: &str = "import sys\nfrom rexlead import team\nt = team.Team(None, team.Store(sys.argv[1]), '/w')\nfor i in range(int(sys.argv[3])):\n    t._record(sys.argv[2], 'package', candidate='{}-{}'.format(sys.argv[4], i), package='/p.diff')\n";

/// Python and Rust writers appending at once never lose a fact, never corrupt the record, never leave a temporary file.
#[test]
fn mixed_language_writers_never_lose_an_update() {
    let pair = Pair::new("mixed");
    let home = pair.home("h");
    put(
        &home,
        "t1",
        &json::dumps(&support::spawned("t1", Path::new("/r"))),
    );
    let each = 15;
    let mut children = Vec::new();
    for n in 0..3 {
        let tag = format!("py{n}");
        children.push(
            pair.py(
                &home,
                &[
                    "-c",
                    PY_NOTES,
                    &home.display().to_string(),
                    "t1",
                    &each.to_string(),
                    &tag,
                ],
                &[],
            )
            .spawn()
            .expect("python writer"),
        );
        let tag = format!("rs{n}");
        children.push(
            pair.rs(
                &home,
                &[
                    "note",
                    &home.display().to_string(),
                    "t1",
                    &each.to_string(),
                    &tag,
                ],
                &[],
            )
            .spawn()
            .expect("rust writer"),
        );
    }
    for mut child in children {
        assert!(child.wait().expect("writer").success());
    }
    let record = json::loads(
        &fs::read_to_string(home.join("t1.json")).expect("read"),
        json::Options::default(),
    )
    .expect("JSON");
    assert_eq!(
        rexlead::schema::invalid(record.as_object().expect("record"), 12),
        None
    );
    let mut got = candidates(&record);
    got.sort();
    let mut want: Vec<String> = (0..3)
        .flat_map(|n| (0..each).flat_map(move |i| [format!("py{n}-{i}"), format!("rs{n}-{i}")]))
        .collect();
    want.sort();
    assert_eq!(got, want);
    let leftovers: Vec<_> = fs::read_dir(&home)
        .expect("home")
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}

const PY_STOW: &str = "import sys\nfrom rexlead import team\nsys.exit(team.main(['stow', '--task', 't1', '--note', sys.argv[1]]))\n";

/// Rust readers migrating an old record while a Python writer stows never drop the writer's entry
/// (test_team.py ConcurrencyTest.test_readers_migrating_an_old_record_in_separate_processes_never_drop_a_writers_entries, across languages).
#[test]
fn rust_readers_migrating_beside_a_python_writer_never_drop_its_entry() {
    let pair = Pair::new("migrators");
    let home = pair.home("h");
    let note = pair.scratch.0.join("stow.md");
    fs::write(&note, "handoff\n").expect("note");
    for round in 0..12 {
        let current = json::loads(
            &fs::read_to_string(home.join("t1.json"))
                .unwrap_or_else(|_| json::dumps(&support::spawned("t1", Path::new("/r")))),
            json::Options::default(),
        )
        .expect("JSON");
        let before = at(&current, &["stows"]).as_array().map_or(0, Vec::len);
        let old = support::as_version(&current, 6);
        let mut old = old;
        support::set(&mut old, &["x-round"], Value::int(round));
        // Version 6 has no lead_session or retros, and its stows must keep the shape version 6 allowed.
        put(&home, "t1", &json::dumps(&old));
        let stow = pair
            .py(&home, &["-c", PY_STOW, &note.display().to_string()], &[])
            .stdout(Stdio::null())
            .spawn();
        let mut children = vec![stow.expect("python stow")];
        for command in ["ledger", "attention", "retros", "resume"] {
            children.push(
                pair.rs(&home, &["cli", NOW, command, "--task", "t1"], &[])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .expect("rust reader"),
            );
        }
        let statuses: Vec<Option<i32>> = children
            .into_iter()
            .map(|mut c| c.wait().expect("wait").code())
            .collect();
        assert_eq!(
            statuses[0],
            Some(0),
            "round {round}: the Python stow failed"
        );
        let record = json::loads(
            &fs::read_to_string(home.join("t1.json")).expect("read"),
            json::Options::default(),
        )
        .expect("JSON");
        assert_eq!(
            at(&record, &["schema_version"]),
            &Value::int(12),
            "round {round}"
        );
        assert_eq!(
            at(&record, &["stows"]).as_array().map_or(0, Vec::len),
            before + 1,
            "round {round}"
        );
        assert_eq!(
            at(&record, &["x-round"]),
            &Value::int(round),
            "round {round}"
        );
    }
}

/// A marker Rust writes is one the Python Stop gate accepts.
#[test]
fn a_lead_marker_rust_writes_is_one_python_reads() {
    let pair = Pair::new("marker");
    let home = pair.home("h");
    let env = rexlead::context::Env::of([
        ("REX_TEAM_HOME", home.clone().into_os_string()),
        ("REX_SESSION", OsString::from("session:lead-1")),
    ]);
    let ctx = rexlead::context::Ctx::new(
        &env,
        OsString::from("rex"),
        Box::new(rexlead::isotime::Stamp::now),
        Box::new(|| "0".repeat(16)),
    );
    rexlead::markers::mark_lead(&ctx);
    assert!(ctx.warnings().is_empty());
    let check = "import sys\nfrom rexlead import supervision_hook as h\nprint(h.marked_lead({'REX_SESSION': 'session:lead-1', 'REX_TEAM_HOME': sys.argv[1]}))\n";
    let out = pair
        .py(&home, &["-c", check, &home.display().to_string()], &[])
        .output()
        .expect("python");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "True");
    assert!(rexlead::markers::marked_lead(&env));
}

const PY_APPEND: &str = "import sys, datetime as dt\nfrom rexlead import team\nnow = dt.datetime.fromisoformat(sys.argv[3])\nt = team.Team(None, team.Store(sys.argv[1]), '/w', now=lambda: now)\nif sys.argv[4] == 'attend':\n    t._attend(sys.argv[2], sys.argv[5], sys.argv[6], sys.argv[7])\nelse:\n    fields = dict(f.split('=', 1) for f in sys.argv[5:])\n    fields = {k: {'true': True, 'false': False}.get(v, v) for k, v in fields.items()}\n    t._record(sys.argv[2], sys.argv[4], **fields)\n";

/// Ledger facts and obligations Rust appends leave the same bytes Python's `_record` and `_attend` do, a migration included.
#[test]
fn appended_facts_and_obligations_match_python_byte_for_byte() {
    let pair = Pair::new("append");
    let steps: &[&[&str]] = &[
        &["package", "candidate=c1", "package=/p.diff"],
        &["package", "candidate=c1", "package=/p.diff"],
        &["check", "role=dev", "candidate=c1", "verdict=pass"],
        &["check", "role=dev", "candidate=c1", "verdict=fail"],
        &[
            "authority",
            "repo=o/r",
            "viewer_login=a",
            "owner_login=a",
            "authorized=true",
        ],
        &[
            "attend",
            "stall",
            "dev",
            "dev stopped without a report; its checkout is no_work",
        ],
        &["attend", "stall", "dev", "again"],
        &["attend", "error", "dev", "d\u{e9}tail"],
    ];
    let mut leftovers = Vec::new();
    for python in [true, false] {
        let home = pair.home(if python { "py" } else { "rs" });
        put(
            &home,
            "t1",
            &json::dumps(&support::as_version(
                &support::spawned("t1", Path::new("/r")),
                8,
            )),
        );
        for (n, step) in steps.iter().enumerate() {
            let at_ = format!("2026-12-07T14:{n:02}:05.25+00:00");
            let home_text = home.display().to_string();
            let mut args: Vec<&str> = Vec::new();
            let out = if python {
                args.extend(["-c", PY_APPEND, &home_text, "t1", &at_]);
                args.extend_from_slice(step);
                pair.py(&home, &args, &[]).output().expect("python")
            } else if step[0] == "attend" {
                args.extend(["attend", &home_text, "t1", &at_]);
                args.extend_from_slice(&step[1..]);
                pair.rs(&home, &args, &[]).output().expect("driver")
            } else {
                args.extend(["record", &home_text, "t1", &at_]);
                args.extend_from_slice(step);
                pair.rs(&home, &args, &[]).output().expect("driver")
            };
            assert!(
                out.status.success(),
                "{step:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        leftovers.push(fs::read(home.join("t1.json")).expect("record"));
    }
    assert_eq!(
        String::from_utf8_lossy(&leftovers[0]),
        String::from_utf8_lossy(&leftovers[1])
    );
}

/// A migration whose save is refused fails as Python's does and leaves the record and the directory as they were.
#[test]
fn a_refused_save_fails_as_python_does_and_changes_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let pair = Pair::new("refused");
    let old = json::dumps(&support::as_version(
        &support::spawned("t1", Path::new("/r")),
        6,
    ));
    let setup = |home: &Path| {
        put(home, "t1", &old);
        fs::write(home.join("t1.lock"), b"").expect("lock file");
        fs::set_permissions(home, fs::Permissions::from_mode(0o555)).expect("read-only home");
    };
    pair.same("refused", setup, &["ledger", "--task", "t1"]);
    let home = pair.home("refused");
    writable(&home);
    setup(&home);
    let out = pair.rs_cli(&home, &["ledger", "--task", "t1"]);
    writable(&home);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("\"io_failed\""));
    assert_eq!(
        fs::read_to_string(home.join("t1.json")).expect("record"),
        old
    );
    let names: Vec<String> = fs::read_dir(&home)
        .expect("home")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}
