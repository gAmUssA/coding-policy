//! `status`, `down` and `suggest`, and the lead marker `up`, `spawn` and
//! `down` keep.
//! Retrospectives are written into the record as `team retro` saves them:
//! `retro` belongs to the gate port.

mod fake_rex;
mod support;

use fake_rex::{FakeRex, Fixture, git, git_out, head, s, spawning};
use rexlead::json::{self, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use support::{at, j, set};

fn spawn(
    f: &Fixture,
    fake: &Rc<FakeRex>,
    task: &str,
    role: &str,
    agent: &str,
    extra: &[&str],
) -> fake_rex::Ran {
    let mut argv = vec!["spawn", "--task", task, "--role", role, "--agent", agent];
    argv.extend_from_slice(extra);
    f.cli(fake, &argv)
}

fn down(f: &Fixture, fake: &Rc<FakeRex>, extra: &[&str]) -> fake_rex::Ran {
    let mut argv = vec!["down", "--task", "t1"];
    argv.extend_from_slice(extra);
    f.cli(fake, &argv)
}

fn worker_names(f: &Fixture) -> Vec<String> {
    at(&f.state(), &["workers"])
        .as_object()
        .map(|o| o.keys().map(|k| k.to_lossy()).collect())
        .unwrap_or_default()
}

fn strs(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = v
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Saves a retrospective for task `task` at the fixture's clock, as `team retro` writes it.
fn save_retro(f: &Fixture, task: &str) -> PathBuf {
    let path_record = f.scratch.record_path(task);
    let mut record = support::j(&std::fs::read_to_string(&path_record).expect("record"));
    let n = at(&record, &["retros"]).as_array().map_or(0, Vec::len) + 1;
    let dir = f.home().join(task).join("retros");
    std::fs::create_dir_all(&dir).expect("retros dir");
    let path = dir.join(format!("r{n}.md"));
    let text = format!("schema_version: 1\n\n# Retrospective r{n} — task {task}\n\nwhat held up\n");
    std::fs::write(&path, &text).expect("retro");
    let entry = rexlead::object! {
        "id" => format!("r{n}"),
        "path" => path.display().to_string(),
        "sha256" => support::sha256(text.as_bytes()),
        "at" => f.now().isoformat(),
        "covers" => j(r#"{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 1}"#),
    };
    if let Some(list) = record
        .as_object_mut()
        .and_then(|r| r.get_mut("retros"))
        .and_then(Value::as_array_mut)
    {
        list.push(entry);
    }
    std::fs::write(&path_record, json::dumps(&record)).expect("write");
    path
}

// ---- StatusDownTest

fn review(f: &Fixture, fake: &Rc<FakeRex>) -> Value {
    spawn(f, fake, "t1", "review", "codex", &["--read-only"]).out
}

#[test]
fn test_down_keeps_the_writer_worktree_and_removes_the_reviewer_checkout() {
    let f = Fixture::new("dn-keeps");
    let fake = FakeRex::new();
    let dev = f.spawned(&fake, "dev", &[]).out;
    assert_eq!(
        s(
            &f.cli(&fake, &["status", "--task", "t1"]).out,
            &["workers", "dev", "state"]
        ),
        "idle"
    );
    let rev = review(&f, &fake);
    let ran = down(&f, &fake, &[]);
    let mut closed = fake.closed();
    closed.sort();
    let mut blocks = vec![
        s(&dev, &["block"]).to_string(),
        s(&rev, &["block"]).to_string(),
    ];
    blocks.sort();
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"])), closed),
        (0, vec!["dev".to_string(), "review".to_string()], blocks)
    );
    assert_eq!(
        (
            strs(ran.out(&["worktrees_kept"])),
            strs(ran.out(&["worktrees_removed"]))
        ),
        (
            vec![s(&dev, &["worktree"]).to_string()],
            vec![s(&rev, &["worktree"]).to_string()]
        )
    );
    assert!(Path::new(s(&dev, &["worktree"])).is_dir());
    assert!(!Path::new(s(&rev, &["worktree"])).exists());
    assert!(worker_names(&f).is_empty());
}

#[test]
fn test_status_names_each_workers_block() {
    let f = Fixture::new("st-block");
    let fake = FakeRex::new();
    let dev = f.spawned(&fake, "dev", &[]).out;
    let rev = review(&f, &fake);
    let ran = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        (
            s(&ran.out, &["workers", "dev", "block"]),
            s(&ran.out, &["workers", "review", "block"])
        ),
        (s(&dev, &["block"]), s(&rev, &["block"]))
    );
    assert_ne!(s(&dev, &["block"]), s(&rev, &["block"]));
}

#[test]
fn test_down_reports_the_session_and_the_workers_left() {
    let f = Fixture::new("dn-left");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    review(&f, &fake);
    let session = s(&f.state(), &["session"]).to_string();
    assert!(session.starts_with("session:"), "{session}");
    let one = down(&f, &fake, &["--role", "dev"]);
    assert_eq!(
        (
            one.code,
            s(&one.out, &["session"]),
            one.out(&["workers_left"])
        ),
        (0, session.as_str(), &Value::int(1))
    );
    let all = down(&f, &fake, &[]);
    assert_eq!(
        (
            all.code,
            s(&all.out, &["session"]),
            all.out(&["workers_left"])
        ),
        (0, session.as_str(), &Value::int(0))
    );
    let calls = fake.state.borrow().calls.clone();
    assert!(
        calls.iter().all(|c| !c.iter().any(|a| a == "kill")),
        "{calls:?}"
    );
}

#[test]
fn test_down_removes_a_reviewer_checkout_the_tests_left_files_in() {
    let f = Fixture::new("dn-left-files");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let rev = review(&f, &fake);
    std::fs::write(
        Path::new(s(&rev, &["worktree"])).join(".coverage"),
        "data\n",
    )
    .expect("coverage");
    let ran = down(&f, &fake, &["--role", "review"]);
    assert_eq!(
        (ran.code, strs(ran.out(&["worktrees_removed"]))),
        (0, vec![s(&rev, &["worktree"]).to_string()])
    );
}

#[test]
fn test_a_checkout_down_cannot_remove_fails_and_is_retried() {
    let f = Fixture::new("dn-locked");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let rev = review(&f, &fake);
    git(&f.repo, &["worktree", "lock", s(&rev, &["worktree"])]);
    let ran = down(&f, &fake, &["--role", "review"]);
    assert_eq!((ran.code, ran.code()), (1, "worktree_remove_failed"));
    assert!(worker_names(&f).contains(&"review".to_string()));
    git(&f.repo, &["worktree", "unlock", s(&rev, &["worktree"])]);
    let ran = down(&f, &fake, &["--role", "review"]);
    assert_eq!(
        (ran.code, strs(ran.out(&["worktrees_removed"]))),
        (0, vec![s(&rev, &["worktree"]).to_string()])
    );
    assert!(!worker_names(&f).contains(&"review".to_string()));
}

fn moved_checkout_is_kept(name: &str, step: &[&str]) {
    let f = Fixture::new(name);
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let rev = review(&f, &fake);
    let dir = PathBuf::from(s(&rev, &["worktree"]));
    git(&dir, step);
    std::fs::write(dir.join("notes.txt"), "unsaved\n").expect("notes");
    let ran = down(&f, &fake, &["--role", "review"]);
    assert_eq!((ran.code, ran.code()), (1, "worktree_remove_failed"));
    assert!(dir.join("notes.txt").exists());
    assert!(worker_names(&f).contains(&"review".to_string()));
}

#[test]
fn test_down_keeps_a_reviewer_checkout_someone_put_on_a_branch() {
    moved_checkout_is_kept("dn-branch", &["checkout", "-q", "-b", "keep-me"]);
}

#[test]
fn test_down_keeps_a_reviewer_checkout_on_a_branch_named_detached() {
    moved_checkout_is_kept(
        "dn-detached-name",
        &["checkout", "-q", "-b", "detached-fix"],
    );
}

#[test]
fn test_down_keeps_a_reviewer_checkout_with_a_new_commit() {
    moved_checkout_is_kept(
        "dn-new-commit",
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "work",
        ],
    );
}

