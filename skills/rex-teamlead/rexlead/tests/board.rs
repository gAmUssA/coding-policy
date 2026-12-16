//! The read-only `board` command. Records,
//! settings files and git repositories are real files in temporary
//! directories; `git` runs for real. The clock is fixed. Nothing starts Rex.

mod support;

use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use support::{Scratch, at, j};

/// test_board.py NOW.
const NOW: &str = "2026-12-07T14:32:05+00:00";
const STAGES: [&str; 6] = ["develop", "check", "review", "test", "gate", "needs-human"];

fn minute(m: u32) -> String {
    format!("2026-12-07T12:{m:02}:00+00:00")
}

fn dispatch(m: u32) -> Value {
    j(&format!(
        r#"{{"nonce": "n{m}", "report": "/tmp/r{m}.md", "sent_at": "{}"}}"#,
        minute(m)
    ))
}

fn worker(dispatches: &[u32], branch: Option<&str>, check: Option<Value>) -> Value {
    let mut w = j(
        r#"{"agent": "claude", "window": "window:1", "block": "block:1", "worktree": "/tmp/w", "commit": "abc", "dispatches": [], "allow_all": true, "launch_mode": "allow-all"}"#,
    );
    support::set(
        &mut w,
        &["dispatches"],
        Value::Array(dispatches.iter().map(|m| dispatch(*m)).collect()),
    );
    if let Some(branch) = branch {
        support::set(&mut w, &["branch"], Value::str(branch));
    }
    if let Some(check) = check {
        support::set(&mut w, &["check"], check);
    }
    w
}

fn check(verdict: &str, m: u32) -> Value {
    j(&format!(
        r#"{{"candidate": "c1", "verdict": "{verdict}", "checked_at": "{}"}}"#,
        minute(m)
    ))
}

fn workers(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(json::Object::from_pairs(pairs))
}

struct Rec {
    version: i64,
    workers: Value,
    attention: Vec<Value>,
    ledger: Vec<Value>,
}

impl Default for Rec {
    fn default() -> Rec {
        Rec {
            version: 16,
            workers: j("{}"),
            attention: vec![],
            ledger: vec![],
        }
    }
}

fn record(task: &str, repo: &str, spec: Rec) -> Value {
    let mut r = j(&format!(
        r#"{{"schema_version": {}, "task": "{task}", "repo": {}, "base": "abc", "session": "session:s-{task}", "workers": {{}},
            "retros": [], "lead_session": null, "attention": [], "stows": [], "ledger": [], "diagnoses": []}}"#,
        spec.version,
        json::string(repo)
    ));
    let mut w = spec.workers;
    if let Some(o) = w.as_object_mut() {
        for (_, worker) in o.iter_mut() {
            if let Some(worker) = worker.as_object_mut() {
                if spec.version < 9 {
                    worker.remove("allow_all");
                }
                if spec.version < 13 {
                    worker.remove("launch_mode");
                }
            }
        }
    }
    support::set(&mut r, &["workers"], w);
    support::set(&mut r, &["attention"], Value::Array(spec.attention));
    support::set(&mut r, &["ledger"], Value::Array(spec.ledger));
    if spec.version >= 16 {
        support::set(&mut r, &["prior_fixes"], Value::Null);
    }
    if spec.version >= 14 {
        support::set(&mut r, &["title"], Value::Null);
    }
    if spec.version < 8 {
        support::del(&mut r, &["retros"]);
    }
    if spec.version < 7 {
        support::del(&mut r, &["lead_session"]);
    }
    r
}

fn obligation(id: &str, m: u32, resolved: bool) -> Value {
    let (at_, resolution) = if resolved {
        (Value::str(minute(m + 1)), Value::str("done"))
    } else {
        (Value::Null, Value::Null)
    };
    let mut o = j(&format!(
        r#"{{"id": "{id}", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{}"}}"#,
        minute(m)
    ));
    support::set(&mut o, &["resolved_at"], at_);
    support::set(&mut o, &["resolution"], resolution);
    o
}

fn verdict(role: &str, candidate: &str, value: &str, m: u32) -> Value {
    j(&format!(
        r#"{{"event": "verdict", "at": "{}", "role": "{role}", "candidate": "{candidate}", "verdict": "{value}", "report": "/tmp/x.md"}}"#,
        minute(m)
    ))
}

fn git(args: &[&str], cwd: Option<&Path>) {
    let mut command = Command::new("git");
    command.args(args);
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let status = command.output().expect("run git");
    assert!(
        status.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&status.stderr)
    );
}

fn make_repo(path: &Path) -> String {
    fs::create_dir_all(path).expect("repo dir");
    git(
        &["init", "-q", "-b", "main", &path.display().to_string()],
        None,
    );
    git(
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.com",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
        Some(path),
    );
    fs::canonicalize(path)
        .expect("canonical")
        .display()
        .to_string()
}

struct Board {
    scratch: Scratch,
    main_repo: String,
}

impl Board {
    fn new(name: &str) -> Board {
        let scratch = Scratch::new(name);
        fs::create_dir_all(scratch.home()).expect("home");
        let main_repo = make_repo(&scratch.0.join("proj"));
        Board { scratch, main_repo }
    }

    fn tmp(&self) -> &Path {
        &self.scratch.0
    }

    fn home(&self) -> PathBuf {
        self.scratch.home()
    }

    fn put(&self, rec: &Value) {
        let task = at(rec, &["task"]).as_str().expect("task").to_string();
        self.put_as(rec, &task);
    }

    fn put_as(&self, rec: &Value, name: &str) {
        fs::write(self.home().join(format!("{name}.json")), json::dumps(rec)).expect("record");
    }

    /// (exit, stdout, stderr) of `team board <args>` with REX_TEAM_HOME `home`.
    fn run_board_in(&self, home: &Path, args: &[OsString]) -> (u8, String, String) {
        self.run_board_with(home, args, None)
    }

    /// [`Board::run_board_in`] with `REX_TEAM_OPENUSAGE_BIN` set to `openusage` when given.
    fn run_board_with(
        &self,
        home: &Path,
        args: &[OsString],
        openusage: Option<&Path>,
    ) -> (u8, String, String) {
        let mut argv = vec![OsString::from("board")];
        argv.extend(args.iter().cloned());
        let mut vars = vec![
            ("REX_TEAM_HOME", home.as_os_str().to_os_string()),
            ("HOME", self.tmp().join("h").into_os_string()),
        ];
        if let Some(bin) = openusage {
            vars.push(("REX_TEAM_OPENUSAGE_BIN", bin.as_os_str().to_os_string()));
        }
        let env = rexlead::context::Env::of(vars);
        let now = rexlead::isotime::Stamp::parse(NOW).expect("clock");
        let outcome = rexlead::run_with(
            &argv,
            &env,
            Box::new(move || now),
            Box::new(|| "0".repeat(16)),
        );
        (outcome.code, outcome.stdout, outcome.stderr)
    }

    fn run_board(&self, args: &[&str]) -> (u8, String, String) {
        let args: Vec<OsString> = args.iter().map(OsString::from).collect();
        self.run_board_in(&self.home(), &args)
    }

    fn board(&self, args: &[&str]) -> Value {
        let (exit, out, err) = self.run_board(args);
        assert_eq!((exit, err.as_str()), (0, ""), "{err}");
        assert_eq!(out.matches('\n').count(), 1);
        json::loads(&out, json::Options::default()).expect("JSON")
    }

