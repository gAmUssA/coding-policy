//! Lead markers and obligations, the library calls `up`, `spawn`, `down`,
//! `wait` and `assign` will make: `markers::mark_lead`/`release_lead` and
//! `records::attend_saved`. Rex is faked at its boundary by the `live_blocks`
//! closure `release_lead` takes.

mod support;

use rexlead::context::{Ctx, Env};
use rexlead::isotime::Stamp;
use rexlead::json::{self, Value};
use rexlead::store::Store;
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use support::{Scratch, at, j, set, spawned};

const LEAD: &str = "session:lead-1";

fn lead_ctx(scratch: &Scratch, session: &str) -> Ctx {
    let env = Env::of([
        ("REX_TEAM_HOME", scratch.home().into_os_string()),
        ("HOME", scratch.0.join("home").into_os_string()),
        ("REX_SESSION", OsString::from(session)),
    ]);
    let now = Stamp::parse(support::SENT).expect("clock");
    Ctx::new(
        &env,
        OsString::from("rex"),
        Box::new(move || now),
        Box::new(|| "0".repeat(16)),
    )
}

fn marker(scratch: &Scratch, session: &str) -> std::path::PathBuf {
    scratch
        .home()
        .join("leads")
        .join(session.strip_prefix("session:").unwrap_or(session))
}

/// Another task led by this terminal, with one worker in Rex block `block:x`.
fn other_round(scratch: &Scratch, version: i64) {
    let mut record = spawned("t2", &scratch.0);
    set(&mut record, &["lead_session"], Value::str(LEAD));
    set(
        &mut record,
        &["workers", "dev", "block"],
        Value::str("block:x"),
    );
    scratch.put("t2", &support::as_version(&record, version));
}

fn live(blocks: &[&str]) -> impl FnMut(&rexlead::json::Text) -> Result<HashSet<String>, String> {
    let blocks: HashSet<String> = blocks.iter().map(|b| b.to_string()).collect();
    move |_| Ok(blocks.clone())
}

#[test]
fn up_marks_the_terminal_with_the_one_line_the_stop_gate_accepts() {
    let scratch = Scratch::new("mark");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    assert_eq!(
        fs::read_to_string(marker(&scratch, LEAD)).expect("marker"),
        "schema_version: 1\n"
    );
    assert!(ctx.warnings().is_empty());
    // A session id that is not a safe file name leaves no marker anywhere.
    rexlead::markers::mark_lead(&lead_ctx(&scratch, "session:../etc"));
    assert!(!scratch.home().join("etc").exists());
    assert_eq!(
        fs::read_dir(scratch.home().join("leads"))
            .expect("leads")
            .count(),
        1
    );
}

#[test]
fn the_marker_goes_once_no_other_round_this_terminal_leads_has_a_live_worker() {
    let scratch = Scratch::new("release");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    scratch.put("t1", &spawned("t1", &scratch.0));
    other_round(&scratch, 12);
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&["block:x"])).expect("release");
    assert!(
        marker(&scratch, LEAD).exists(),
        "a live worker of t2 keeps it"
    );
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
    assert!(!marker(&scratch, LEAD).exists(), "no live worker: removed");
    assert!(ctx.warnings().is_empty(), "{:?}", ctx.warnings());
}

#[test]
fn a_busy_other_record_keeps_the_marker_is_never_read_and_says_so() {
    let scratch = Scratch::new("busy");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    other_round(&scratch, 11);
    let before = fs::read(scratch.record_path("t2")).expect("read");
    let other = Store::new(scratch.home());
    let held = other.lock("t2", true).expect("another command holds t2");
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
    drop(held);
    assert!(marker(&scratch, LEAD).exists());
    assert_eq!(
        fs::read(scratch.record_path("t2")).expect("read"),
        before,
        "a busy record is never migrated"
    );
    assert!(
        ctx.warnings()
            .iter()
            .any(|w| w.contains("t2.json is held by another command")),
        "{:?}",
        ctx.warnings()
    );
}

#[test]
fn an_older_other_record_is_migrated_by_the_owner_before_it_decides() {
    let scratch = Scratch::new("migrate");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    other_round(&scratch, 8);
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
    assert_eq!(
        at(&scratch.state("t2"), &["schema_version"]),
        &Value::int(14)
    );
    assert!(!marker(&scratch, LEAD).exists());
}

#[test]
fn records_it_cannot_trust_or_rex_cannot_confirm_keep_the_marker_and_say_why() {
    let scratch = Scratch::new("keep");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    let cases: Vec<(String, &str)> = vec![
        ("{".to_string(), "cannot be read"),
        (
            r#"{"schema_version": 15}"#.to_string(),
            "newer than this plugin reads",
        ),
        (
            r#"{"schema_version": "7"}"#.to_string(),
            "invalid schema_version ('7')",
        ),
        (
            r#"{"schema_version": 12, "task": "t2"}"#.to_string(),
            "is malformed",
        ),
    ];
    for (text, why) in cases {
        scratch.put_text("t2", &text);
        rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
        assert!(marker(&scratch, LEAD).exists(), "{text}");
        assert!(
            ctx.warnings().last().is_some_and(|w| w.contains(why)),
            "{text}: {:?}",
            ctx.warnings()
        );
    }
    other_round(&scratch, 12);
    let mut refuses = |_: &rexlead::json::Text| -> Result<HashSet<String>, String> {
        Err("no server".to_string())
    };
    rexlead::markers::release_lead(&ctx, "t1", &mut refuses).expect("release");
    assert!(marker(&scratch, LEAD).exists());
    assert!(
        ctx.warnings()
            .last()
            .is_some_and(|w| w.contains("Rex could not confirm the workers of t2 (no server)"))
    );
}