#[test]
fn test_down_refuses_when_rex_cannot_list_the_blocks() {
    let f = Fixture::new("dn-bad-blocks");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    fake.with(|s| s.bad_blocks = true);
    let ran = down(&f, &fake, &[]);
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert!(worker_names(&f).contains(&"dev".to_string()));
}

#[test]
fn test_down_of_a_tab_closed_by_hand_forgets_the_worker() {
    let f = Fixture::new("dn-closed-by-hand");
    let fake = FakeRex::new();
    let out = f.spawned(&fake, "dev", &[]).out;
    let block = s(&out, &["block"]).to_string();
    fake.with(|s| s.statuses.retain(|(b, _)| *b != block));
    let ran = down(&f, &fake, &["--role", "dev"]);
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"])), fake.closed()),
        (0, vec!["dev".to_string()], vec![])
    );
    assert!(worker_names(&f).is_empty());
}

#[test]
fn down_of_an_unknown_role_is_no_worker_and_closes_nothing() {
    let f = Fixture::new("dn-unknown");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = down(&f, &fake, &["--role", "review"]);
    assert_eq!((ran.code, ran.code()), (1, "no_worker"));
    assert!(fake.closed().is_empty());
}

// ---- TransitionCoverageTest

fn assigned(f: &Fixture, fake: &Rc<FakeRex>, role: &str) -> String {
    let block = s(&f.spawned(fake, role, &[]).out, &["block"]).to_string();
    let brief = f.brief.display().to_string();
    f.cli(
        fake,
        &["assign", "--task", "t1", "--role", role, "--brief", &brief],
    );
    block
}

fn tick(f: &Fixture) {
    f.offset.set(f.offset.get() + 60.0);
}

fn coverage(name: &str) -> (Fixture, Rc<FakeRex>) {
    let f = Fixture::new(name);
    f.expects_retro_refusal.set(true);
    (f, FakeRex::new())
}

#[test]
fn test_down_of_a_worker_with_an_assignment_is_refused_without_a_retrospective() {
    let (f, fake) = coverage("tc-refused");
    assigned(&f, &fake, "dev");
    let ran = down(&f, &fake, &[]);
    assert_eq!((ran.code, ran.code()), (1, "retro_required"));
    assert!(ran.message().contains("dev"));
    assert!(ran.message().contains("team retro --task t1"));
    assert!(worker_names(&f).contains(&"dev".to_string()));
}

#[test]
fn test_a_retrospective_saved_after_the_assignment_lets_it_go() {
    let (f, fake) = coverage("tc-after");
    assigned(&f, &fake, "dev");
    tick(&f);
    save_retro(&f, "t1");
    let ran = down(&f, &fake, &[]);
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"]))),
        (0, vec!["dev".to_string()])
    );
}

#[test]
fn test_a_retrospective_older_than_the_latest_assignment_does_not_cover_it() {
    let (f, fake) = coverage("tc-older");
    assigned(&f, &fake, "dev");
    tick(&f);
    save_retro(&f, "t1");
    tick(&f);
    let brief = f.brief.display().to_string();
    f.cli(
        &fake,
        &["assign", "--task", "t1", "--role", "dev", "--brief", &brief],
    );
    let ran = down(&f, &fake, &[]);
    assert_eq!((ran.code, ran.code()), (1, "retro_required"));
}

#[test]
fn test_one_retrospective_covers_a_batch_of_workers() {
    let (f, fake) = coverage("tc-batch");
    assigned(&f, &fake, "dev");
    assigned(&f, &fake, "review");
    tick(&f);
    save_retro(&f, "t1");
    let ran = down(&f, &fake, &[]);
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"]))),
        (0, vec!["dev".to_string(), "review".to_string()])
    );
}

#[test]
fn test_only_the_worker_assigned_after_the_retrospective_is_named() {
    let (f, fake) = coverage("tc-named");
    assigned(&f, &fake, "dev");
    tick(&f);
    save_retro(&f, "t1");
    tick(&f);
    assigned(&f, &fake, "review");
    let ran = down(&f, &fake, &[]);
    assert_eq!(ran.code, 1);
    assert!(ran.message().contains("of review"));
    assert!(!ran.message().contains("dev,"));
    assert_eq!(down(&f, &fake, &["--role", "dev"]).code, 0);
}

#[test]
fn test_a_worker_that_never_had_an_assignment_needs_no_retrospective() {
    let (f, fake) = coverage("tc-never");
    f.spawned(&fake, "dev", &[]);
    let ran = down(&f, &fake, &[]);
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"]))),
        (0, vec!["dev".to_string()])
    );
}

#[test]
fn test_a_refused_down_closes_nothing() {
    let (f, fake) = coverage("tc-closes-nothing");
    let block = assigned(&f, &fake, "dev");
    down(&f, &fake, &[]);
    assert!(fake.status_of(&block).is_some());
    assert!(fake.closed().is_empty());
}

#[test]
fn test_a_missing_or_changed_retrospective_does_not_cover_it() {
    let (f, fake) = coverage("tc-changed");
    assigned(&f, &fake, "dev");
    tick(&f);
    let path = save_retro(&f, "t1");
    let text = std::fs::read_to_string(&path).expect("retro");
    std::fs::write(&path, text + "edited\n").expect("edit");
    assert_eq!(down(&f, &fake, &[]).code(), "retro_required");
    std::fs::remove_file(&path).expect("unlink");
    assert_eq!(down(&f, &fake, &[]).code(), "retro_required");
}

// ---- MarkerLifecycleTest

fn lead(name: &str) -> (Fixture, PathBuf) {
    let f = Fixture::new(name);
    f.set_env("REX_SESSION", "session:01a2-lead");
    let marker = f.home().join("leads").join("01a2-lead");
    (f, marker)
}

fn up(f: &Fixture, fake: &Rc<FakeRex>, task: &str) -> fake_rex::Ran {
    let repo = f.repo_str();
    f.cli(fake, &["up", "--task", task, "--repo", &repo])
}

fn spawn_dev(f: &Fixture, fake: &Rc<FakeRex>, task: &str, role: &str) -> fake_rex::Ran {
    spawn(f, fake, task, role, "claude", &[])
}

fn down_task(f: &Fixture, fake: &Rc<FakeRex>, task: &str) -> fake_rex::Ran {
    f.cli(fake, &["down", "--task", task])
}

fn warned(ran: &fake_rex::Ran, all: &[&str]) -> bool {
    ran.warnings
        .iter()
        .any(|w| all.iter().all(|piece| w.contains(piece)))
}

fn record_of(f: &Fixture, task: &str) -> PathBuf {
    f.scratch.record_path(task)
}

fn read(path: &Path) -> Value {
    support::j(&std::fs::read_to_string(path).expect("record"))
}