    fn tasks(&self, result: &Value) -> Vec<(String, Value)> {
        let mut rows = Vec::new();
        for project in at(result, &["projects"]).as_array().into_iter().flatten() {
            for row in at(project, &["tasks"]).as_array().into_iter().flatten() {
                rows.push((
                    at(row, &["task"]).as_str().unwrap_or_default().to_string(),
                    row.clone(),
                ));
            }
        }
        rows
    }

    fn row(&self, result: &Value, task: &str) -> Value {
        self.tasks(result)
            .into_iter()
            .find(|(t, _)| t == task)
            .map(|(_, r)| r)
            .unwrap_or(Value::Null)
    }
}

fn repos(result: &Value) -> Vec<Value> {
    at(result, &["projects"])
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| at(p, &["repo"]).clone())
        .collect()
}

fn s(text: &str) -> Value {
    Value::str(text)
}

fn error_code(row: &Value) -> Value {
    at(row, &["error", "code"]).clone()
}

fn markdown(result: &Value) -> String {
    at(result, &["markdown"])
        .as_str()
        .unwrap_or_default()
        .to_string()
}

/// test_board.py Grouping.test_linked_worktrees_group_under_their_main_checkout
#[test]
fn test_linked_worktrees_group_under_their_main_checkout() {
    let b = Board::new("b1");
    let linked = b.tmp().join("wt").join("proj-dev");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "team/a-dev",
            &linked.display().to_string(),
        ],
        Some(Path::new(&b.main_repo)),
    );
    b.put(&record("a", &linked.display().to_string(), Rec::default()));
    b.put(&record("b", &b.main_repo, Rec::default()));
    let result = b.board(&[]);
    assert_eq!(repos(&result), [s(&b.main_repo)]);
    let tasks: Vec<String> = b.tasks(&result).into_iter().map(|(t, _)| t).collect();
    assert_eq!(tasks, ["a", "b"]);
    assert_eq!(at(&result, &["projects", "0", "name"]), &s("proj"));
}

/// test_board.py Grouping.test_same_name_clones_stay_separate_and_sort_by_path
#[test]
fn test_same_name_clones_stay_separate_and_sort_by_path() {
    let b = Board::new("b2");
    let other = make_repo(&b.tmp().join("zz").join("proj"));
    b.put(&record("a", &other, Rec::default()));
    b.put(&record("b", &b.main_repo, Rec::default()));
    let result = b.board(&[]);
    let mut sorted = [b.main_repo.clone(), other];
    sorted.sort();
    assert_eq!(
        repos(&result),
        sorted.iter().map(|r| s(r)).collect::<Vec<_>>()
    );
    let names: Vec<Value> = at(&result, &["projects"])
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| at(p, &["name"]).clone())
        .collect();
    assert_eq!(names, [s("proj"), s("proj")]);
}

/// test_board.py Grouping.test_a_removed_repository_goes_to_the_unresolved_project_last
#[test]
fn test_a_removed_repository_goes_to_the_unresolved_project_last() {
    let b = Board::new("b3");
    b.put(&record(
        "a",
        &b.tmp().join("gone").display().to_string(),
        Rec::default(),
    ));
    b.put(&record("b", &b.main_repo, Rec::default()));
    let result = b.board(&[]);
    assert_eq!(repos(&result), [s(&b.main_repo), Value::Null]);
    let unresolved = at(&result, &["projects", "1"]);
    assert_eq!(
        (
            at(unresolved, &["name"]),
            at(unresolved, &["settings", "status"])
        ),
        (&s("Unknown project"), &s("unavailable"))
    );
    assert_eq!(at(unresolved, &["tasks", "0", "stage"]), &s("unknown"));
}