#[test]
fn an_other_record_with_a_duplicate_key_keeps_the_marker_and_without_it_releases() {
    let scratch = Scratch::new("duplicate");
    let ctx = lead_ctx(&scratch, LEAD);
    rexlead::markers::mark_lead(&ctx);
    other_round(&scratch, 14);
    let text = fs::read_to_string(scratch.record_path("t2")).expect("read");
    scratch.put_text("t2", &text.replacen('{', r#"{"lead_session": null, "#, 1));
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
    assert!(marker(&scratch, LEAD).exists());
    assert!(
        ctx.warnings()
            .last()
            .is_some_and(|w| w.contains("t2.json cannot be read")),
        "{:?}",
        ctx.warnings()
    );
    scratch.put_text("t2", &text);
    rexlead::markers::release_lead(&ctx, "t1", &mut live(&[])).expect("release");
    assert!(!marker(&scratch, LEAD).exists());
}

#[test]
fn the_release_never_removes_another_terminals_marker() {
    let scratch = Scratch::new("others");
    let mine = lead_ctx(&scratch, LEAD);
    let theirs = lead_ctx(&scratch, "session:lead-2");
    rexlead::markers::mark_lead(&mine);
    rexlead::markers::mark_lead(&theirs);
    rexlead::markers::release_lead(&mine, "t1", &mut live(&[])).expect("release");
    assert!(!marker(&scratch, LEAD).exists());
    assert_eq!(
        fs::read_to_string(marker(&scratch, "session:lead-2")).expect("theirs"),
        "schema_version: 1\n"
    );
}

#[test]
fn an_obligation_opens_once_per_kind_and_role_and_numbers_in_order() {
    let scratch = Scratch::new("attend");
    scratch.put("t1", &spawned("t1", &scratch.0));
    let store = Store::new(scratch.home());
    let now = Stamp::parse(support::SENT).expect("clock");
    for (kind, role) in [
        ("stall", "dev"),
        ("stall", "dev"),
        ("error", "dev"),
        ("stall", "review"),
    ] {
        rexlead::records::attend_saved(&store, "t1", kind, role, "detail", now).expect("attend");
    }
    let entries = at(&scratch.state("t1"), &["attention"]).clone();
    let summary: Vec<String> = entries
        .as_array()
        .expect("list")
        .iter()
        .map(|e| {
            format!(
                "{} {} {}",
                at(e, &["id"]).as_str().unwrap_or_default(),
                at(e, &["kind"]).as_str().unwrap_or_default(),
                at(e, &["role"]).as_str().unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(summary, ["a1 stall dev", "a2 error dev", "a3 stall review"]);
    assert_eq!(
        at(&entries, &["0"]),
        &j(&format!(
            r#"{{"id": "a1", "kind": "stall", "role": "dev", "detail": "detail", "opened_at": "{}", "resolved_at": null, "resolution": null}}"#,
            support::SENT
        ))
    );
    assert_eq!(
        rexlead::schema::invalid(
            scratch.state("t1").as_object().expect("record"),
            rexlead::schema::SCHEMA_VERSION,
        ),
        None
    );
}

#[test]
fn uncovered_names_workers_whose_latest_assignment_no_intact_retrospective_follows() {
    let scratch = Scratch::new("uncovered");
    let mut record = spawned("t1", &scratch.0);
    set(
        &mut record,
        &["workers", "dev", "dispatches"],
        j(&format!(
            r#"[{{"nonce": "n", "report": "/r", "sent_at": "{}"}}]"#,
            support::SENT
        )),
    );
    let mut idle = support::dev_worker();
    set(&mut idle, &["branch"], Value::Null);
    set(&mut record, &["workers", "review"], idle);
    scratch.put("t1", &record);
    let roles = vec!["dev".to_string(), "review".to_string()];
    let load = || Store::new(scratch.home()).load("t1", true).expect("load");
    assert_eq!(
        rexlead::records::uncovered(&load(), &roles).expect("uncovered"),
        ["dev"]
    );
    let retro = scratch.file("r1.md", b"schema_version: 1\n");
    set(
        &mut record,
        &["retros"],
        j(&format!(
            r#"[{{"id": "r1", "path": {}, "sha256": "{}", "at": "{}", "covers": {{"ledger": 0, "diagnoses": 0, "attention": 0, "stows": 0, "workers": 2}}}}]"#,
            json::string(&retro.display().to_string()),
            support::sha256(b"schema_version: 1\n"),
            support::SENT
        )),
    );
    scratch.put("t1", &record);
    assert!(
        rexlead::records::uncovered(&load(), &roles)
            .expect("uncovered")
            .is_empty(),
        "a retrospective at the same instant covers it"
    );
}

#[test]
fn a_symlink_at_the_marker_path_is_replaced_and_its_target_left_alone() {
    let scratch = Scratch::new("mark-symlink");
    let ctx = lead_ctx(&scratch, LEAD);
    let target = scratch.0.join("elsewhere.txt");
    fs::write(&target, "keep me\n").expect("target");
    fs::create_dir_all(scratch.home().join("leads")).expect("leads");
    std::os::unix::fs::symlink(&target, marker(&scratch, LEAD)).expect("symlink");
    rexlead::markers::mark_lead(&ctx);
    assert_eq!(fs::read_to_string(&target).expect("target"), "keep me\n");
    let meta = fs::symlink_metadata(marker(&scratch, LEAD)).expect("marker");
    assert!(meta.file_type().is_file(), "the marker is a plain file now");
    assert_eq!(
        fs::read_to_string(marker(&scratch, LEAD)).expect("marker"),
        "schema_version: 1\n"
    );
    assert!(ctx.warnings().is_empty(), "{:?}", ctx.warnings());
}