/// A `lead-*` record saved before `up` refused the prefix is no new task: a repeated `up` reuses it.
#[test]
fn test_up_on_an_existing_record_in_the_lead_lock_namespace_reuses_it() {
    let (f, _) = lead("mk-lead-task");
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake, "t1").code, 0);
    let mut record = read(&record_of(&f, "t1"));
    set(&mut record, &["task"], Value::str("lead-x"));
    std::fs::write(record_of(&f, "lead-x"), json::dumps(&record)).expect("lead-x record");
    let ran = up(&f, &fake, "lead-x");
    assert_eq!(
        (ran.code, ran.out(&["task"]), ran.out(&["reused"])),
        (0, &Value::str("lead-x"), &Value::from(true))
    );
    assert_eq!(
        at(&read(&record_of(&f, "lead-x")), &["task"]),
        &Value::str("lead-x")
    );
}

/// Only a regular-file record that loads keeps a `lead-*` id: any other entry at its path is
/// refused before the lock, and the entry is left as it was.
#[test]
fn test_up_refuses_a_lead_task_whose_entry_is_no_loadable_regular_record() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
    let (f, _) = lead("mk-lead-entry");
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake, "t1").code, 0);
    let mut record = read(&record_of(&f, "t1"));
    set(&mut record, &["task"], Value::str("lead-x"));
    let valid = f.root().join("valid-lead-x.json");
    std::fs::write(&valid, json::dumps(&record)).expect("valid record elsewhere");
    let path = record_of(&f, "lead-x");
    let lock = f.home().join("lead-x.lock");
    type Make<'a> = Box<dyn Fn(&Path) + 'a>;
    let entries: [(&str, Make<'_>); 5] = [
        (
            "a dangling symlink",
            Box::new(|p: &Path| symlink(f.root().join("missing.json"), p).expect("symlink")),
        ),
        (
            "a symlink to a valid record",
            Box::new(|p: &Path| symlink(&valid, p).expect("symlink")),
        ),
        (
            "a directory",
            Box::new(|p: &Path| std::fs::create_dir(p).expect("mkdir")),
        ),
        (
            "an unreadable record",
            Box::new(|p: &Path| {
                std::fs::write(p, json::dumps(&record)).expect("record");
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o000)).expect("chmod");
            }),
        ),
        (
            "a record that does not load",
            Box::new(|p: &Path| std::fs::write(p, "{").expect("corrupt")),
        ),
    ];
    for (what, make) in entries {
        make(&path);
        let before = std::fs::symlink_metadata(&path).expect("the entry");
        let ran = up(&f, &fake, "lead-x");
        assert_eq!(
            (ran.code, ran.code()),
            (2, "usage_error"),
            "{what}: {:?}",
            ran.out
        );
        assert!(
            ran.message().contains("lead-") && ran.message().contains("pick another task id"),
            "{what}: {}",
            ran.message()
        );
        let after = std::fs::symlink_metadata(&path).expect("the entry stays");
        assert_eq!(
            (after.file_type(), after.len(), after.mode()),
            (before.file_type(), before.len(), before.mode()),
            "{what}"
        );
        assert!(!lock.exists(), "{what}: the refused up took the lock");
        if after.is_dir() {
            std::fs::remove_dir(&path).expect("rmdir");
        } else {
            std::fs::remove_file(&path).expect("unlink");
        }
    }
}

#[test]
fn test_an_up_that_fails_leaves_no_marker() {
    let (f, marker) = lead("mk-failed-up");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    std::fs::remove_file(&marker).expect("unlink");
    let other = f.root().join("other-repo");
    std::fs::create_dir_all(&other).expect("other");
    git(&other, &["init", "-q", "-b", "main"]);
    git(
        &other,
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
    let ran = f.cli(
        &fake,
        &["up", "--task", "t1", "--repo", &other.display().to_string()],
    );
    assert_eq!(
        (ran.code, ran.code(), marker.exists()),
        (1, "repo_mismatch", false)
    );
}

#[test]
fn test_a_marker_that_cannot_be_written_never_fails_up() {
    let (f, _) = lead("mk-unwritable");
    std::fs::create_dir_all(f.home()).expect("home");
    std::fs::write(f.home().join("leads"), "a file where the directory goes").expect("file");
    let ran = up(&f, &FakeRex::new(), "t1");
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(false)));
    assert_eq!(ran.warnings.len(), 1, "{:?}", ran.warnings);
    assert!(ran.warnings[0].contains("could not write the lead marker"));
    assert_eq!(
        at(&ran.out, &["warnings"]),
        &Value::Array(vec![Value::str(ran.warnings[0].as_str())])
    );
}

#[test]
fn test_closing_every_worker_of_the_only_round_removes_the_marker() {
    let (f, marker) = lead("mk-close-all");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    spawn_dev(&f, &fake, "t1", "dev");
    assert!(marker.exists());
    spawn_dev(&f, &fake, "t1", "review");
    f.cli(&fake, &["down", "--task", "t1", "--role", "dev"]);
    assert!(marker.exists());
    f.cli(&fake, &["down", "--task", "t1", "--role", "review"]);
    assert!(!marker.exists());
}

#[test]
fn test_another_round_the_terminal_still_leads_keeps_the_marker() {
    let (f, marker) = lead("mk-other-round");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    spawn_dev(&f, &fake, "t2", "dev");
    spawn_dev(&f, &fake, "t1", "dev");
    down_task(&f, &fake, "t1");
    assert!(marker.exists());
    down_task(&f, &fake, "t2");
    assert!(!marker.exists());
}

#[test]
fn test_spawning_after_a_release_marks_the_terminal_again() {
    let (f, marker) = lead("mk-respawn");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    spawn_dev(&f, &fake, "t1", "dev");
    down_task(&f, &fake, "t1");
    assert!(!marker.exists());
    assert_eq!(spawn_dev(&f, &fake, "t2", "dev").code, 0);
    assert_eq!(
        std::fs::read_to_string(&marker).expect("marker"),
        "schema_version: 1\n"
    );
}

#[test]
fn test_a_record_of_a_version_this_plugin_does_not_read_keeps_the_marker() {
    let (f, marker) = lead("mk-newer-keeps");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    let other = record_of(&f, "t2");
    let mut record = read(&other);
    set(&mut record, &["schema_version"], Value::int(17));
    std::fs::write(&other, json::dumps(&record)).expect("write");
    down_task(&f, &fake, "t1");
    assert!(marker.exists());
}

#[test]
fn test_a_record_of_a_readable_version_with_the_wrong_shape_keeps_the_marker() {
    let (f, marker) = lead("mk-wrong-shape");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    let other = record_of(&f, "t2");
    for broken in [
        r#"{"schema_version": 12, "task": "t2"}"#,
        r#"{"schema_version": 12, "workers": [], "lead_session": "x"}"#,
        "[]",
    ] {
        std::fs::write(&other, broken).expect("write");
        down_task(&f, &fake, "t1");
        assert!(marker.exists(), "{broken}");
    }
}

#[test]
fn test_a_marker_that_cannot_be_removed_never_fails_down() {
    let (f, marker) = lead("mk-unremovable");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    spawn_dev(&f, &fake, "t1", "dev");
    std::fs::remove_file(&marker).expect("unlink");
    let leads = marker.parent().expect("leads").to_path_buf();
    std::fs::remove_dir(&leads).expect("rmdir");
    std::fs::write(&leads, "a file where the directory goes").expect("file");
    let ran = down_task(&f, &fake, "t1");
    assert_eq!(
        (ran.code, strs(ran.out(&["closed"]))),
        (0, vec!["dev".to_string()])
    );
    assert_eq!(ran.warnings.len(), 1, "{:?}", ran.warnings);
    assert!(ran.warnings[0].contains("could not remove the lead marker"));
    assert_eq!(down_task(&f, &fake, "t1").code, 0);
}