/// test_board.py Grouping.test_a_repo_the_os_cannot_take_is_unresolved_and_spares_the_rest
#[test]
fn test_a_repo_the_os_cannot_take_is_unresolved_and_spares_the_rest() {
    let b = Board::new("b4");
    let mut nul = record("nul", "/x", Rec::default());
    support::set(&mut nul, &["repo"], j(r#""/x\u0000y""#));
    let mut surrogate = record("surrogate", "/x", Rec::default());
    support::set(&mut surrogate, &["repo"], j(r#""/x\ud800""#));
    b.put(&nul);
    b.put(&surrogate);
    b.put(&record("good", &b.main_repo, Rec::default()));
    let result = b.board(&[]);
    assert_eq!(repos(&result), [s(&b.main_repo), Value::Null]);
    let mut unresolved: Vec<Value> = at(&result, &["projects", "1", "tasks"])
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| at(r, &["task"]).clone())
        .collect();
    unresolved.sort_by_key(json::dumps);
    assert_eq!(unresolved, [s("nul"), s("surrogate")]);
    let (exit, out, err) = b.run_board_in(
        &b.home(),
        &[
            OsString::from("--project"),
            OsString::from_vec(b"/x\0y".to_vec()),
        ],
    );
    let envelope = json::loads(err.trim_end(), json::Options::default()).expect("envelope");
    assert_eq!(
        (exit, out.as_str(), at(&envelope, &["error", "code"])),
        (1, "", &s("project_unresolved"))
    );
}

/// test_board.py Grouping.test_git_repository_variables_in_the_environment_never_redirect_grouping
#[test]
fn test_git_repository_variables_in_the_environment_never_redirect_grouping() {
    let b = Board::new("b5");
    let other = make_repo(&b.tmp().join("other"));
    let linked = b.tmp().join("wt").join("proj-dev");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "team/a-dev",
            &linked.display().to_string(),
        ],
        Some(Path::new(&b.main_repo)),
    );
    b.put(&record("a", &b.main_repo, Rec::default()));
    b.put(&record("b", &linked.display().to_string(), Rec::default()));
    let leaked = [
        ("GIT_DIR", format!("{other}/.git")),
        ("GIT_COMMON_DIR", format!("{other}/.git")),
        ("GIT_WORK_TREE", other.clone()),
        ("GIT_INDEX_FILE", format!("{other}/.git/index")),
    ];
    // The variables reach git only through the process environment: the binary runs with them set.
    let run = |vars: &[(&str, String)]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rexlead"));
        command
            .arg("board")
            .env("REX_TEAM_HOME", b.home())
            .env("REX_TEAM_OPENUSAGE_BIN", b.tmp().join("no-openusage"));
        for (name, value) in vars {
            command.env(name, value);
        }
        let output = command.output().expect("run rexlead");
        assert_eq!(
            output.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        repos(
            &json::loads(
                String::from_utf8_lossy(&output.stdout).trim_end(),
                json::Options::default(),
            )
            .expect("JSON"),
        )
    };
    for pair in &leaked {
        assert_eq!(
            run(std::slice::from_ref(pair)),
            [s(&b.main_repo)],
            "{}",
            pair.0
        );
    }
    assert_eq!(run(&leaked), [s(&b.main_repo)]);
}

/// test_board.py Grouping.test_a_bare_repository_is_unresolved
#[test]
fn test_a_bare_repository_is_unresolved() {
    let b = Board::new("b6");
    let bare = b.tmp().join("bare.git");
    git(&["init", "-q", "--bare", &bare.display().to_string()], None);
    b.put(&record("a", &bare.display().to_string(), Rec::default()));
    assert_eq!(repos(&b.board(&[])), [Value::Null]);
}

fn dev(dispatches: &[u32]) -> Rec {
    Rec {
        workers: workers(vec![("dev", worker(dispatches, Some("team/x-dev"), None))]),
        ..Rec::default()
    }
}

/// test_board.py Records.test_only_the_current_version_reads
#[test]
fn test_only_the_current_version_reads() {
    let b = Board::new("b7");
    b.put(&record("current", &b.main_repo, dev(&[1])));
    assert_eq!(rexlead::schema::SCHEMA_VERSION, 16);
    let row = b.row(&b.board(&[]), "current");
    assert_eq!(at(&row, &["error"]), &Value::Null);
    assert_eq!(
        (at(&row, &["stage"]), at(&row, &["record_schema_version"])),
        (&s("develop"), &Value::int(16))
    );
}

/// A task row carries `title`: the record's string, or null when `up` stored none.
#[test]
fn test_a_board_task_row_carries_title() {
    let b = Board::new("b-title");
    b.put(&record("bare", &b.main_repo, Rec::default()));
    let mut titled = record("titled", &b.main_repo, Rec::default());
    support::set(&mut titled, &["title"], Value::str("Ship the gate"));
    b.put(&titled);
    let bare = b.row(&b.board(&[]), "bare");
    let titled_row = b.row(&b.board(&[]), "titled");
    assert_eq!(at(&bare, &["error"]), &Value::Null);
    assert!(bare.as_object().is_some_and(|o| o.contains_key("title")));
    assert_eq!(at(&bare, &["title"]), &Value::Null);
    assert_eq!(at(&titled_row, &["error"]), &Value::Null);
    assert_eq!(at(&titled_row, &["title"]), &Value::str("Ship the gate"));
}

/// test_board.py Records.test_every_older_version_is_unknown_until_its_owner_migrates_it
#[test]
fn test_every_older_version_is_unknown_until_its_owner_migrates_it() {
    let b = Board::new("b8");
    for version in 1..16 {
        b.put(&record(
            &format!("v{version}"),
            &b.main_repo,
            Rec {
                version,
                ..dev(&[1])
            },
        ));
    }
    let rows = b.tasks(&b.board(&[]));
    assert_eq!(rows.len(), 15);
    for (task, row) in rows {
        assert_eq!(
            (at(&row, &["stage"]), error_code(&row)),
            (&s("unknown"), s("state_older")),
            "{task}"
        );
        assert_eq!(
            at(&row, &["record_schema_version"]),
            &Value::int(task[1..].parse().expect("version"))
        );
        assert_eq!(at(&row, &["session"]), &Value::Null);
        let expected = format!(
            "older than the current 16 — run `team status --task {task}` once so its owner migrates it"
        );
        assert!(
            at(&row, &["error", "message"])
                .as_str()
                .unwrap_or_default()
                .contains(&expected),
            "{task}"
        );
    }
}

/// test_board.py Records.test_an_older_record_reads_once_its_owner_has_migrated_it
#[test]
fn test_an_older_record_reads_once_its_owner_has_migrated_it() {
    let b = Board::new("b9");
    b.put(&record(
        "v11",
        &b.main_repo,
        Rec {
            version: 11,
            ..dev(&[1])
        },
    ));
    assert_eq!(error_code(&b.row(&b.board(&[]), "v11")), s("state_older"));
    rexlead::store::Store::new(b.home())
        .load("v11", true)
        .expect("the owner migrates");
    let row = b.row(&b.board(&[]), "v11");
    assert_eq!(at(&row, &["error"]), &Value::Null);
    assert_eq!(
        (at(&row, &["stage"]), at(&row, &["record_schema_version"])),
        (&s("develop"), &Value::int(16))
    );
}

/// test_board.py Records.test_a_version_no_writer_produced_is_corrupt_not_older
#[test]
fn test_a_version_no_writer_produced_is_corrupt_not_older() {
    let b = Board::new("b10");
    for version in [0, -1] {
        let mut rec = record("v", &b.main_repo, Rec::default());
        support::set(&mut rec, &["schema_version"], Value::int(version));
        b.put_as(&rec, &format!("bad{}", -version));
    }
    let codes: Vec<(String, Value)> = b
        .tasks(&b.board(&[]))
        .into_iter()
        .map(|(t, r)| (t, error_code(&r)))
        .collect();
    assert_eq!(
        codes,
        [
            ("bad0".to_string(), s("state_corrupt")),
            ("bad1".to_string(), s("state_corrupt"))
        ]
    );
}

/// test_board.py Records.test_bad_records_become_unknown_beside_valid_ones
#[test]
fn test_bad_records_become_unknown_beside_valid_ones() {
    let b = Board::new("b11");
    b.put(&record(
        "good",
        &b.main_repo,
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    b.put(&record(
        "older",
        &b.main_repo,
        Rec {
            version: 5,
            ..Rec::default()
        },
    ));
    b.put(&record(
        "newer",
        &b.main_repo,
        Rec {
            version: 17,
            ..Rec::default()
        },
    ));
    b.put_as(&record("mismatch", &b.main_repo, Rec::default()), "named");
    fs::write(b.home().join("broken.json"), "{not json").expect("write");
    fs::write(b.home().join("array.json"), "[]").expect("write");
    fs::write(b.home().join("binary.json"), b"\xff\xfe").expect("write");
    let mut shape = record("shape", &b.main_repo, Rec::default());
    support::set(
        &mut shape,
        &["workers"],
        j(r#"{"dev": {"agent": "claude"}}"#),
    );
    b.put(&shape);
    let result = b.board(&[]);
    let rows = b.tasks(&result);
    let codes: Vec<(String, Value)> = rows
        .iter()
        .map(|(t, r)| (t.clone(), error_code(r)))
        .collect();
    let expected = [
        ("array", s("state_corrupt")),
        ("binary", s("state_corrupt")),
        ("broken", s("state_corrupt")),
        ("good", Value::Null),
        ("named", s("state_corrupt")),
        ("newer", s("state_newer")),
        ("older", s("state_older")),
        ("shape", s("state_corrupt")),
    ];
    let mut sorted = codes.clone();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        sorted,
        expected
            .iter()
            .map(|(t, c)| (t.to_string(), c.clone()))
            .collect::<Vec<_>>()
    );
    for (task, row) in &rows {
        if task == "good" {
            assert_eq!(at(row, &["stage"]), &s("develop"));
            continue;
        }
        assert_eq!(at(row, &["stage"]), &s("unknown"), "{task}");
        assert_eq!(
            (at(row, &["session"]), at(row, &["open_attention"])),
            (&Value::Null, &Value::Null),
            "{task}"
        );
    }
    let newer = b.row(&result, "newer");
    assert_eq!(at(&newer, &["record_schema_version"]), &Value::int(17));
    assert!(
        at(&newer, &["error", "message"])
            .as_str()
            .unwrap_or_default()
            .contains("update coding-policy")
    );
    // A bad record with a readable repo still groups by it.
    assert_eq!(repos(&result).len(), 2);
}

/// test_board.py Records.test_a_record_with_a_duplicate_key_is_unknown
#[test]
fn test_a_record_with_a_duplicate_key_is_unknown() {
    let b = Board::new("b12");
    let text = json::dumps(&record("dup", &b.main_repo, Rec::default()));
    fs::write(
        b.home().join("dup.json"),
        format!("{}, \"schema_version\": 12}}", &text[..text.len() - 1]),
    )
    .expect("write");
    b.put(&record("good", &b.main_repo, Rec::default()));
    let result = b.board(&[]);
    let dup = b.row(&result, "dup");
    assert_eq!(
        (at(&dup, &["stage"]), error_code(&dup)),
        (&s("unknown"), s("state_corrupt"))
    );
    assert!(
        at(&dup, &["error", "message"])
            .as_str()
            .unwrap_or_default()
            .contains("duplicate key")
    );
    assert_eq!(at(&b.row(&result, "good"), &["error"]), &Value::Null);
}

/// test_board.py Records.test_unsafe_files_are_never_followed_or_read
#[test]
fn test_unsafe_files_are_never_followed_or_read() {
    let b = Board::new("b13");
    let target = b.tmp().join("elsewhere.json");
    fs::write(
        &target,
        json::dumps(&record("link", &b.main_repo, Rec::default())),
    )
    .expect("write");
    std::os::unix::fs::symlink(&target, b.home().join("link.json")).expect("symlink");
    let fifo =
        std::ffi::CString::new(b.home().join("fifo.json").display().to_string()).expect("path");
    // SAFETY: mkfifo reads a NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    fs::create_dir(b.home().join("dir.json")).expect("dir");
    // Sparse past the 16 MiB limit: rejected by size, never read.
    let big = fs::File::create(b.home().join("big.json")).expect("big");
    big.set_len(rexlead::board::RECORD_MAX_BYTES + 1)
        .expect("sparse");
    let codes: Vec<(String, Value)> = b
        .tasks(&b.board(&[]))
        .into_iter()
        .map(|(t, r)| (t, error_code(&r)))
        .collect();
    let mut sorted = codes;
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(
        sorted,
        [
            ("big", "too_large"),
            ("dir", "not_regular"),
            ("fifo", "not_regular"),
            ("link", "symlink")
        ]
        .iter()
        .map(|(t, c)| (t.to_string(), s(c)))
        .collect::<Vec<_>>()
    );
}

/// test_board.py Records.test_a_file_name_that_is_not_a_task_id_is_unknown
#[test]
fn test_a_file_name_that_is_not_a_task_id_is_unknown() {
    let b = Board::new("b14");
    fs::write(b.home().join("Bad Name.json"), "{}").expect("write");
    assert_eq!(
        error_code(&b.row(&b.board(&[]), "Bad Name")),
        s("name_invalid")
    );
}

/// A record from before `up` refused a `lead-` id is still a current-schema task the board lists.
#[test]
fn test_an_existing_record_in_the_lead_lock_namespace_is_listed() {
    let b = Board::new("b14-lead");
    b.put(&record("lead-x", &b.main_repo, dev(&[1])));
    let row = b.row(&b.board(&[]), "lead-x");
    assert_eq!(at(&row, &["error"]), &Value::Null);
    assert_eq!(at(&row, &["stage"]), &s("develop"));
}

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

/// test_board.py Records.test_nothing_is_written_created_or_migrated
#[test]
fn test_nothing_is_written_created_or_migrated() {
    let b = Board::new("b15");
    b.put(&record(
        "old",
        &b.main_repo,
        Rec {
            version: 6,
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    b.put(&record("cur", &b.main_repo, Rec::default()));
    let before = snapshot(&b.home());
    fs::set_permissions(b.home(), fs::Permissions::from_mode(0o555)).expect("chmod");
    let (exit, _, err) = b.run_board(&[]);
    fs::set_permissions(b.home(), fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!((exit, err.as_str()), (0, ""));
    assert_eq!(snapshot(&b.home()), before);
    assert_eq!(
        at(&b.scratch.state("old"), &["schema_version"]),
        &Value::int(6)
    );
}

/// test_board.py Records.test_a_missing_home_is_an_empty_board_and_stays_missing
#[test]
fn test_a_missing_home_is_an_empty_board_and_stays_missing() {
    let b = Board::new("b16");
    let missing = b.tmp().join("nothing");
    let (exit, out, err) = b.run_board_in(&missing, &[]);
    assert_eq!((exit, err.as_str()), (0, ""));
    let result = json::loads(&out, json::Options::default()).expect("JSON");
    assert_eq!(at(&result, &["projects"]), &j("[]"));
    assert!(markdown(&result).contains("No Rex team task records found."));
    assert!(!missing.exists());
}

/// test_board.py Records.test_an_unlistable_home_fails_the_board
#[test]
fn test_an_unlistable_home_fails_the_board() {
    let b = Board::new("b17");
    let home = b.tmp().join("afile");
    fs::write(&home, "x").expect("write");
    let (exit, out, err) = b.run_board_in(&home, &[]);
    assert_eq!((exit, out.as_str()), (1, ""));
    let envelope = json::loads(err.trim_end(), json::Options::default()).expect("envelope");
    assert_eq!(at(&envelope, &["error", "code"]), &s("board_unreadable"));
}

fn stage(b: &Board, spec: Rec) -> (Value, Value, String) {
    b.put(&record("t", &b.main_repo, spec));
    let row = b.row(&b.board(&[]), "t");
    (
        at(&row, &["stage"]).clone(),
        at(&row, &["stage_at"]).clone(),
        at(&row, &["reason"])
            .as_str()
            .unwrap_or_default()
            .to_string(),
    )
}

/// test_board.py Stages.test_closed_round_with_ledger_is_unknown
#[test]
fn test_closed_round_with_ledger_is_unknown() {
    let b = Board::new("b18");
    let (st, st_at, reason) = stage(
        &b,
        Rec {
            ledger: vec![verdict("review", "c1", "approve", 5)],
            attention: vec![obligation("a1", 2, true)],
            ..Rec::default()
        },
    );
    assert_eq!((st, st_at), (s("unknown"), Value::Null));
    assert!(reason.contains("no workers"));
}

/// test_board.py Stages.test_open_attention_outranks_every_other_stage
#[test]
fn test_open_attention_outranks_every_other_stage() {
    let b = Board::new("b19");
    b.put(&record(
        "t",
        &b.main_repo,
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            attention: vec![
                obligation("a1", 3, false),
                obligation("a2", 7, false),
                obligation("a3", 9, true),
            ],
            ..Rec::default()
        },
    ));
    let row = b.row(&b.board(&[]), "t");
    assert_eq!(
        (
            at(&row, &["stage"]),
            at(&row, &["stage_at"]),
            at(&row, &["open_attention"])
        ),
        (
            &s("needs-human"),
            &s("2026-12-07T12:07:00+00:00"),
            &Value::int(2)
        )
    );
}

/// test_board.py Stages.test_resolved_attention_is_not_needs_human
#[test]
fn test_resolved_attention_is_not_needs_human() {
    let b = Board::new("b20");
    let spec = Rec {
        workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
        attention: vec![obligation("a1", 3, true)],
        ..Rec::default()
    };
    assert_eq!(stage(&b, spec).0, s("develop"));
}

/// test_board.py Stages.test_fix_loop_follows_the_newest_recorded_activity
#[test]
fn test_fix_loop_follows_the_newest_recorded_activity() {
    let b = Board::new("b21");
    let w = |pairs: Vec<(&str, Value)>| Rec {
        workers: workers(pairs),
        ..Rec::default()
    };
    let (st, st_at, _) = stage(&b, w(vec![("dev", worker(&[1], Some("b"), None))]));
    assert_eq!((st, st_at), (s("develop"), s("2026-12-07T12:01:00+00:00")));
    assert_eq!(
        stage(
            &b,
            w(vec![(
                "dev",
                worker(&[1], Some("b"), Some(check("fail", 5)))
            )])
        )
        .0,
        s("check")
    );
    // A fix assignment after the check displaces it.
    assert_eq!(
        stage(
            &b,
            w(vec![(
                "dev",
                worker(&[1, 8], Some("b"), Some(check("fail", 5)))
            )])
        )
        .0,
        s("develop")
    );
    let passed = || worker(&[1], Some("b"), Some(check("pass", 5)));
    assert_eq!(
        stage(
            &b,
            w(vec![
                ("dev", passed()),
                ("review", worker(&[6], None, None))
            ])
        )
        .0,
        s("review")
    );
    assert_eq!(
        stage(
            &b,
            w(vec![
                ("dev", passed()),
                ("review", worker(&[6], None, None)),
                ("test-2", worker(&[7], None, None))
            ])
        )
        .0,
        s("test")
    );
}

/// test_board.py Stages.test_adviser_assignments_and_ties_are_unknown
#[test]
fn test_adviser_assignments_and_ties_are_unknown() {
    let b = Board::new("b22");
    let w = |pairs: Vec<(&str, Value)>| Rec {
        workers: workers(pairs),
        ..Rec::default()
    };
    let (st, _, reason) = stage(&b, w(vec![("architect", worker(&[4], None, None))]));
    assert_eq!(st, s("unknown"));
    assert!(reason.contains("mode is not recorded"));
    assert_eq!(
        stage(
            &b,
            w(vec![
                ("dev", worker(&[4], Some("b"), None)),
                ("review", worker(&[4], None, None))
            ])
        )
        .0,
        s("unknown")
    );
    assert_eq!(
        stage(&b, w(vec![("dev", worker(&[], Some("b"), None))])).0,
        s("unknown")
    );
}

fn gated(b: &Board, ledger: Vec<Value>, dev_dispatches: &[u32]) -> Value {
    let spec = Rec {
        workers: workers(vec![
            (
                "dev",
                worker(dev_dispatches, Some("b"), Some(check("pass", 5))),
            ),
            ("review", worker(&[6], None, None)),
            ("test", worker(&[8], None, None)),
        ]),
        ledger,
        ..Rec::default()
    };
    b.put(&record("t", &b.main_repo, spec));
    b.row(&b.board(&[]), "t")
}

/// test_board.py Stages.test_gate_needs_a_passing_check_an_approval_and_passing_tests_on_the_candidate
#[test]
fn test_gate_needs_a_passing_check_an_approval_and_passing_tests_on_the_candidate() {
    let b = Board::new("b23");
    let row = gated(
        &b,
        vec![
            verdict("review", "c1", "approve", 7),
            verdict("test", "c1", "pass", 9),
        ],
        &[1],
    );
    assert_eq!(
        (at(&row, &["stage"]), at(&row, &["stage_at"])),
        (&s("gate"), &s("2026-12-07T12:09:00+00:00"))
    );
    assert_eq!(
        (
            at(&row, &["check"]),
            at(&row, &["check_candidate"]),
            at(&row, &["review"]),
            at(&row, &["test"])
        ),
        (&s("pass"), &s("c1"), &s("approve"), &s("pass"))
    );
}

/// test_board.py Stages.test_a_verdict_older_than_the_writers_latest_assignment_does_not_gate
#[test]
fn test_a_verdict_older_than_the_writers_latest_assignment_does_not_gate() {
    let b = Board::new("b24");
    // Approved at :03, assigned at :04, checked at :05, tested at :09: the approval predates the attempt.
    let row = gated(
        &b,
        vec![
            verdict("review", "c1", "approve", 3),
            verdict("test", "c1", "pass", 9),
        ],
        &[4],
    );
    assert_eq!(at(&row, &["stage"]), &s("test"));
    let row = gated(
        &b,
        vec![
            verdict("review", "c1", "approve", 7),
            verdict("test", "c1", "pass", 2),
        ],
        &[3],
    );
    assert_eq!(at(&row, &["stage"]), &s("test"));
}

/// test_board.py Stages.test_a_later_non_passing_verdict_removes_the_gate
#[test]
fn test_a_later_non_passing_verdict_removes_the_gate() {
    let b = Board::new("b25");
    let row = gated(
        &b,
        vec![
            verdict("review", "c1", "approve", 7),
            verdict("test", "c1", "pass", 9),
            verdict("review-2", "c1", "changes-requested", 10),
        ],
        &[1],
    );
    assert_eq!(
        (at(&row, &["stage"]), at(&row, &["review"])),
        (&s("test"), &s("changes-requested"))
    );
}

/// test_board.py Stages.test_a_newer_writer_assignment_removes_the_gate
#[test]
fn test_a_newer_writer_assignment_removes_the_gate() {
    let b = Board::new("b26");
    let row = gated(
        &b,
        vec![
            verdict("review", "c1", "approve", 7),
            verdict("test", "c1", "pass", 9),
        ],
        &[1, 11],
    );
    assert_eq!(at(&row, &["stage"]), &s("develop"));
}

/// test_board.py Stages.test_verdicts_on_another_candidate_or_from_advisers_do_not_gate
#[test]
fn test_verdicts_on_another_candidate_or_from_advisers_do_not_gate() {
    let b = Board::new("b27");
    let row = gated(
        &b,
        vec![
            verdict("review", "c0", "approve", 7),
            verdict("test", "c1", "pass", 9),
        ],
        &[1],
    );
    assert_eq!(
        (at(&row, &["stage"]), at(&row, &["review"])),
        (&s("test"), &Value::Null)
    );
    let row = gated(
        &b,
        vec![
            verdict("architect", "c1", "approve", 7),
            verdict("test", "c1", "pass", 9),
        ],
        &[1],
    );
    assert_eq!(at(&row, &["stage"]), &s("test"));
}

fn valid_settings() -> Value {
    j(r#"{"schema_version": 1, "stages": [
        {"id": "build", "label": "Build", "includes": ["develop", "check"]},
        {"id": "verify", "label": "Verify", "includes": ["review", "test", "gate"]},
        {"id": "human", "label": "人", "includes": ["needs-human"]}]}"#)
}

fn settings(where_: &str, content: &str) {
    let directory = Path::new(where_).join(".rex-team");
    fs::create_dir_all(&directory).expect("settings dir");
    fs::write(directory.join("board.json"), content).expect("settings");
}

fn project(b: &Board) -> Value {
    b.put(&record(
        "t",
        &b.main_repo,
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    at(&b.board(&[]), &["projects", "0"]).clone()
}

fn column_ids(project: &Value) -> Vec<String> {
    at(project, &["columns"])
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| at(c, &["id"]).as_str().unwrap_or_default().to_string())
        .collect()
}

const DEFAULT_IDS: [&str; 7] = [
    "develop",
    "check",
    "review",
    "test",
    "gate",
    "needs-human",
    "unknown",
];

/// test_board.py Settings.test_defaults_without_a_file
#[test]
fn test_defaults_without_a_file() {
    let b = Board::new("b28");
    let p = project(&b);
    let path = format!("{}/.rex-team/board.json", b.main_repo);
    assert_eq!(
        at(&p, &["settings"]),
        &j(&format!(
            r#"{{"path": {}, "status": "default", "schema_version": null, "error": null}}"#,
            json::string(&path)
        ))
    );
    assert_eq!(column_ids(&p), DEFAULT_IDS);
}

/// test_board.py Settings.test_a_valid_file_renames_and_combines_columns
#[test]
fn test_a_valid_file_renames_and_combines_columns() {
    let b = Board::new("b29");
    settings(&b.main_repo, &json::dumps(&valid_settings()));
    let p = project(&b);
    assert_eq!(
        (
            at(&p, &["settings", "status"]),
            at(&p, &["settings", "schema_version"])
        ),
        (&s("loaded"), &Value::int(1))
    );
    assert_eq!(column_ids(&p), ["build", "verify", "human", "unknown"]);
    assert_eq!(at(&p, &["tasks", "0", "column"]), &s("build"));
}

/// test_board.py Settings.test_the_main_checkout_copy_wins_over_a_worker_copy
#[test]
fn test_the_main_checkout_copy_wins_over_a_worker_copy() {
    let b = Board::new("b30");
    let linked = b.tmp().join("wt").join("proj-dev");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "team/t-dev",
            &linked.display().to_string(),
        ],
        Some(Path::new(&b.main_repo)),
    );
    settings(&b.main_repo, &json::dumps(&valid_settings()));
    let all = format!(
        r#"{{"schema_version": 1, "stages": [{{"id": "all", "label": "All", "includes": {}}}]}}"#,
        json::dumps(&Value::Array(STAGES.iter().map(|x| s(x)).collect()))
    );
    settings(&linked.display().to_string(), &all);
    b.put(&record(
        "t",
        &linked.display().to_string(),
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    assert_eq!(
        column_ids(at(&b.board(&[]), &["projects", "0"])),
        ["build", "verify", "human", "unknown"]
    );
}

/// test_board.py Settings.test_invalid_files_fall_back_to_defaults_with_a_diagnostic
#[test]
fn test_invalid_files_fall_back_to_defaults_with_a_diagnostic() {
    let b = Board::new("b31");
    let stages = json::dumps(&Value::Array(STAGES.iter().map(|x| s(x)).collect()));
    let stage = format!(r#"{{"id": "a", "label": "A", "includes": {stages}}}"#);
    let with = |field: &str, value: &str| {
        let mut st = j(&stage);
        support::set(&mut st, &[field], j(value));
        json::dumps(&st)
    };
    let seven: Vec<String> = STAGES
        .iter()
        .chain(["gate"].iter())
        .enumerate()
        .map(|(i, x)| format!(r#"{{"id": "c{i}", "label": "A", "includes": ["{x}"]}}"#))
        .collect();
    let cases = [
        ("not json", "{".to_string()),
        (
            "duplicate key",
            r#"{"schema_version": 1, "schema_version": 1, "stages": []}"#.to_string(),
        ),
        (
            "boolean version",
            format!(r#"{{"schema_version": true, "stages": [{stage}]}}"#),
        ),
        (
            "newer version",
            format!(r#"{{"schema_version": 2, "stages": [{stage}]}}"#),
        ),
        (
            "extra field",
            format!(r#"{{"schema_version": 1, "stages": [{stage}], "checks": []}}"#),
        ),
        (
            "unknown stage",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                with("includes", &stages.replace(']', ", \"done\"]"))
            ),
        ),
        (
            "missing stage",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                with("includes", r#"["develop"]"#)
            ),
        ),
        (
            "stage twice",
            format!(r#"{{"schema_version": 1, "stages": [{stage}, {}]}}"#, {
                let mut st = j(&stage);
                support::set(&mut st, &["id"], s("b"));
                support::set(&mut st, &["includes"], j(r#"["develop"]"#));
                json::dumps(&st)
            }),
        ),
        (
            "unknown id",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                with("id", r#""unknown""#)
            ),
        ),
        (
            "control label",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                with("label", r#""A\u001b[2J""#)
            ),
        ),
        (
            "bidi label",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                with("label", r#""A\u202eB""#)
            ),
        ),
        (
            "seven columns",
            format!(
                r#"{{"schema_version": 1, "stages": [{}]}}"#,
                seven.join(", ")
            ),
        ),
    ];
    for (name, content) in &cases {
        settings(&b.main_repo, content);
        let p = project(&b);
        assert_eq!(at(&p, &["settings", "status"]), &s("invalid"), "{name}");
        assert_ne!(at(&p, &["settings", "error"]), &Value::Null, "{name}");
        assert_eq!(column_ids(&p), DEFAULT_IDS, "{name}");
        assert!(
            markdown(&b.board(&[])).contains("SETTINGS INVALID"),
            "{name}"
        );
    }
    settings(&b.main_repo, &cases[3].1);
    assert!(
        at(&project(&b), &["settings", "error", "message"])
            .as_str()
            .unwrap_or_default()
            .contains("update coding-policy")
    );
}

/// test_board.py Settings.test_a_symlinked_settings_file_or_directory_is_refused
#[test]
fn test_a_symlinked_settings_file_or_directory_is_refused() {
    let b = Board::new("b32");
    let real = b.tmp().join("real.json");
    fs::write(&real, json::dumps(&valid_settings())).expect("write");
    let directory = Path::new(&b.main_repo).join(".rex-team");
    fs::create_dir(&directory).expect("dir");
    std::os::unix::fs::symlink(&real, directory.join("board.json")).expect("symlink");
    assert_eq!(
        at(&project(&b), &["settings", "error", "code"]),
        &s("symlink")
    );
    fs::remove_dir_all(&directory).expect("remove");
    std::os::unix::fs::symlink(b.tmp(), &directory).expect("symlink dir");
    fs::write(b.tmp().join("board.json"), json::dumps(&valid_settings())).expect("write");
    assert_eq!(
        at(&project(&b), &["settings", "error", "code"]),
        &s("symlink")
    );
}

fn fill(b: &Board) {
    b.put(&record(
        "needs",
        &b.main_repo,
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            attention: vec![obligation("a1", 3, false)],
            ..Rec::default()
        },
    ));
    b.put(&record(
        "building",
        &b.main_repo,
        Rec {
            workers: workers(vec![("dev", worker(&[2], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    b.put(&record("closed", &b.main_repo, Rec::default()));
}

/// test_board.py Rendering.test_no_line_exceeds_the_width
#[test]
fn test_no_line_exceeds_the_width() {
    let b = Board::new("b33");
    fill(&b);
    let deep = b.tmp().join("long-".repeat(20)).join("クラウド-proj");
    fs::create_dir_all(deep.parent().expect("parent")).expect("dirs");
    b.put(&record("wide", &make_repo(&deep), Rec::default()));
    let label = "構築とチェックとレビュー".repeat(3);
    settings(
        &b.main_repo,
        &format!(
            r#"{{"schema_version": 1, "stages": [{{"id": "build", "label": "{label}", "includes": ["develop", "check", "review"]}},
            {{"id": "rest", "label": "Rest", "includes": ["test", "gate", "needs-human"]}}]}}"#
        ),
    );
    for width in [40, 44, 100] {
        let text = markdown(&b.board(&["--width", &width.to_string()]));
        let widest = text.lines().map(rexlead::board::cells).max().unwrap_or(0);
        assert!(widest <= width, "{width}: {widest}");
    }
}

/// test_board.py Rendering.test_layout_pins_needs_human_and_collapses_empty_stages
#[test]
fn test_layout_pins_needs_human_and_collapses_empty_stages() {
    let b = Board::new("b34");
    fill(&b);
    let text = markdown(&b.board(&["--width", "44"]));
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].starts_with("BOARD proj") && lines[0].ends_with("2026-12-07 14:32:05Z"),
        "{}",
        lines[0]
    );
    let pinned = lines
        .iter()
        .position(|l| *l == "! 1 need(s) a human: needs")
        .expect("pinned");
    assert!(
        pinned
            < lines
                .iter()
                .position(|l| *l == "=".repeat(44))
                .expect("rule")
    );
    for line in [
        "Empty: Check, Review, Test, Gate",
        "UNKNOWN (1)",
        "[?] closed",
    ] {
        assert!(lines.contains(&line), "{line}");
    }
}

/// test_board.py Rendering.test_a_row_in_a_combined_column_names_its_stage
#[test]
fn test_a_row_in_a_combined_column_names_its_stage() {
    let b = Board::new("b35");
    settings(&b.main_repo, &json::dumps(&valid_settings()));
    b.put(&record(
        "checking",
        &b.main_repo,
        Rec {
            workers: workers(vec![(
                "dev",
                worker(&[1], Some("b"), Some(check("pass", 5))),
            )]),
            ..Rec::default()
        },
    ));
    b.put(&record(
        "fixing",
        &b.main_repo,
        Rec {
            workers: workers(vec![(
                "dev",
                worker(&[1, 8], Some("b"), Some(check("pass", 5))),
            )]),
            ..Rec::default()
        },
    ));
    let text = markdown(&b.board(&["--width", "44"]));
    let lines: Vec<&str> = text.lines().collect();
    let build = lines
        .iter()
        .position(|l| *l == "BUILD (2)")
        .expect("column");
    assert_eq!(
        lines[build + 2].split_whitespace().next(),
        Some("stage:check")
    );
    assert_eq!(
        lines[build + 4].split_whitespace().next(),
        Some("stage:develop")
    );
    // A single-stage column already names the stage.
    fs::remove_file(Path::new(&b.main_repo).join(".rex-team").join("board.json")).expect("remove");
    assert!(!markdown(&b.board(&["--width", "44"])).contains("stage:"));
}

/// test_board.py Rendering.test_width_bounds_are_usage_errors
#[test]
fn test_width_bounds_are_usage_errors() {
    let b = Board::new("b36");
    for width in ["39", "501"] {
        let (exit, out, err) = b.run_board(&["--width", width]);
        let envelope = json::loads(err.trim_end(), json::Options::default()).expect("envelope");
        assert_eq!(
            (exit, out.as_str(), at(&envelope, &["error", "code"])),
            (2, "", &s("usage_error"))
        );
    }
}

/// test_board.py Rendering.test_terminal_control_in_any_dynamic_value_is_shown_escaped
#[test]
fn test_terminal_control_in_any_dynamic_value_is_shown_escaped() {
    let b = Board::new("b37");
    let hostile = b.tmp().join("evil\u{1b}]0;pwn\u{7}\u{202e}");
    b.put(&record(
        "t",
        &make_repo(&hostile),
        Rec {
            workers: workers(vec![("dev", worker(&[1], Some("b"), None))]),
            ..Rec::default()
        },
    ));
    fs::write(b.home().join("x\u{1b}[2J\u{9b}.json"), "{}").expect("write");
    let text = markdown(&b.board(&["--width", "100"]));
    for c in ['\u{1b}', '\u{7}', '\u{9b}', '\u{202e}', '\u{2028}', '\u{0}'] {
        assert!(!text.contains(c), "{c:?}");
    }
    assert!(text.contains("evil\\x1b]0;pwn\\x07\\u202e"));
    assert!(text.contains("x\\x1b[2J\\x9b"));
}

/// test_board.py Rendering.test_the_escape_guard_passes_plain_text_unchanged
#[test]
fn test_the_escape_guard_passes_plain_text_unchanged() {
    use rexlead::json::Text;
    assert_eq!(
        rexlead::board::visible(&Text::from("plain board · 人 é")),
        "plain board · 人 é"
    );
    assert_eq!(
        rexlead::board::visible(&Text::from("a\\b\u{1b}\u{2028}")),
        "a\\\\b\\x1b\\u2028"
    );
}

/// test_board.py Rendering.test_a_refresh_reflects_the_records_as_they_are_now
#[test]
fn test_a_refresh_reflects_the_records_as_they_are_now() {
    let b = Board::new("b38");
    let w = || workers(vec![("dev", worker(&[1], Some("b"), None))]);
    b.put(&record(
        "t",
        &b.main_repo,
        Rec {
            workers: w(),
            ..Rec::default()
        },
    ));
    assert_eq!(at(&b.row(&b.board(&[]), "t"), &["stage"]), &s("develop"));
    b.put(&record(
        "t",
        &b.main_repo,
        Rec {
            workers: w(),
            attention: vec![obligation("a1", 4, false)],
            ..Rec::default()
        },
    ));
    assert_eq!(
        at(&b.row(&b.board(&[]), "t"), &["stage"]),
        &s("needs-human")
    );
}

/// test_board.py Filtering.test_project_selects_by_main_checkout_and_keeps_the_unresolved_bucket
#[test]
fn test_project_selects_by_main_checkout_and_keeps_the_unresolved_bucket() {
    let b = Board::new("b39");
    let other = make_repo(&b.tmp().join("other"));
    let linked = b.tmp().join("wt").join("proj-dev");
    git(
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "team/a-dev",
            &linked.display().to_string(),
        ],
        Some(Path::new(&b.main_repo)),
    );
    b.put(&record("a", &b.main_repo, Rec::default()));
    b.put(&record("b", &other, Rec::default()));
    fs::write(b.home().join("broken.json"), "{").expect("write");
    let result = b.board(&["--project", &linked.display().to_string()]);
    assert_eq!(repos(&result), [s(&b.main_repo), Value::Null]);
}

/// test_board.py Filtering.test_an_empty_selected_project_is_still_shown
#[test]
fn test_an_empty_selected_project_is_still_shown() {
    let b = Board::new("b40");
    let result = b.board(&["--project", &b.main_repo]);
    assert_eq!(repos(&result), [s(&b.main_repo)]);
    assert_eq!(at(&result, &["projects", "0", "tasks"]), &j("[]"));
    assert!(markdown(&result).contains("No task records for this project."));
}

/// test_board.py Filtering.test_a_file_names_its_directory_project
#[test]
fn test_a_file_names_its_directory_project() {
    let b = Board::new("b41");
    let inside = Path::new(&b.main_repo).join("notes.txt");
    fs::write(&inside, "x").expect("write");
    assert_eq!(
        repos(&b.board(&["--project", &inside.display().to_string()])),
        [s(&b.main_repo)]
    );
}

/// test_board.py Filtering.test_an_unresolvable_project_fails
#[test]
fn test_an_unresolvable_project_fails() {
    let b = Board::new("b42");
    let (exit, out, err) =
        b.run_board(&["--project", &b.tmp().join("nowhere").display().to_string()]);
    assert_eq!((exit, out.as_str()), (1, ""));
    let envelope = json::loads(err.trim_end(), json::Options::default()).expect("envelope");
    assert_eq!(at(&envelope, &["error", "code"]), &s("project_unresolved"));
}

/// A fake `openusage` that prints `stdout` and exits `code`.
fn openusage(b: &Board, stdout: &str, code: i32) -> PathBuf {
    let out = b.tmp().join("openusage.out");
    fs::write(&out, stdout).expect("fake output");
    let bin = b.tmp().join("openusage");
    support::install_script(
        &bin,
        &format!("#!/bin/sh\ncat '{}'\nexit {code}\n", out.display()),
    );
    bin
}

fn usage_board(b: &Board, bin: &Path, width: &str) -> Value {
    let args = [OsString::from("--width"), OsString::from(width)];
    let (exit, out, err) = b.run_board_with(&b.home(), &args, Some(bin));
    assert_eq!((exit, err.as_str()), (0, ""), "{err}");
    json::loads(&out, json::Options::default()).expect("JSON")
}

/// The usage object of an unknown kind, as JSON text.
fn unknown(reason: &str) -> String {
    format!(
        r#"{{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "{reason}"}}"#
    )
}

const NOT_APPLICABLE: &str = r#"{"state": "not_applicable", "used_percent": null, "window": null, "resets_at": null, "reason": null}"#;

/// Every kind's usage when openusage gave nothing, for `reason`.
fn all_unknown(reason: &str) -> Value {
    let u = unknown(reason);
    j(&format!(
        r#"{{"agy": {u}, "claude": {u}, "codex": {u}, "copilot": {u}, "grok": {u}, "pi": {NOT_APPLICABLE}}}"#
    ))
}

#[test]
fn test_the_board_shows_every_kinds_usage_within_forty_columns() {
    let b = Board::new("usage");
    b.put(&record("a", &b.main_repo, Rec::default()));
    let account = |stale: bool, resources: &str| {
        format!(
            r#"{{"displayName": "Copilot · someone@example.com", "plan": "Pro someone@example.com", "fetchedAt": "2026-12-07T14:30:00.000Z", "expiresAt": "2026-12-07T14:40:00.000Z", "stale": {stale}, "resources": {resources}}}"#
        )
    };
    let bin = openusage(
        &b,
        &format!(
            r#"{{"schema": "openusage.limits.v2", "generatedAt": "2026-12-07T14:32:00.000Z", "providers": {{"codex@acct-1": {}, "copilot@acct-2": {}, "claude@acct-3": {}}}}}"#,
            account(
                false,
                r#"{"weekly": {"utilization": 0.42, "resetsAt": "2026-12-10T00:00:00.000Z"}}"#
            ),
            account(
                false,
                r#"{"premiumCredits": {"utilization": 1, "resetsAt": "2027-01-01T00:00:00.000Z"}}"#
            ),
            account(true, r#"{"weekly": {"utilization": 0.1}}"#),
        ),
        0,
    );
    let result = usage_board(&b, &bin, "40");
    assert_eq!(
        at(&result, &["usage"]),
        &j(&format!(
            r#"{{"agy": {}, "claude": {},
                "codex": {{"state": "known", "used_percent": 42, "window": "weekly", "resets_at": "2026-12-10T00:00:00+00:00", "reason": null}},
                "copilot": {{"state": "known", "used_percent": 100, "window": "premiumCredits", "resets_at": "2027-01-01T00:00:00+00:00", "reason": null}},
                "grok": {}, "pi": {NOT_APPLICABLE}}}"#,
            unknown("no_window"),
            unknown("stale"),
            unknown("no_window"),
        ))
    );
    let text = markdown(&result);
    for line in [
        "USAGE now, from openusage",
        "codex    42% weekly 12-10 00:00Z",
        "copilot 100% premiumCredits 01-01 00:00Z",
        "claude  unknown (stale)",
        "agy     unknown (no_window)",
        "pi      not applicable",
    ] {
        assert!(text.lines().any(|l| l == line), "{line}\n{text}");
    }
    let widest = text.lines().map(rexlead::board::cells).max().unwrap_or(0);
    assert!(widest <= 40, "{widest}\n{text}");
    let all = json::dumps(&result);
    for secret in ["example.com", "acct-", "Pro "] {
        assert!(!all.contains(secret), "{secret} leaked");
    }
}

#[test]
fn test_a_failing_or_missing_openusage_never_fails_the_board() {
    let b = Board::new("usage-failing");
    b.put(&record("a", &b.main_repo, Rec::default()));
    for (stdout, code, reason) in [
        ("not json", 0, "malformed"),
        (
            r#"{"schema": "openusage.limits.v2", "providers": {}}"#,
            4,
            "exit",
        ),
        (
            r#"{"schema": "openusage.limits.v2", "providers": {}}"#,
            2,
            "exit",
        ),
        (
            r#"{"schema": "other", "providers": {}}"#,
            0,
            "unsupported_schema",
        ),
        (
            r#"{"schema": "openusage.limits.v2", "providers": {}}"#,
            0,
            "no_window",
        ),
    ] {
        let bin = openusage(&b, stdout, code);
        let result = usage_board(&b, &bin, "80");
        assert_eq!(
            at(&result, &["usage"]),
            &all_unknown(reason),
            "{stdout} {code}"
        );
        assert_eq!(at(&result, &["projects"]).as_array().map(Vec::len), Some(1));
    }
    let gone = usage_board(&b, &b.tmp().join("no-openusage"), "80");
    assert_eq!(at(&gone, &["usage"]), &all_unknown("not_found"));
    assert!(markdown(&gone).contains("codex   unknown (not_found)"));
}

#[test]
fn test_an_openusage_that_cannot_start_warns_and_never_fails_the_board() {
    let b = Board::new("usage-broken");
    let bin = b.tmp().join("openusage");
    support::install_script(&bin, "#!/nonexistent/interpreter\n");
    let (exit, out, err) = b.run_board_with(&b.home(), &[], Some(&bin));
    assert_eq!(exit, 0, "{err}");
    assert!(err.starts_with("openusage could not be read ("), "{err}");
    let result = json::loads(&out, json::Options::default()).expect("JSON");
    assert_eq!(at(&result, &["usage", "codex", "state"]), &s("unknown"));
    assert!(json::dumps(at(&result, &["warnings"])).contains("openusage could not be read"));
}

#[test]
fn test_openusage_starts_without_the_worker_api_keys() {
    let b = Board::new("usage-keys");
    let seen = b.tmp().join("keys.log");
    let bin = b.tmp().join("openusage");
    support::install_script(
        &bin,
        &format!(
            "#!/bin/sh\necho \"xai=${{XAI_API_KEY+set}} anthropic=${{ANTHROPIC_API_KEY+set}} home=${{REX_TEAM_HOME+set}}\" > '{}'\nexit 4\n",
            seen.display()
        ),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rexlead"))
        .arg("board")
        .env_clear()
        .env("HOME", b.tmp().join("h"))
        .env("REX_TEAM_HOME", b.home())
        .env("REX_TEAM_OPENUSAGE_BIN", &bin)
        .env("XAI_API_KEY", "canary")
        .env("ANTHROPIC_API_KEY", "canary")
        .output()
        .expect("run rexlead");
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        fs::read_to_string(&seen).expect("the fake ran"),
        "xai= anthropic= home=set\n"
    );
}

#[test]
fn adviser_changes_hold_the_board_until_a_fresh_approval() {
    let b = Board::new("b-adv");
    for role in ["architect-2", "design-2"] {
        let mut reviews = vec![
            verdict("review", "c1", "approve", 7),
            verdict(role, "c1", "changes-requested", 8),
            verdict("test", "c1", "pass", 9),
        ];
        let row = gated(&b, reviews.clone(), &[1]);
        assert_eq!(at(&row, &["stage"]), &s("review"));
        assert!(at(&row, &["reason"]).as_str().unwrap().contains(role));
        reviews.push(verdict(role, "c1", "approve", 10));
        assert_eq!(at(&gated(&b, reviews, &[1]), &["stage"]), &s("gate"));
    }
}

#[test]
fn seated_adviser_needs_approval_on_this_candidate_before_gate() {
    let b = Board::new("b-adviser-current");
    for (tip, stage) in [("c0", "review"), ("c1", "gate")] {
        let spec = Rec {
            workers: workers(vec![
                ("dev", worker(&[1], Some("b"), Some(check("pass", 5)))),
                ("design", worker(&[2], None, None)),
            ]),
            ledger: vec![
                verdict("review", "c1", "approve", 7),
                verdict("design-2", tip, "approve", 8),
                verdict("test", "c1", "pass", 9),
            ],
            ..Rec::default()
        };
        b.put(&record("t", &b.main_repo, spec));
        assert_eq!(at(&b.row(&b.board(&[]), "t"), &["stage"]), &s(stage));
    }
}