#[test]
fn test_a_reconnecting_spawn_marks_the_terminal_again() {
    let (f, marker) = lead("mk-reconnect");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    spawn_dev(&f, &fake, "t1", "dev");
    std::fs::remove_file(&marker).expect("unlink");
    let out = spawn_dev(&f, &fake, "t1", "dev").out;
    assert_eq!(
        (at(&out, &["reused"]), marker.exists()),
        (&Value::from(true), true)
    );
}

/// A `rex` shared by separate processes: one session, every launched block listed live.
const PROCESS_REX: &str = r#"#!/bin/sh
s="$(dirname "$0")/../rex-state"
case "$1" in
  ls) printf '%s' '{"sessions": [{"session_id": "session:s1", "label": "team"}]}' ;;
  new) printf '%s' '{"session_id": "session:s1", "initial_windows": [{"window_id": "window:shell", "block_ids": ["block:lead"]}]}' ;;
  run) echo "block:b$$" >> "$s/blocks"; printf '{"window_id": "window:w%s", "block_ids": ["block:b%s"], "revision": 2}' "$$" "$$" ;;
  do)
    case "$5" in
      *set_window_label*) printf '%s' '[{"revision":3}]' ;;
      *list_blocks*)
        out='{"blocks": [{"block_id": "block:lead"}'
        while read -r b; do out="$out, {\"block_id\": \"$b\"}"; done < "$s/blocks"
        printf '%s]}' "$out" ;;
      *) printf '%s' '{"records": [{"app": "claude-code", "state": "idle", "updated_at": "2026-12-07T09:31:00-05:00"}]}' ;;
    esac ;;
  events) exec sleep 1 ;;
  capture) printf 'welcome\n' ;;
  api|send-key|block) ;;
  *) exit 9 ;;
esac
"#;

#[test]
fn test_spawns_and_downs_of_two_tasks_in_separate_processes_never_leave_a_lead_with_workers_unmarked()
 {
    // Two processes of the built binary, as Python forks two: each its own store, excluded by `flock`.
    // One repository per task, so git's own lock files never race; the marker is what is under test.
    let (f, marker) = lead("mk-concurrent");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    let second = f.root().join("repo2");
    std::fs::create_dir_all(&second).expect("repo2");
    git(&second, &["init", "-q", "-b", "main"]);
    git(
        &second,
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "init",
        ],
    );
    let second = second.display().to_string();
    assert_eq!(
        f.cli(&fake, &["up", "--task", "t2", "--repo", &second])
            .code,
        0
    );
    let bin = f.root().join("bin");
    let state = f.root().join("rex-state");
    std::fs::create_dir_all(&bin).expect("bin");
    std::fs::create_dir_all(&state).expect("rex state");
    std::fs::write(state.join("blocks"), "").expect("blocks");
    for (name, body) in [("rex", PROCESS_REX), ("claude", "#!/bin/sh\nexit 0\n")] {
        std::fs::write(bin.join(name), body).expect("fake");
        std::fs::set_permissions(
            bin.join(name),
            std::os::unix::fs::PermissionsExt::from_mode(0o755),
        )
        .expect("chmod");
    }
    let mut env: Vec<(String, std::ffi::OsString)> = f.env.borrow().clone();
    env.push(("REX_TEAM_REX_BIN".into(), bin.join("rex").into_os_string()));
    let mut path = bin.into_os_string();
    path.push(":/usr/bin:/bin");
    if let Some(dir) = std::env::var_os("PATH") {
        path.push(":");
        path.push(dir);
    }
    env.push(("PATH".into(), path));
    let threads: Vec<_> = ["t2", "t1"]
        .into_iter()
        .map(|task| {
            let env = env.clone();
            std::thread::spawn(move || {
                for _ in 0..3 {
                    for argv in [
                        vec![
                            "spawn", "--task", task, "--role", "dev", "--agent", "claude",
                        ],
                        vec!["down", "--task", task],
                    ] {
                        let done = {
                            let _fork = spawning();
                            std::process::Command::new(env!("CARGO_BIN_EXE_rexlead"))
                                .args(&argv)
                                .env_clear()
                                .envs(env.iter().map(|(k, v)| (k, v)))
                                .output()
                                .expect("rexlead")
                        };
                        assert_eq!(
                            done.status.code(),
                            Some(0),
                            "{argv:?}: {}",
                            String::from_utf8_lossy(&done.stderr)
                        );
                    }
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().expect("the command thread");
    }
    let leading: Vec<&str> = ["t1", "t2"]
        .into_iter()
        .filter(|t| {
            at(&read(&record_of(&f, t)), &["workers"])
                .as_object()
                .is_some_and(|w| !w.is_empty())
        })
        .collect();
    assert_eq!((leading, marker.exists()), (vec![], false));
}

#[test]
fn test_another_round_whose_workers_are_gone_from_rex_no_longer_keeps_the_marker() {
    let (f, marker) = lead("mk-gone-workers");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    let block = s(&spawn_dev(&f, &fake, "t2", "dev").out, &["block"]).to_string();
    spawn_dev(&f, &fake, "t1", "dev");
    fake.with(|s| s.statuses.retain(|(b, _)| *b != block));
    down_task(&f, &fake, "t1");
    assert!(!marker.exists());
}

#[test]
fn test_another_round_whose_session_is_gone_from_rex_no_longer_keeps_the_marker() {
    let (f, marker) = lead("mk-gone-session");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    spawn_dev(&f, &fake, "t2", "dev");
    spawn_dev(&f, &fake, "t1", "dev");
    fake.with(|s| s.live.clear());
    down_task(&f, &fake, "t1");
    assert!(!marker.exists());
}

#[test]
fn test_rex_unable_to_answer_keeps_the_marker_and_says_so() {
    let (f, marker) = lead("mk-rex-unable");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    spawn_dev(&f, &fake, "t2", "dev");
    spawn_dev(&f, &fake, "t1", "dev");
    let other = record_of(&f, "t2");
    let mut record = read(&other);
    set(
        &mut record,
        &["session"],
        Value::str("session:t2-elsewhere"),
    );
    std::fs::write(&other, json::dumps(&record)).expect("write");
    fake.with(|s| {
        s.live.push("session:t2-elsewhere".into());
        s.bad_sessions.insert("session:t2-elsewhere".into());
    });
    let ran = down_task(&f, &fake, "t1");
    assert!(marker.exists());
    assert!(
        warned(
            &ran,
            &["Rex could not confirm the workers of t2", "rex whoami"]
        ),
        "{:?}",
        ran.warnings
    );
}

#[test]
fn test_a_malformed_record_of_any_readable_version_keeps_the_marker_and_says_so() {
    let (f, marker) = lead("mk-malformed");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    let other = record_of(&f, "t2");
    let good = read(&other);
    let mut zero = good.clone();
    set(&mut zero, &["schema_version"], Value::int(0));
    let mut no_stows = good.clone();
    support::del(&mut no_stows, &["stows"]);
    let mut bad_worker = good.clone();
    set(
        &mut bad_worker,
        &["workers"],
        j(r#"{"dev": {"agent": "claude"}}"#),
    );
    let mut other_task = good.clone();
    set(&mut other_task, &["task"], Value::str("other"));
    for (broken, is_zero) in [
        (zero, true),
        (no_stows, false),
        (bad_worker, false),
        (other_task, false),
    ] {
        std::fs::write(&other, json::dumps(&broken)).expect("write");
        let ran = down_task(&f, &fake, "t1");
        assert!(marker.exists(), "{broken:?}");
        assert!(
            warned(
                &ran,
                &[
                    "keeping the lead marker",
                    "t2.json",
                    "then run `team down` again"
                ]
            ),
            "{:?}",
            ran.warnings
        );
        if is_zero {
            assert!(
                warned(
                    &ran,
                    &["invalid schema_version (0)", "restore it from a backup"]
                ),
                "{:?}",
                ran.warnings
            );
        }
    }
}

#[test]
fn test_a_newer_schema_version_tells_the_operator_to_update() {
    let (f, marker) = lead("mk-newer");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    let other = record_of(&f, "t2");
    let mut record = read(&other);
    set(&mut record, &["schema_version"], Value::int(99));
    std::fs::write(&other, json::dumps(&record)).expect("write");
    let ran = down_task(&f, &fake, "t1");
    assert!(marker.exists());
    assert!(
        warned(
            &ran,
            &[
                "schema_version 99, newer than this plugin reads",
                "update coding-policy"
            ]
        ),
        "{:?}",
        ran.warnings
    );
}

/// Task t2 is led by this terminal and holds a live worker, stored as schema version 7.
fn older_round_with_a_live_worker(f: &Fixture, fake: &Rc<FakeRex>) -> PathBuf {
    up(f, fake, "t1");
    up(f, fake, "t2");
    spawn_dev(f, fake, "t2", "dev");
    spawn_dev(f, fake, "t1", "dev");
    let other = record_of(f, "t2");
    let mut record = read(&other);
    set(&mut record, &["schema_version"], Value::int(7));
    support::del(&mut record, &["prior_fixes"]);
    support::del(&mut record, &["retros"]);
    support::del(&mut record, &["title"]);
    support::del(&mut record, &["workers", "dev", "allow_all"]);
    support::del(&mut record, &["workers", "dev", "launch_mode"]);
    std::fs::write(&other, json::dumps(&record)).expect("write");
    other
}

fn drop_t2_workers(fake: &Rc<FakeRex>, other: &Path) {
    let blocks: Vec<String> = at(&read(other), &["workers"])
        .as_object()
        .map(|w| {
            w.iter()
                .map(|(_, w)| s(w, &["block"]).to_string())
                .collect()
        })
        .unwrap_or_default();
    fake.with(|s| s.statuses.retain(|(b, _)| !blocks.contains(b)));
}

#[test]
fn test_an_older_record_is_migrated_by_the_owner_before_it_decides_the_marker() {
    let (f, marker) = lead("mk-migrate");
    let fake = FakeRex::new();
    let other = older_round_with_a_live_worker(&f, &fake);
    down_task(&f, &fake, "t1");
    let migrated = read(&other);
    assert_eq!(
        (
            at(&migrated, &["schema_version"]),
            at(&migrated, &["retros"])
        ),
        (&Value::int(16), &j("[]"))
    );
    assert!(marker.exists(), "its live worker still holds the terminal");
}

#[test]
fn test_a_migrated_record_whose_workers_are_gone_releases_the_marker() {
    let (f, marker) = lead("mk-migrate-gone");
    let fake = FakeRex::new();
    let other = older_round_with_a_live_worker(&f, &fake);
    drop_t2_workers(&fake, &other);
    down_task(&f, &fake, "t1");
    assert_eq!(at(&read(&other), &["schema_version"]), &Value::int(16));
    assert!(!marker.exists());
}

/// Holds `<task>.lock` as another command would, on its own open file.
fn hold(f: &Fixture, task: &str) -> std::fs::File {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(f.home().join(format!("{task}.lock")))
        .expect("lock file");
    file.lock().expect("flock");
    file
}

#[test]
fn test_an_older_record_whose_lock_is_busy_keeps_the_marker_and_is_left_alone() {
    let (f, marker) = lead("mk-busy-older");
    let fake = FakeRex::new();
    let other = older_round_with_a_live_worker(&f, &fake);
    let before = std::fs::read_to_string(&other).expect("before");
    drop_t2_workers(&fake, &other);
    let held = hold(&f, "t2"); // another command holds t2 while t1 is closed
    let ran = down_task(&f, &fake, "t1");
    drop(held);
    assert!(marker.exists());
    assert_eq!(std::fs::read_to_string(&other).expect("after"), before);
    assert!(
        warned(&ran, &["held by another command", "run `team down` again"]),
        "{:?}",
        ran.warnings
    );
    down_task(&f, &fake, "t1");
    assert!(!marker.exists());
}

#[test]
fn test_a_record_whose_lock_is_busy_is_not_read_at_all_whatever_its_version() {
    let (f, marker) = lead("mk-busy-unread");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    std::fs::write(record_of(&f, "t2"), "{not json").expect("unreadable");
    let held = hold(&f, "t2");
    let ran = down_task(&f, &fake, "t1");
    drop(held);
    assert!(marker.exists());
    assert!(
        warned(&ran, &["held by another command and was not read"]),
        "{:?}",
        ran.warnings
    );
    assert!(!warned(&ran, &["cannot be read"]), "{:?}", ran.warnings);
}

#[test]
fn test_warnings_ride_in_the_json_result_because_the_launcher_drops_stderr_on_success() {
    let (f, _) = lead("mk-warnings");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    up(&f, &fake, "t2");
    std::fs::write(record_of(&f, "t2"), "{not json").expect("unreadable");
    let ran = down_task(&f, &fake, "t1");
    assert_eq!(ran.code, 0);
    let warnings = ran
        .out(&["warnings"])
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0]
            .as_str()
            .unwrap_or_default()
            .contains("t2.json cannot be read")
    );
    let echoed: Vec<String> = warnings
        .iter()
        .map(|w| w.as_str().unwrap_or_default().to_string())
        .collect();
    assert_eq!(echoed, ran.warnings);
}

#[test]
fn test_a_down_with_nothing_to_warn_about_carries_no_warnings_field() {
    let (f, _) = lead("mk-no-warnings");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    assert!(at(&down_task(&f, &fake, "t1").out, &["warnings"]).is_null());
}

#[test]
fn test_a_record_of_a_version_before_leads_existed_never_keeps_the_marker() {
    let (f, marker) = lead("mk-pre-leads");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    let other = record_of(&f, "t2");
    std::fs::write(
        &other,
        r#"{"schema_version": 6, "task": "t2", "repo": "/r", "base": "b", "session": "s", "workers": {}, "diagnoses": [], "ledger": [], "attention": [], "stows": []}"#,
    )
    .expect("v6");
    down_task(&f, &fake, "t1");
    assert!(!marker.exists());
    assert_eq!(
        at(&read(&other), &["schema_version"]),
        &Value::int(16),
        "the owner migrated it on reading"
    );
}

#[test]
fn test_a_record_that_cannot_be_read_keeps_the_marker() {
    let (f, marker) = lead("mk-unreadable");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    // Written directly: an `up t2` here would take t2's lock in this process, and a git child another
    // test thread forks meanwhile can hold that lock past its release, which reads as busy, not unreadable.
    std::fs::write(record_of(&f, "t2"), "{not json").expect("unreadable");
    let ran = down_task(&f, &fake, "t1");
    assert!(marker.exists());
    assert!(
        warned(
            &ran,
            &[
                "t2.json cannot be read",
                "check its permissions, or restore or remove it"
            ]
        ),
        "{:?}",
        ran.warnings
    );
}

#[test]
fn test_the_release_never_removes_another_terminals_marker() {
    let (f, marker) = lead("mk-theirs");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    let theirs = marker.parent().expect("leads").join("someone-else");
    std::fs::write(&theirs, "schema_version: 1\n").expect("theirs");
    down_task(&f, &fake, "t1");
    assert_eq!((marker.exists(), theirs.exists()), (false, true));
}

// ---- SuggestTest

const ALL: [&str; 6] = ["agy", "claude", "codex", "copilot", "grok", "pi"];

fn suggest(
    f: &Fixture,
    fake: &Rc<FakeRex>,
    task: &str,
    role: &str,
    extra: &[&str],
    installed: &[&str],
) -> fake_rex::Ran {
    let installed: Vec<String> = installed.iter().map(|s| s.to_string()).collect();
    *f.which.borrow_mut() = Rc::new(move |kind: &str| installed.iter().any(|k| k == kind));
    let mut argv = vec!["suggest", "--task", task, "--role", role];
    argv.extend_from_slice(extra);
    f.cli(fake, &argv)
}

fn candidates(out: &Value) -> Vec<(String, i64)> {
    at(out, &["candidates"])
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| {
                    (
                        s(c, &["agent"]).to_string(),
                        at(c, &["seats"])
                            .as_int()
                            .and_then(|n| n.as_i64())
                            .unwrap_or(-1),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

fn reasons(out: &Value) -> HashMap<String, String> {
    at(out, &["excluded"])
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| (s(e, &["agent"]).to_string(), s(e, &["reason"]).to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn seats_sorted(out: &Value) -> bool {
    let seats: Vec<i64> = candidates(out).iter().map(|(_, n)| *n).collect();
    seats.windows(2).all(|w| w[0] <= w[1])
}

#[test]
fn test_a_read_only_role_never_gets_the_developers_kind_or_pi() {
    let f = Fixture::new("sg-read-only");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = suggest(&f, &fake, "t1", "review", &[], &ALL);
    let picked: Vec<String> = candidates(&ran.out).into_iter().map(|(a, _)| a).collect();
    assert_eq!(
        (
            ran.code,
            picked.contains(&s(&ran.out, &["pick"]).to_string())
        ),
        (0, true),
        "{:?}",
        ran.err
    );
    assert!(!picked.contains(&"claude".to_string()));
    assert!(!picked.contains(&"pi".to_string()));
    let why = reasons(&ran.out);
    assert_eq!(why["claude"], "the developer's kind");
    assert!(why["pi"].contains("--model"));
}

#[test]
fn test_the_least_used_kind_comes_first_and_seats_are_counted_per_round() {
    let f = Fixture::new("sg-least-used");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    for role in ["review", "test"] {
        assert_eq!(
            spawn(
                &f,
                &fake,
                "t1",
                role,
                "codex",
                &["--ref", &tip, "--read-only"]
            )
            .code,
            0,
            "{role}"
        );
    }
    let out = suggest(&f, &fake, "t1", "judge", &[], &ALL).out;
    let seats: HashMap<String, i64> = candidates(&out).into_iter().collect();
    assert_eq!(seats["codex"], 2);
    assert_ne!(s(&out, &["pick"]), "codex");
    assert!(seats_sorted(&out));
}

#[test]
fn test_a_seated_role_counts_its_own_seat_and_picks_the_held_kind_for_the_retry() {
    let f = Fixture::new("sg-seated");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    let before = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
    assert_eq!(at(&before, &["seated"]), &Value::from(false));
    let seats: HashMap<String, i64> = candidates(&before).into_iter().collect();
    let held = candidates(&before)
        .into_iter()
        .map(|(a, _)| a)
        .find(|a| a != s(&before, &["pick"]))
        .expect("another kind");
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "review",
            &held,
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    let after = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
    assert_eq!(
        (s(&after, &["pick"]), at(&after, &["seated"])),
        (held.as_str(), &Value::from(true))
    );
    let now: HashMap<String, i64> = candidates(&after).into_iter().collect();
    assert_eq!(now[&held], seats[&held] + 1);
    let ran = spawn(
        &f,
        &fake,
        "t1",
        "review",
        s(&after, &["pick"]),
        &["--ref", &tip, "--read-only"],
    );
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(true)));
}

#[test]
fn test_an_avoided_held_kind_stays_the_pick_with_a_note_to_down_first() {
    let f = Fixture::new("sg-avoided-held");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "review",
            "codex",
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    let ran = suggest(&f, &fake, "t1", "review", &["--avoid", "codex"], &ALL);
    assert_eq!(
        (ran.code, s(&ran.out, &["pick"]), ran.out(&["seated"])),
        (0, "codex", &Value::from(true))
    );
    assert!(s(&ran.out, &["note"]).contains("team down --task t1 --role review"));
    assert!(s(&ran.out, &["note"]).contains("avoided by the lead"));
    assert!(!reasons(&ran.out).contains_key("codex"));
    assert_eq!(
        candidates(&ran.out).last().map(|(a, _)| a.as_str()),
        Some("codex")
    );
    let order: Vec<String> = ran
        .out
        .as_object()
        .expect("object")
        .keys()
        .map(|k| k.to_lossy())
        .collect();
    assert_eq!(
        order,
        [
            "task",
            "role",
            "pick",
            "seated",
            "note",
            "candidates",
            "excluded"
        ]
    );
}

#[test]
fn test_a_seated_roles_candidates_keep_the_least_used_order() {
    let f = Fixture::new("sg-seated-order");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "review",
            "codex",
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    let out = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
    assert_eq!(s(&out, &["pick"]), "codex");
    assert!(seats_sorted(&out));
}

#[test]
fn test_uninstalled_and_avoided_kinds_are_excluded_with_a_reason() {
    let f = Fixture::new("sg-uninstalled");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = suggest(
        &f,
        &fake,
        "t1",
        "review",
        &["--avoid", "codex"],
        &["claude", "codex", "grok"],
    );
    assert_eq!((ran.code, s(&ran.out, &["pick"])), (0, "grok"));
    let why = reasons(&ran.out);
    assert_eq!(
        (why["codex"].as_str(), why["copilot"].as_str()),
        ("avoided by the lead", "not installed on PATH")
    );
}

#[test]
fn test_no_eligible_agent_is_an_error_that_names_every_reason() {
    let f = Fixture::new("sg-none");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = suggest(&f, &fake, "t1", "review", &[], &["claude"]);
    assert_eq!((ran.code, ran.code()), (1, "no_agent"));
    assert!(ran.message().contains("the developer's kind"));
}

#[test]
fn test_the_developer_role_admits_every_installed_kind_but_pi() {
    let f = Fixture::new("sg-dev");
    let fake = FakeRex::new();
    up(&f, &fake, "t1");
    let mut kinds: Vec<String> = candidates(&suggest(&f, &fake, "t1", "dev", &[], &ALL).out)
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    kinds.sort();
    assert_eq!(kinds, ["agy", "claude", "codex", "copilot", "grok"]);
}

#[test]
fn test_equal_use_rotates_with_the_task_and_role_and_is_repeatable() {
    // The picks Python's sha256 rotation gives for these tasks: computed with team.py.
    let expected = [
        ("t1", "claude"),
        ("t2", "copilot"),
        ("t3", "codex"),
        ("t4", "copilot"),
        ("t5", "codex"),
        ("t6", "grok"),
    ];
    let mut picks = std::collections::HashSet::new();
    for (task, wanted) in expected {
        let f = Fixture::new("sg-rotate");
        let fake = FakeRex::new();
        assert_eq!(up(&f, &fake, task).code, 0);
        let first = s(
            &suggest(&f, &fake, task, "review", &[], &ALL).out,
            &["pick"],
        )
        .to_string();
        assert_eq!(
            s(
                &suggest(&f, &fake, task, "review", &[], &ALL).out,
                &["pick"]
            ),
            first
        );
        assert_eq!(first, wanted, "{task}");
        picks.insert(first);
    }
    assert!(picks.len() > 2, "{picks:?}");
}

#[test]
fn test_writer_ranks_a_developer_role_not_named_dev() {
    let f = Fixture::new("sg-writer");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let plain: Vec<String> = candidates(&suggest(&f, &fake, "t1", "dev-2", &[], &ALL).out)
        .into_iter()
        .map(|(a, _)| a)
        .collect();
    let writer: Vec<String> =
        candidates(&suggest(&f, &fake, "t1", "dev-2", &["--writer"], &ALL).out)
            .into_iter()
            .map(|(a, _)| a)
            .collect();
    assert!(!plain.contains(&"claude".to_string()));
    assert!(writer.contains(&"claude".to_string()));
}

#[test]
fn test_a_closed_reviewers_kind_is_free_again() {
    let f = Fixture::new("sg-freed");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = git_out(&f.repo, &["rev-parse", "HEAD"]);
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "review",
            "codex",
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    let held: HashMap<String, i64> = candidates(&suggest(&f, &fake, "t1", "test", &[], &ALL).out)
        .into_iter()
        .collect();
    assert_eq!(held["codex"], 1);
    down(&f, &fake, &["--role", "review"]);
    let freed: HashMap<String, i64> = candidates(&suggest(&f, &fake, "t1", "test", &[], &ALL).out)
        .into_iter()
        .collect();
    assert_eq!(freed["codex"], 0);
}

#[test]
fn test_a_bad_avoid_is_a_usage_error() {
    let f = Fixture::new("sg-bad-avoid");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = suggest(&f, &fake, "t1", "review", &["--avoid", "gpt"], &ALL);
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    assert_eq!(
        ran.message(),
        "--avoid must be one of agy, claude, codex, copilot, grok, pi"
    );
}

/// An account entry whose identifiers must never reach the output.
fn account(stale: bool, resources: &str) -> String {
    format!(
        r#"{{"displayName": "Claude · someone@example.com", "plan": "Max someone@example.com", "fetchedAt": "2026-11-07T11:58:00.000Z", "expiresAt": "2026-11-08T12:00:00.000Z", "stale": {stale}, "resources": {resources}}}"#
    )
}

/// Installs a fake `openusage` that prints `providers` in a v2 envelope, exits `code` and logs each run.
fn openusage(f: &Fixture, providers: &str, code: i32) -> PathBuf {
    let (bin, log) = fake_openusage(f, f.root(), providers, code);
    f.set_env("REX_TEAM_OPENUSAGE_BIN", &bin.display().to_string());
    log
}

/// Writes that fake as `<dir>/openusage`; answers it and its log.
fn fake_openusage(f: &Fixture, dir: &Path, providers: &str, code: i32) -> (PathBuf, PathBuf) {
    std::fs::create_dir_all(dir).expect("fake dir");
    let bin = dir.join("openusage");
    let out = f.root().join("openusage.json");
    let log = f.root().join("openusage.log");
    std::fs::write(
        &out,
        format!(
            r#"{{"schema": "openusage.limits.v2", "generatedAt": "2026-11-07T12:00:00.000Z", "providers": {providers}}}"#
        ),
    )
    .expect("fake output");
    let _fork = spawning();
    support::install_script(
        &bin,
        &format!(
            "#!/bin/sh\necho \"$#\" >> '{}'\ncat '{}'\nexit {code}\n",
            log.display(),
            out.display()
        ),
    );
    (bin, log)
}

fn agents(out: &Value) -> Vec<String> {
    candidates(out).into_iter().map(|(a, _)| a).collect()
}

fn usage_of(out: &Value, agent: &str) -> Value {
    at(out, &["candidates"])
        .as_array()
        .and_then(|a| a.iter().find(|c| s(c, &["agent"]) == agent))
        .map(|c| at(c, &["usage"]).clone())
        .unwrap_or(Value::Null)
}

fn shows_no_identifier(ran: &fake_rex::Ran) {
    let text = format!("{} {}", json::dumps(&ran.out), json::dumps(&ran.err));
    for secret in ["example.com", "acct-1", "Max "] {
        assert!(!text.contains(secret), "{secret} leaked: {text}");
    }
}

#[test]
fn test_known_room_ranks_before_unknown_and_seats_before_usage() {
    let f = Fixture::new("sg-usage-rank");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let log = openusage(
        &f,
        &format!(
            r#"{{"codex@acct-1": {}, "cursor@acct-2": {}, "grok@acct-3": {}, "antigravity@acct-4": {}}}"#,
            account(
                false,
                r#"{"weekly": {"utilization": 0.5}, "spark": {"utilization": 0.99}}"#
            ),
            account(false, r#"{"totalUsage": {"utilization": 0.1}}"#),
            account(false, r#"{"weekly": {"utilization": 0.0}}"#),
            account(true, r#"{"geminiWeekly": {"utilization": 0.05}}"#),
        ),
        0,
    );
    let ran = suggest(&f, &fake, "t1", "review", &[], &ALL);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    let order = agents(&ran.out);
    assert_eq!(&order[..2], ["grok", "codex"]);
    let mut unknown = order[2..].to_vec();
    unknown.sort();
    assert_eq!(unknown, ["agy", "copilot"]);
    assert_eq!(s(&ran.out, &["pick"]), "grok");
    assert_eq!(
        usage_of(&ran.out, "grok"),
        j(
            r#"{"state": "known", "used_percent": 10, "window": "totalUsage", "resets_at": null, "reason": null}"#
        )
    );
    assert_eq!(
        usage_of(&ran.out, "agy"),
        j(
            r#"{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "stale"}"#
        )
    );
    assert_eq!(
        std::fs::read_to_string(&log).expect("log"),
        "0\n",
        "one run, no argument"
    );
    shows_no_identifier(&ran);
    let tip = head(&f.repo);
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "test",
            "grok",
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    let judge = agents(&suggest(&f, &fake, "t1", "judge", &[], &ALL).out);
    assert_eq!(
        (
            judge.first().map(String::as_str),
            judge.last().map(String::as_str)
        ),
        (Some("codex"), Some("grok"))
    );
}

#[test]
fn test_an_agent_at_the_limit_is_excluded_with_its_window_and_reset() {
    let f = Fixture::new("sg-usage-limit");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    openusage(
        &f,
        &format!(
            r#"{{"codex@acct-1": {}}}"#,
            account(
                false,
                r#"{"session": {"utilization": 0.2}, "weekly": {"utilization": 0.93, "resetsAt": "2026-11-10T00:00:00.000Z"}}"#
            )
        ),
        0,
    );
    let ran = suggest(&f, &fake, "t1", "review", &[], &ALL);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert!(!agents(&ran.out).contains(&"codex".to_string()));
    assert_eq!(
        reasons(&ran.out)["codex"],
        "at 93% of its `weekly` window, which resets 2026-11-10T00:00:00+00:00"
    );
    shows_no_identifier(&ran);
}

#[test]
fn test_a_seated_role_at_the_limit_keeps_its_pick_with_a_note() {
    let f = Fixture::new("sg-usage-seated");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    assert_eq!(
        spawn(
            &f,
            &fake,
            "t1",
            "review",
            "codex",
            &["--ref", &tip, "--read-only"]
        )
        .code,
        0
    );
    openusage(
        &f,
        &format!(
            r#"{{"codex@acct-1": {}}}"#,
            account(
                false,
                r#"{"weekly": {"utilization": 0.95, "resetsAt": "2026-11-10T00:00:00Z"}}"#
            )
        ),
        0,
    );
    let ran = suggest(&f, &fake, "t1", "review", &["--avoid", "codex"], &ALL);
    assert_eq!(
        (ran.code, s(&ran.out, &["pick"]), ran.out(&["seated"])),
        (0, "codex", &Value::from(true))
    );
    let note = s(&ran.out, &["note"]);
    assert!(
        note.contains("avoided by the lead; at 95% of its `weekly` window"),
        "{note}"
    );
    assert!(!reasons(&ran.out).contains_key("codex"));
    assert_eq!(agents(&ran.out).last().map(String::as_str), Some("codex"));
}

#[test]
fn test_nobody_below_the_limit_is_no_agent_naming_every_reason() {
    let f = Fixture::new("sg-usage-none");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    openusage(
        &f,
        &format!(
            r#"{{"codex@acct-1": {}}}"#,
            account(false, r#"{"weekly": {"utilization": 0.9}}"#)
        ),
        0,
    );
    let ran = suggest(&f, &fake, "t1", "review", &[], &["claude", "codex"]);
    assert_eq!((ran.code, ran.code()), (1, "no_agent"));
    assert!(ran.message().contains("claude the developer's kind"));
    assert!(
        ran.message()
            .contains("codex at 90% of its `weekly` window, which resets at an unknown time")
    );
    shows_no_identifier(&ran);
}

#[test]
fn test_a_missing_or_failing_openusage_changes_nothing_but_usage() {
    let f = Fixture::new("sg-usage-failing");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let missing = f.root().join("no-such-openusage").display().to_string();
    f.set_env("REX_TEAM_OPENUSAGE_BIN", &missing);
    let baseline = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
    assert_eq!(
        usage_of(&baseline, "codex"),
        j(
            r#"{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "not_found"}"#
        )
    );
    let fresh = format!(
        r#"{{"codex@acct-1": {}}}"#,
        account(false, r#"{"weekly": {"utilization": 0.95}}"#)
    );
    for code in [2, 4, 1] {
        openusage(&f, &fresh, code);
        let out = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
        assert_eq!(agents(&out), agents(&baseline), "exit {code}");
        assert_eq!(
            usage_of(&out, "codex"),
            j(
                r#"{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "exit"}"#
            )
        );
    }
}

#[test]
fn test_status_shows_each_workers_usage() {
    let f = Fixture::new("st-usage");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    openusage(
        &f,
        &format!(
            r#"{{"claude@acct-1": {}, "claude@acct-2": {}}}"#,
            account(
                false,
                r#"{"session": {"utilization": 0.42, "resetsAt": "2026-11-07T15:00:00Z"}, "fable": {"utilization": 1}}"#
            ),
            account(false, r#"{"weekly": {"utilization": 0.2}}"#),
        ),
        0,
    );
    let ran = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        ran.out(&["workers", "dev", "usage"]),
        &j(
            r#"{"state": "known", "used_percent": 42, "window": "session", "resets_at": "2026-11-07T15:00:00+00:00", "reason": null}"#
        )
    );
    shows_no_identifier(&ran);
    f.set_env("REX_TEAM_OPENUSAGE_BIN", "/nonexistent/openusage");
    let gone = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(
        gone.out(&["workers", "dev", "usage", "state"]),
        &Value::str("unknown")
    );
}

#[test]
fn test_openusage_is_found_on_path_when_no_override_names_it() {
    let f = Fixture::new("st-usage-path");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let dir = f.root().join("bin");
    fake_openusage(
        &f,
        &dir,
        &format!(
            r#"{{"claude@acct-1": {}}}"#,
            account(false, r#"{"weekly": {"utilization": 0.3}}"#)
        ),
        0,
    );
    let known = j(
        r#"{"state": "known", "used_percent": 30, "window": "weekly", "resets_at": null, "reason": null}"#,
    );
    f.set_env("PATH", &format!("{}:/usr/bin:/bin", dir.display()));
    f.unset_env("REX_TEAM_OPENUSAGE_BIN");
    let ran = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(
        ran.out(&["workers", "dev", "usage"]),
        &known,
        "{:?}",
        ran.err
    );
    f.set_env("REX_TEAM_OPENUSAGE_BIN", "");
    let empty = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(empty.out(&["workers", "dev", "usage"]), &known);
    f.set_env("PATH", "/usr/bin:/bin");
    let off = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(
        off.out(&["workers", "dev", "usage", "state"]),
        &Value::str("unknown")
    );
}

#[test]
fn test_an_openusage_that_cannot_start_is_unknown_with_a_warning() {
    let f = Fixture::new("st-usage-broken");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let bin = f.root().join("openusage");
    {
        let _fork = spawning();
        support::install_script(&bin, "#!/nonexistent/interpreter\n");
    }
    f.set_env("REX_TEAM_OPENUSAGE_BIN", &bin.display().to_string());
    let ran = f.cli(&fake, &["status", "--task", "t1"]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        ran.out(&["workers", "dev", "usage", "state"]),
        &Value::str("unknown")
    );
    let warnings = json::dumps(ran.out(&["warnings"]));
    assert!(
        warnings.contains("openusage could not be read"),
        "{warnings}"
    );
    let suggested = suggest(&f, &fake, "t1", "review", &[], &ALL);
    assert_eq!(suggested.code, 0);
    assert!(json::dumps(suggested.out(&["warnings"])).contains("openusage could not be read"));
}

#[test]
fn test_room_below_a_whole_percent_decides_between_equal_seats() {
    for (more, less) in [("codex", "grok"), ("grok", "codex")] {
        let f = Fixture::new("sg-usage-subpercent");
        let fake = FakeRex::new();
        f.spawned(&fake, "dev", &[]);
        let provider = |kind: &'static str| if kind == "grok" { "cursor" } else { kind };
        let window = |kind: &str| {
            if kind == "grok" {
                "totalUsage"
            } else {
                "weekly"
            }
        };
        openusage(
            &f,
            &format!(
                r#"{{"{}@acct-1": {}, "{}@acct-2": {}}}"#,
                provider(more),
                account(
                    false,
                    &format!(r#"{{"{}": {{"utilization": 0.404}}}}"#, window(more))
                ),
                provider(less),
                account(
                    false,
                    &format!(r#"{{"{}": {{"utilization": 0.401}}}}"#, window(less))
                ),
            ),
            0,
        );
        let out = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
        assert_eq!(&agents(&out)[..2], [less, more], "{less} has more room");
    }
}

#[test]
fn test_a_present_but_unreadable_counted_window_ranks_the_kind_as_unknown() {
    let f = Fixture::new("sg-usage-malformed");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    openusage(
        &f,
        &format!(
            r#"{{"codex@acct-1": {}, "cursor@acct-2": {}}}"#,
            account(
                false,
                r#"{"session": {"utilization": 0.1}, "weekly": {"utilization": "n/a"}}"#
            ),
            account(false, r#"{"totalUsage": {"utilization": 0.6}}"#),
        ),
        0,
    );
    let out = suggest(&f, &fake, "t1", "review", &[], &ALL).out;
    assert_eq!(
        usage_of(&out, "codex"),
        j(
            r#"{"state": "unknown", "used_percent": null, "window": null, "resets_at": null, "reason": "malformed"}"#
        )
    );
    assert_eq!(agents(&out).first().map(String::as_str), Some("grok"));
}
