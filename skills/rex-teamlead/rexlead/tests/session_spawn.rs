//! `up` and `spawn`. Rex is the argv-level fake; git runs for real in a scratch repository.

mod fake_rex;
mod support;

use fake_rex::{
    AFTER, BEFORE, FIRST_BLOCK, Fail, FakeRex, Fixture, SESSION, Write, event, git, git_out, head,
    s, status,
};
use rexlead::commands::session::spawn::{PI_LOCAL_PROVIDERS, PI_UNSET_ENV, WORKER_UNSET_ENV};
use rexlead::json::{self, Value};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use support::{at, j, set};

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn keys(v: &Value) -> Vec<String> {
    v.as_object()
        .map(|o| o.keys().map(|k| k.to_lossy()).collect())
        .unwrap_or_default()
}

/// A launch argv past its `env` prefix: the removed variables and the two team markers.
/// What follows the team markers: past `env`, its `-u <name>` pairs, `REX_TEAM_TASK=` and `REX_TEAM_ROLE=`.
fn agent_part(argv: &[String]) -> Vec<String> {
    let mut i = 1;
    while argv.get(i).is_some_and(|a| a == "-u") {
        i += 2;
    }
    argv[i + 2..].to_vec()
}

fn worktree(f: &Fixture, role: &str) -> PathBuf {
    f.root()
        .join("home")
        .join(".worktrees")
        .join("repo")
        .join(format!("t1-{role}"))
}

fn up(f: &Fixture, fake: &Rc<FakeRex>) -> fake_rex::Ran {
    let repo = f.repo_str();
    f.cli(fake, &["up", "--task", "t1", "--repo", &repo])
}

fn spawn(
    f: &Fixture,
    fake: &Rc<FakeRex>,
    role: &str,
    agent: &str,
    extra: &[&str],
) -> fake_rex::Ran {
    let mut argv = vec!["spawn", "--task", "t1", "--role", role, "--agent", agent];
    argv.extend_from_slice(extra);
    f.cli(fake, &argv)
}

fn set_version(f: &Fixture, version: i64) {
    f.edit_state(|r| {
        set(r, &["schema_version"], Value::int(version));
        support::del(r, &["prior_fixes"]);
        if version < 14 {
            support::del(r, &["title"]);
        }
        if version < 13 {
            let roles: Vec<String> = at(r, &["workers"])
                .as_object()
                .map(|w| w.keys().map(|k| k.to_lossy()).collect())
                .unwrap_or_default();
            for role in roles {
                support::del(r, &["workers", &role, "launch_mode"]);
            }
        }
    });
}

// ---- UpTest

#[test]
fn test_up_binds_the_round_to_the_terminal_it_runs_in() {
    let f = Fixture::new("up-binds");
    f.set_env("REX_SESSION", "session:lead-one");
    up(&f, &FakeRex::new());
    assert_eq!(s(&f.state(), &["lead_session"]), "session:lead-one");
}

#[test]
fn test_up_leaves_the_marker_the_stop_gate_requires_and_only_for_a_safe_session_id() {
    let f = Fixture::new("up-marker");
    let home = f.home();
    f.set_env("REX_SESSION", "session:01a2-lead.one");
    up(&f, &FakeRex::new());
    let names = |dir: &Path| {
        let mut n: Vec<String> = std::fs::read_dir(dir)
            .expect("leads")
            .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
            .collect();
        n.sort();
        n
    };
    assert_eq!(names(&home.join("leads")), ["01a2-lead.one"]);
    assert_eq!(
        std::fs::read_to_string(home.join("leads").join("01a2-lead.one")).expect("marker"),
        "schema_version: 1\n"
    );
    f.set_env("REX_SESSION", "session:../escape");
    up(&f, &FakeRex::new());
    assert_eq!(names(&home.join("leads")), ["01a2-lead.one"]);
    assert!(!home.join("escape").exists());
}

#[test]
fn test_up_outside_a_rex_terminal_leaves_no_marker() {
    let f = Fixture::new("up-no-marker");
    up(&f, &FakeRex::new());
    assert!(!f.home().join("leads").exists());
}

#[test]
fn test_up_outside_a_rex_terminal_binds_no_lead() {
    let f = Fixture::new("up-no-lead");
    up(&f, &FakeRex::new());
    assert_eq!(at(&f.state(), &["lead_session"]), &Value::Null);
}

#[test]
fn test_a_replaced_lead_rebinds_the_round_when_it_runs_up_in_its_terminal() {
    let f = Fixture::new("up-rebind");
    let fake = FakeRex::new();
    f.set_env("REX_SESSION", "session:lead-one");
    up(&f, &fake);
    f.set_env("REX_SESSION", "session:lead-two");
    let out = up(&f, &fake);
    assert_eq!(out.out(&["reused"]), &Value::from(true));
    assert_eq!(s(&f.state(), &["lead_session"]), "session:lead-two");
}

#[test]
fn test_a_lead_outside_rex_does_not_unbind_the_round() {
    let f = Fixture::new("up-keep-lead");
    let fake = FakeRex::new();
    f.set_env("REX_SESSION", "session:lead-one");
    up(&f, &fake);
    f.unset_env("REX_SESSION");
    up(&f, &fake);
    assert_eq!(s(&f.state(), &["lead_session"]), "session:lead-one");
}

#[test]
fn test_a_malformed_lead_session_is_corrupt_through_status() {
    let f = Fixture::new("up-bad-lead");
    let fake = FakeRex::new();
    up(&f, &fake);
    for value in [Value::str(""), Value::int(5), j(r#"["x"]"#)] {
        f.edit_state(|r| set(r, &["lead_session"], value.clone()));
        assert_eq!(
            f.cli(&fake, &["status", "--task", "t1"]).code(),
            "state_corrupt",
            "{value:?}"
        );
    }
    f.edit_state(|r| support::del(r, &["lead_session"]));
    assert_eq!(
        f.cli(&fake, &["status", "--task", "t1"]).code(),
        "state_corrupt"
    );
}

#[test]
fn test_a_version_6_record_is_migrated_with_no_lead_bound_through_status() {
    let f = Fixture::new("up-v6");
    let fake = FakeRex::new();
    up(&f, &fake);
    f.edit_state(|r| {
        set(r, &["schema_version"], Value::int(6));
        support::del(r, &["prior_fixes"]);
        support::del(r, &["retros"]);
        support::del(r, &["lead_session"]);
        support::del(r, &["title"]);
    });
    assert_eq!(f.cli(&fake, &["status", "--task", "t1"]).code, 0);
    assert_eq!(at(&f.state(), &["schema_version"]), &Value::int(16));
    assert_eq!(at(&f.state(), &["lead_session"]), &Value::Null);
}

#[test]
fn test_up_opens_one_session_and_records_the_base() {
    let f = Fixture::new("up-opens");
    let ran = up(&f, &FakeRex::new());
    assert_eq!(
        (ran.code, s(&ran.out, &["session"]), ran.out(&["reused"])),
        (0, SESSION, &Value::from(false))
    );
    assert_eq!(s(&ran.out, &["tab_label"]), "shell · repo");
    let record = f.state();
    assert_eq!(at(&record, &["schema_version"]), &Value::int(16));
    assert_eq!(s(&record, &["base"]), s(&ran.out, &["base"]));
    assert_eq!(s(&record, &["base"]), head(&f.repo));
}

fn up_title(f: &Fixture, fake: &Rc<FakeRex>, title: &str) -> fake_rex::Ran {
    let repo = f.repo_str();
    f.cli(
        fake,
        &["up", "--task", "t1", "--repo", &repo, "--title", title],
    )
}

/// `up --title` stores the trimmed title, a later `--title` replaces it, and one without leaves it.
#[test]
fn test_up_stores_a_trimmed_title_and_a_later_up_keeps_or_replaces_it() {
    let f = Fixture::new("up-title");
    let fake = FakeRex::new();
    let ran = up_title(&f, &fake, "  Ship the gate  ");
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(s(&ran.out, &["title"]), "Ship the gate");
    assert_eq!(s(&ran.out, &["tab_label"]), "shell · repo");
    assert_eq!(s(&f.state(), &["title"]), "Ship the gate");
    let again = up_title(&f, &fake, "Retitle");
    assert_eq!(
        (again.code, again.out(&["reused"])),
        (0, &Value::from(true))
    );
    assert_eq!(s(&again.out, &["title"]), "Retitle");
    assert_eq!(s(&f.state(), &["title"]), "Retitle");
    let kept = up(&f, &fake);
    assert_eq!(kept.code, 0, "{:?}", kept.err);
    assert_eq!(s(&kept.out, &["title"]), "Retitle");
    assert_eq!(s(&f.state(), &["title"]), "Retitle");
}

/// `up` with no `--title` records null and still names the field.
#[test]
fn test_up_without_a_title_records_null() {
    let f = Fixture::new("up-no-title");
    let ran = up(&f, &FakeRex::new());
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert!(ran.out.as_object().is_some_and(|o| o.contains_key("title")));
    assert_eq!(at(&ran.out, &["title"]), &Value::Null);
    let record = f.state();
    assert!(record.as_object().is_some_and(|o| o.contains_key("title")));
    assert_eq!(at(&record, &["title"]), &Value::Null);
}

/// An empty, over-long or multi-line title is a usage error that names the limit.
#[test]
fn test_an_invalid_title_is_a_usage_error_naming_the_limit() {
    let f = Fixture::new("up-bad-title");
    let fake = FakeRex::new();
    let repo = f.repo_str();
    let long = "x".repeat(81);
    let cases = ["", "   ", long.as_str(), "bad\ntitle", "bad\u{0001}title"];
    for title in cases {
        let ran = f.cli(
            &fake,
            &["up", "--task", "t1", "--repo", &repo, "--title", title],
        );
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{title:?}");
        assert!(
            ran.message().contains("1 to 80"),
            "{title:?} {}",
            ran.message()
        );
    }
    let boundary = up_title(&f, &fake, &"y".repeat(80));
    assert_eq!(boundary.code, 0, "{:?}", boundary.err);
    assert_eq!(s(&f.state(), &["title"]).chars().count(), 80);
    let one = up_title(&f, &fake, "Z");
    assert_eq!((one.code, s(&f.state(), &["title"])), (0, "Z"));
}

#[test]
fn test_up_reuses_a_live_session_and_names_its_workers() {
    let f = Fixture::new("up-reuses");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let out = up(&f, &fake);
    assert_eq!(out.out(&["reused"]), &Value::from(true));
    assert_eq!(strs(out.out(&["workers"])), ["dev"]);
}

#[test]
fn test_up_outside_a_git_repo_fails() {
    let f = Fixture::new("up-not-git");
    let dir = f.root().join("plain");
    std::fs::create_dir_all(&dir).expect("dir");
    let ran = f.cli(
        &FakeRex::new(),
        &["up", "--task", "t1", "--repo", &dir.display().to_string()],
    );
    assert_eq!((ran.code, ran.code()), (1, "git_failed"));
}

#[test]
fn test_git_failure_withholds_stderr() {
    let f = Fixture::new("up-git-secret");
    let token = format!("ghp_{}", "0".repeat(36)); // Synthetic token; never a credential.
    git(&f.repo, &["config", "--local", "core.bare", &token]);
    let failed = {
        let _fork = fake_rex::spawning();
        std::process::Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .current_dir(&f.repo)
            .output()
            .expect("git")
    };
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains(&token));
    let ran = up(&f, &FakeRex::new());
    assert_eq!(
        (ran.code, &ran.out, ran.code()),
        (1, &Value::Null, "git_failed")
    );
    assert!(!json::dumps(&ran.err).contains(&token));
    assert!(ran.message().contains(&format!(
        "`git rev-parse --git-dir` failed in {}",
        f.repo.display()
    )));
    assert!(
        ran.message()
            .contains("check the repository path, permissions and Git configuration, then retry")
    );
}

#[test]
fn test_a_session_list_rex_did_not_answer_is_a_failure_not_an_empty_list() {
    let f = Fixture::new("up-bad-ls");
    up(&f, &FakeRex::new());
    let bad = FakeRex::new();
    bad.with(|s| s.bad_ls = true);
    let ran = up(&f, &bad);
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert_eq!(s(&f.state(), &["session"]), SESSION);
}

#[test]
fn up_of_a_task_on_another_repository_is_refused() {
    let f = Fixture::new("up-mismatch");
    let fake = FakeRex::new();
    up(&f, &fake);
    let other = f.root().join("other");
    std::fs::create_dir_all(&other).expect("other");
    git(&other, &["init", "-q", "-b", "main"]);
    let ran = f.cli(
        &fake,
        &["up", "--task", "t1", "--repo", &other.display().to_string()],
    );
    assert_eq!((ran.code, ran.code()), (1, "repo_mismatch"));
}

#[test]
fn test_up_reports_what_an_earlier_lead_kept_even_after_a_rex_restart() {
    // The obligation and the stow are written into the record.
    let f = Fixture::new("up-kept");
    let fake = FakeRex::new();
    up(&f, &fake);
    f.edit_state(|r| {
        set(r, &["attention"], j(r#"[{"id": "a1", "kind": "error", "role": "dev", "detail": "d", "opened_at": "2026-11-07T12:00:00+00:00", "resolved_at": null, "resolution": null}]"#));
        set(r, &["stows"], j(r#"[{"id": "s1", "path": "/n", "sha256": "x", "at": "2026-11-07T12:00:00+00:00"}]"#));
    });
    let gone = FakeRex::new();
    gone.with(|s| s.live.clear());
    let again = up(&f, &gone);
    assert_eq!(
        (
            again.out(&["reused"]),
            again.out(&["open_attention"]),
            again.out(&["stows"])
        ),
        (&Value::from(false), &Value::int(1), &Value::int(1))
    );
    let same = up(&f, &fake);
    assert_eq!(
        (
            same.out(&["reused"]),
            same.out(&["open_attention"]),
            same.out(&["stows"])
        ),
        (&Value::from(true), &Value::int(1), &Value::int(1))
    );
}

// ---- SpawnTest

#[test]
fn test_writer_gets_its_own_branch_worktree_and_a_marked_agent() {
    let f = Fixture::new("sp-writer");
    let fake = FakeRex::new();
    let out = f.spawned(&fake, "dev", &[]).out;
    assert_eq!(
        (s(&out, &["branch"]), s(&out, &["state"])),
        ("team/t1-dev", "idle")
    );
    assert!(Path::new(s(&out, &["worktree"])).join("lib.py").is_file());
    let launch = &fake.launched()[0];
    let mut expected: Vec<String> = vec!["env".into()];
    for name in WORKER_UNSET_ENV {
        expected.push("-u".into());
        expected.push(name.into());
    }
    expected.extend(
        [
            "REX_TEAM_TASK=t1",
            "REX_TEAM_ROLE=dev",
            "claude",
            "--model",
            "haiku",
            "--permission-mode",
            "bypassPermissions",
        ]
        .map(String::from),
    );
    assert_eq!(launch.argv, expected);
    assert_eq!(
        launch.argv[..5],
        [
            "env",
            "-u",
            "ANTHROPIC_API_KEY",
            "-u",
            "ANTHROPIC_AUTH_TOKEN"
        ]
    );
    assert_eq!(
        (launch.label.as_str(), launch.cwd.as_str()),
        ("t1-dev", s(&out, &["worktree"]))
    );
    assert_eq!(s(&out, &["tab_label"]), "dev · claude");
}

#[test]
fn test_every_agent_starts_allow_all_and_safe_states_its_ask_first_flags() {
    // Allow-all flags, then the ask-first flags `--safe` must pass. `None` refuses.
    struct Mode {
        agent: &'static str,
        allow: &'static [&'static str],
        safe_mode: Option<&'static [&'static str]>,
        refusal: Option<&'static str>,
    }
    let cases = [
        Mode {
            agent: "claude",
            allow: &["--permission-mode", "bypassPermissions"],
            safe_mode: Some(&["--permission-mode", "default"]),
            refusal: None,
        },
        Mode {
            agent: "codex",
            allow: &["--dangerously-bypass-approvals-and-sandbox"],
            safe_mode: Some(&[
                "--ask-for-approval",
                "on-request",
                "--sandbox",
                "workspace-write",
            ]),
            refusal: None,
        },
        Mode {
            agent: "grok",
            allow: &["--always-approve"],
            safe_mode: Some(&["--permission-mode", "default"]),
            refusal: None,
        },
        Mode {
            agent: "copilot",
            allow: &["--allow-all-tools", "--allow-all-paths", "--no-ask-user"],
            safe_mode: None,
            refusal: Some(
                "copilot cannot take --safe: copilot --help lists no ask-first mode, and defaultPermissionMode allow-all or an inherited COPILOT_ALLOW_ALL bypasses prompts. Spawn copilot without --safe, or use claude, grok or codex",
            ),
        },
        Mode {
            agent: "agy",
            allow: &["--dangerously-skip-permissions"],
            safe_mode: None,
            refusal: Some(
                "agy cannot take --safe: agy --help lists --dangerously-skip-permissions and --mode accept-edits, auto, plan, and no ask-first mode. Spawn agy without --safe, or use claude, grok or codex",
            ),
        },
    ];
    for Mode {
        agent,
        allow,
        safe_mode,
        refusal,
    } in cases
    {
        for safe in [false, true] {
            let f = Fixture::new("sp-allow-all");
            let fake = FakeRex::new();
            assert_eq!(up(&f, &fake).code, 0);
            let ran = spawn(&f, &fake, "w", agent, if safe { &["--safe"] } else { &[] });
            if safe && safe_mode.is_none() {
                assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{agent}");
                assert_eq!(ran.message(), refusal.unwrap(), "{agent}");
                assert!(fake.launched().is_empty(), "{agent}");
                assert!(
                    !keys(at(&f.state(), &["workers"])).contains(&"w".to_string()),
                    "{agent}"
                );
                continue;
            }
            assert_eq!(ran.code, 0, "{agent} safe={safe}: {:?}", ran.err);
            let mode = if safe { safe_mode.unwrap() } else { allow };
            let mut launch = vec![agent.to_string()];
            launch.extend(mode.iter().map(|flag| (*flag).to_string()));
            assert_eq!(strs(ran.out(&["launch"])), launch, "{agent} safe={safe}");
            let other = if safe {
                allow
            } else {
                safe_mode.unwrap_or(&[])
            };
            for token in other {
                if !mode.contains(token) {
                    assert!(
                        !launch.iter().any(|arg| arg == token),
                        "{agent} safe={safe} launch has {token}"
                    );
                }
            }
            let mut env: Vec<String> = Vec::new();
            if agent == "copilot" && !safe {
                env.push("COPILOT_ALLOW_ALL=true".into());
            }
            env.extend(launch);
            assert_eq!(agent_part(&fake.launched()[0].argv), env, "{agent}");
            assert_eq!(
                at(&f.state(), &["workers", "w", "allow_all"]),
                &Value::from(!safe),
                "{agent}"
            );
            assert_eq!(
                s(&f.state(), &["workers", "w", "launch_mode"]),
                if safe { "ask-first" } else { "allow-all" },
                "{agent}"
            );
        }
    }
}

/// The ask-first flags each `--safe` kind launches with, in argv order.
const GROK_ASK_FIRST: [&str; 2] = ["--permission-mode", "default"];
const CODEX_ASK_FIRST: [&str; 4] = [
    "--ask-for-approval",
    "on-request",
    "--sandbox",
    "workspace-write",
];

#[test]
fn test_grok_and_codex_safe_record_ask_first_and_reconnect_reports_the_flags() {
    for (agent, flags, allow) in [
        (
            "grok",
            &GROK_ASK_FIRST[..],
            &["grok", "--always-approve"][..],
        ),
        (
            "codex",
            &CODEX_ASK_FIRST[..],
            &["codex", "--dangerously-bypass-approvals-and-sandbox"][..],
        ),
    ] {
        let f = Fixture::new("sp-safe-grok-codex");
        let fake = FakeRex::new();
        assert_eq!(up(&f, &fake).code, 0, "{agent}");
        let ran = spawn(&f, &fake, "w", agent, &["--safe"]);
        assert_eq!(ran.code, 0, "{agent}: {:?}", ran.err);
        let mut launch = vec![agent.to_string()];
        launch.extend(flags.iter().map(|f| (*f).to_string()));
        assert_eq!(strs(ran.out(&["launch"])), launch, "{agent}");
        assert_eq!(agent_part(&fake.launched()[0].argv), launch, "{agent}");
        assert_eq!(
            s(&f.state(), &["workers", "w", "launch_mode"]),
            "ask-first",
            "{agent}"
        );
        assert_eq!(
            at(&f.state(), &["workers", "w", "allow_all"]),
            &Value::from(false),
            "{agent}"
        );
        let again = spawn(&f, &fake, "w", agent, &["--safe"]);
        assert_eq!(
            (again.code, again.out(&["reused"])),
            (0, &Value::from(true)),
            "{agent}"
        );
        assert_eq!(strs(again.out(&["launch"])), launch, "{agent}");
        // A held allow-all worker of the same kind is not turned ask-first by a repeated `--safe`.
        let seated = spawn(&f, &fake, "v", agent, &[]);
        assert_eq!(seated.code, 0, "{agent}: {:?}", seated.err);
        assert_eq!(strs(seated.out(&["launch"])), allow, "{agent}");
        let refused = spawn(&f, &fake, "v", agent, &["--safe"]);
        assert_eq!(
            (refused.code, refused.code()),
            (1, "tier_mismatch"),
            "{agent}"
        );
        assert_eq!(
            s(&f.state(), &["workers", "v", "launch_mode"]),
            "allow-all",
            "{agent}"
        );
    }
}

/// codex and grok take their global flags before any subcommand; the interactive launch has none,
/// so the ask-first flags follow the model and effort flags.
#[test]
fn test_safe_flags_follow_the_model_and_effort_flags() {
    let cases: [(&str, &[&str]); 2] = [
        (
            "codex",
            &[
                "codex",
                "-m",
                "gpt-5.5",
                "-c",
                "model_reasoning_effort=high",
                "--ask-for-approval",
                "on-request",
                "--sandbox",
                "workspace-write",
            ],
        ),
        (
            "grok",
            &[
                "grok",
                "--model",
                "grok-5",
                "--reasoning-effort",
                "high",
                "--permission-mode",
                "default",
            ],
        ),
    ];
    for (agent, want) in cases {
        let f = Fixture::new("sp-safe-order");
        let fake = FakeRex::new();
        assert_eq!(up(&f, &fake).code, 0, "{agent}");
        let model = if agent == "codex" {
            "gpt-5.5"
        } else {
            "grok-5"
        };
        let ran = spawn(
            &f,
            &fake,
            "w",
            agent,
            &["--model", model, "--effort", "high", "--safe"],
        );
        assert_eq!(ran.code, 0, "{agent}: {:?}", ran.err);
        assert_eq!(strs(ran.out(&["launch"])), want, "{agent}");
        assert_eq!(agent_part(&fake.launched()[0].argv), want, "{agent}");
    }
}

/// Every allow-all flag and variable any kind uses; none may reach an ask-first launch.
const BYPASS_TOKENS: [&str; 10] = [
    "bypassPermissions",
    "--dangerously-bypass-approvals-and-sandbox",
    "--always-approve",
    "--dangerously-skip-permissions",
    "--allow-all-tools",
    "--allow-all-paths",
    "--no-ask-user",
    "--approve",
    "COPILOT_ALLOW_ALL=true",
    "danger-full-access",
];

#[test]
fn test_no_ask_first_launch_carries_a_bypass_flag_and_the_other_kinds_refuse_safe() {
    for agent in ["claude", "codex", "grok", "agy", "copilot", "pi"] {
        let f = Fixture::new("sp-safe-nobypass");
        let fake = FakeRex::new();
        assert_eq!(up(&f, &fake).code, 0, "{agent}");
        let extra: &[&str] = if agent == "pi" {
            &["--model", "ollama/qwen3", "--safe"]
        } else {
            &["--safe"]
        };
        let ran = spawn(&f, &fake, "w", agent, extra);
        if ["agy", "copilot", "pi"].contains(&agent) {
            assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{agent}");
            assert!(
                ran.message()
                    .starts_with(&format!("{agent} cannot take --safe")),
                "{agent}: {}",
                ran.message()
            );
            assert!(fake.launched().is_empty(), "{agent}");
            continue;
        }
        assert_eq!(ran.code, 0, "{agent}: {:?}", ran.err);
        let argv = &fake.launched()[0].argv;
        for token in BYPASS_TOKENS {
            assert!(
                !argv.iter().any(|arg| arg.contains(token)),
                "{agent} ask-first launch carries {token}: {argv:?}"
            );
            assert!(
                !strs(ran.out(&["launch"]))
                    .iter()
                    .any(|arg| arg.contains(token)),
                "{agent} reported launch carries {token}"
            );
        }
    }
}

#[test]
fn test_a_safe_claude_spawn_records_ask_first_and_reconnect_reports_the_flags() {
    let f = Fixture::new("sp-safe-claude");
    let fake = FakeRex::new();
    up(&f, &fake);
    let ran = spawn(&f, &fake, "w", "claude", &["--safe"]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        strs(ran.out(&["launch"])),
        ["claude", "--permission-mode", "default"]
    );
    assert_eq!(s(&f.state(), &["workers", "w", "launch_mode"]), "ask-first");
    assert_eq!(
        at(&f.state(), &["workers", "w", "allow_all"]),
        &Value::from(false)
    );
    let again = spawn(&f, &fake, "w", "claude", &["--safe"]);
    assert_eq!(
        (again.code, again.out(&["reused"])),
        (0, &Value::from(true))
    );
    assert_eq!(
        strs(again.out(&["launch"])),
        ["claude", "--permission-mode", "default"]
    );
}

/// A version-12 worker with `allow_all: false` did not receive ask-first flags.
fn legacy_claude(f: &Fixture, fake: &Rc<FakeRex>) {
    up(f, fake);
    assert_eq!(spawn(f, fake, "w", "claude", &[]).code, 0);
    f.edit_state(|r| {
        set(r, &["schema_version"], Value::int(12));
        support::del(r, &["prior_fixes"]);
        set(r, &["workers", "w", "allow_all"], Value::from(false));
        support::del(r, &["workers", "w", "launch_mode"]);
        support::del(r, &["title"]);
    });
}

#[test]
fn test_a_version_12_prompted_worker_reconnects_with_no_permission_flags() {
    let f = Fixture::new("sp-legacy-reconnect");
    let fake = FakeRex::new();
    legacy_claude(&f, &fake);
    let ran = spawn(&f, &fake, "w", "claude", &[]);
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(true)));
    assert_eq!(strs(ran.out(&["launch"])), ["claude"]);
    assert_eq!(at(&f.state(), &["schema_version"]), &Value::int(16));
    assert_eq!(s(&f.state(), &["workers", "w", "launch_mode"]), "legacy");
    assert_eq!(
        at(&f.state(), &["workers", "w", "allow_all"]),
        &Value::from(false)
    );
}

#[test]
fn test_safe_cannot_reconnect_to_a_legacy_worker() {
    let f = Fixture::new("sp-legacy-safe");
    let fake = FakeRex::new();
    legacy_claude(&f, &fake);
    let ran = spawn(&f, &fake, "w", "claude", &["--safe"]);
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
    assert!(
        ran.message().contains("earlier plugin version") && ran.message().contains("--safe"),
        "{}",
        ran.message()
    );
}

#[test]
fn test_safe_cannot_reconnect_to_a_legacy_grok_or_codex_worker() {
    for agent in ["grok", "codex"] {
        let f = Fixture::new("sp-legacy-safe-kind");
        let fake = FakeRex::new();
        up(&f, &fake);
        assert_eq!(spawn(&f, &fake, "w", agent, &[]).code, 0, "{agent}");
        f.edit_state(|r| {
            set(r, &["schema_version"], Value::int(12));
            support::del(r, &["prior_fixes"]);
            set(r, &["workers", "w", "allow_all"], Value::from(false));
            support::del(r, &["workers", "w", "launch_mode"]);
            support::del(r, &["title"]);
        });
        let ran = spawn(&f, &fake, "w", agent, &["--safe"]);
        assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"), "{agent}");
        assert!(
            ran.message().contains("earlier plugin version"),
            "{agent}: {}",
            ran.message()
        );
        assert_eq!(
            s(&f.state(), &["workers", "w", "launch_mode"]),
            "legacy",
            "{agent}"
        );
    }
}

#[test]
fn test_every_worker_starts_without_api_keys_or_cloud_billing_whatever_its_kind_or_mode() {
    // Synthetic values; never credentials. The lead's shell exports such keys (issue #186).
    let keys: Vec<(String, String)> = WORKER_UNSET_ENV
        .iter()
        .map(|n| {
            (
                n.to_string(),
                format!("synthetic-{}-0000", n.to_lowercase()),
            )
        })
        .collect();
    // The list is the operator's decision (#186): a name dropped from it must fail here, not pass by construction.
    assert_eq!(
        WORKER_UNSET_ENV,
        [
            "ANTHROPIC_API_KEY",
            "ANTHROPIC_AUTH_TOKEN",
            "ANTHROPIC_FOUNDRY_API_KEY",
            "ANTHROPIC_FOUNDRY_AUTH_TOKEN",
            "AWS_BEARER_TOKEN_BEDROCK",
            "CLAUDE_CODE_USE_BEDROCK",
            "CLAUDE_CODE_USE_VERTEX",
            "CLAUDE_CODE_USE_FOUNDRY",
            "CLAUDE_CODE_USE_ANTHROPIC_AWS",
            "CLAUDE_CODE_USE_GATEWAY",
            "OPENAI_API_KEY",
            "CODEX_API_KEY",
            "AZURE_OPENAI_API_KEY",
            "XAI_API_KEY",
            "GROK_CODE_XAI_API_KEY",
            "GEMINI_API_KEY",
            "GOOGLE_API_KEY",
            "GOOGLE_AI_API_KEY",
            "GOOGLE_GENAI_API_KEY",
            "GOOGLE_GENAI_USE_VERTEXAI",
            "OPENROUTER_API_KEY",
            "CURSOR_API_KEY",
            "GATEWAY_API_KEY",
            "AI_GATEWAY_API_KEY",
            "TOGETHER_API_KEY",
            "ANT_LING_API_KEY",
            "BASETEN_API_KEY",
            "CEREBRAS_API_KEY",
            "CLOUDFLARE_API_KEY",
            "DEEPSEEK_API_KEY",
            "FIREWORKS_API_KEY",
            "GOOGLE_CLOUD_API_KEY",
            "GROQ_API_KEY",
            "KIMI_API_KEY",
            "LLAMA_API_KEY",
            "META_API_KEY",
            "MINIMAX_API_KEY",
            "MINIMAX_CN_API_KEY",
            "MISTRAL_API_KEY",
            "MOONSHOT_API_KEY",
            "NVIDIA_API_KEY",
            "OPENCODE_API_KEY",
            "QWEN_TOKEN_PLAN_API_KEY",
            "QWEN_TOKEN_PLAN_CN_API_KEY",
            "QWEN_TOKEN_PLAN_INDIVIDUAL_API_KEY",
            "QWEN_TOKEN_PLAN_INDIVIDUAL_CN_API_KEY",
            "QWEN_TOKEN_PLAN_TEAM_API_KEY",
            "QWEN_TOKEN_PLAN_TEAM_CN_API_KEY",
            "XIAOMI_API_KEY",
            "XIAOMI_TOKEN_PLAN_AMS_API_KEY",
            "XIAOMI_TOKEN_PLAN_CN_API_KEY",
            "XIAOMI_TOKEN_PLAN_SGP_API_KEY",
            "ZAI_API_KEY",
            "ZAI_CODING_CN_API_KEY",
        ]
    );
    // The cloud credentials a pi worker starts without (pi's bundled AWS and Google SDKs read them).
    assert_eq!(
        PI_UNSET_ENV,
        [
            "AWS_ACCESS_KEY_ID",
            "AWS_SECRET_ACCESS_KEY",
            "AWS_SESSION_TOKEN",
            "AWS_ACCESS_KEY",
            "AWS_SECRET_KEY",
            "AWS_CREDENTIAL_EXPIRATION",
            "AWS_PROFILE",
            "AWS_DEFAULT_PROFILE",
            "AWS_SHARED_CREDENTIALS_FILE",
            "AWS_CONFIG_FILE",
            "AWS_WEB_IDENTITY_TOKEN_FILE",
            "AWS_ROLE_ARN",
            "AWS_ROLE_SESSION_NAME",
            "AWS_CONTAINER_CREDENTIALS_RELATIVE_URI",
            "AWS_CONTAINER_CREDENTIALS_FULL_URI",
            "AWS_CONTAINER_AUTHORIZATION_TOKEN",
            "AWS_CONTAINER_AUTHORIZATION_TOKEN_FILE",
            "AWS_LOGIN_CACHE_DIRECTORY",
            "GOOGLE_APPLICATION_CREDENTIALS",
            "GOOGLE_GENAI_ACCESS_TOKEN",
            "CLOUDSDK_CONFIG",
        ]
    );
    let cloud: Vec<(String, String)> = PI_UNSET_ENV
        .iter()
        .filter(|n| !WORKER_UNSET_ENV.contains(n))
        .map(|n| {
            (
                n.to_string(),
                format!("synthetic-{}-0000", n.to_lowercase()),
            )
        })
        .collect();
    for required in [
        "ANTHROPIC_API_KEY",
        "ANTHROPIC_AUTH_TOKEN",
        "OPENAI_API_KEY",
        "XAI_API_KEY",
        "GEMINI_API_KEY",
        "GOOGLE_API_KEY",
        "GOOGLE_AI_API_KEY",
        "CLAUDE_CODE_USE_BEDROCK",
        "CLAUDE_CODE_USE_VERTEX",
    ] {
        assert!(WORKER_UNSET_ENV.contains(&required), "{required}");
    }
    for agent in ["agy", "claude", "codex", "copilot", "grok", "pi"] {
        for safe in [false, true] {
            if safe && agent != "claude" {
                continue;
            }
            let f = Fixture::new("sp-keys");
            // A fake agent that prints the environment it was started with, and nothing else.
            let bin = f.root().join("agents");
            std::fs::create_dir_all(&bin).expect("bin");
            let fake_agent = bin.join(agent);
            std::fs::write(&fake_agent, "#!/bin/sh\nexec /usr/bin/env\n").expect("agent");
            std::os::unix::fs::PermissionsExt::set_mode(
                &mut std::fs::metadata(&fake_agent).expect("meta").permissions(),
                0o755,
            );
            std::fs::set_permissions(
                &fake_agent,
                std::os::unix::fs::PermissionsExt::from_mode(0o755),
            )
            .expect("chmod");
            for (name, value) in keys.iter().chain(&cloud) {
                f.set_env(name, value);
            }
            let fake = FakeRex::new();
            fake.with(|s| {
                s.footers
                    .insert(FIRST_BLOCK.into(), "Flint (rec) │ t1-dev".into());
            });
            assert_eq!(up(&f, &fake).code, 0);
            let mut extra: Vec<&str> = Vec::new();
            if agent == "pi" {
                extra.extend(["--model", "rec/flint"]);
            }
            if safe {
                extra.push("--safe");
            }
            let ran = spawn(&f, &fake, "w", agent, &extra);
            assert_eq!(ran.code, 0, "{agent}: {:?}", ran.err);
            let argv = fake.launched()[0].argv.clone();
            let mut prefix = vec!["env".to_string()];
            let pi_only: &[&str] = if agent == "pi" { &PI_UNSET_ENV } else { &[] };
            for name in WORKER_UNSET_ENV.iter().chain(pi_only) {
                prefix.push("-u".into());
                prefix.push((*name).into());
            }
            assert_eq!(argv.get(..prefix.len()), Some(&prefix[..]), "{agent}");
            let started = {
                let _fork = fake_rex::spawning();
                std::process::Command::new(&argv[0])
                    .args(&argv[1..])
                    .env_clear()
                    .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
                    .envs(keys.iter().chain(&cloud).map(|(k, v)| (k, v)))
                    .output()
                    .expect("run the launch argv")
            };
            assert!(started.status.success(), "{agent}");
            let printed = String::from_utf8_lossy(&started.stdout).into_owned();
            let names: Vec<&str> = printed
                .lines()
                .map(|l| l.split('=').next().unwrap_or_default())
                .collect();
            for (name, _) in &keys {
                assert!(
                    !names.contains(&name.as_str()),
                    "{agent} safe={safe}: {name} reached the worker"
                );
            }
            // Pi loses the cloud credentials too; other kinds keep them for the work itself.
            for (name, _) in &cloud {
                assert_eq!(
                    names.contains(&name.as_str()),
                    agent != "pi",
                    "{agent} safe={safe}: {name}"
                );
            }
            assert!(printed.lines().any(|l| l == "REX_TEAM_ROLE=w"), "{agent}");
            let shown = format!(
                "{argv:?} {} {} {}",
                json::dumps(&ran.out),
                json::dumps(&ran.err),
                json::dumps(&f.state())
            );
            for (_, value) in keys.iter().chain(&cloud) {
                assert!(
                    !shown.contains(value.as_str()),
                    "{agent}: a key value leaked"
                );
            }
        }
    }
}

#[test]
fn test_a_version_8_record_migrates_its_workers_to_prompted() {
    let f = Fixture::new("sp-v8");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    f.edit_state(|r| {
        set(r, &["schema_version"], Value::int(8));
        support::del(r, &["prior_fixes"]);
        support::del(r, &["workers", "dev", "allow_all"]);
        support::del(r, &["workers", "dev", "launch_mode"]);
        support::del(r, &["title"]);
    });
    assert_eq!(f.cli(&fake, &["status", "--task", "t1"]).code, 0);
    assert_eq!(at(&f.state(), &["schema_version"]), &Value::int(16));
    assert_eq!(
        at(&f.state(), &["workers", "dev", "allow_all"]),
        &Value::from(false)
    );
    assert_eq!(s(&f.state(), &["workers", "dev", "launch_mode"]), "legacy");
}

#[test]
fn test_allow_all_is_rejected_below_version_9_and_unless_a_boolean_at_9() {
    let cases = [
        (8, Value::from(true), false),
        (9, Value::str("false"), false),
        (9, Value::int(0), false),
        (9, Value::Null, false),
        (9, Value::from(false), true),
        (9, Value::from(true), true),
    ];
    for (version, value, ok) in cases {
        let f = Fixture::new("sp-allow-v9");
        let fake = FakeRex::new();
        f.spawned(&fake, "dev", &[]);
        f.edit_state(|r| {
            set(r, &["schema_version"], Value::int(version));
            support::del(r, &["prior_fixes"]);
            set(r, &["workers", "dev", "allow_all"], value.clone());
            support::del(r, &["workers", "dev", "launch_mode"]);
            support::del(r, &["title"]);
        });
        let ran = f.cli(&fake, &["status", "--task", "t1"]);
        if ok {
            assert_eq!(ran.code, 0, "{version} {value:?}");
        } else {
            assert_eq!(
                (ran.code, ran.code()),
                (1, "state_corrupt"),
                "{version} {value:?}"
            );
        }
    }
}

#[test]
fn test_a_malformed_allow_all_never_reaches_the_launch_flags() {
    let f = Fixture::new("sp-bad-allow");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    f.edit_state(|r| set(r, &["workers", "dev", "allow_all"], Value::str("false")));
    let ran = spawn(&f, &fake, "dev", "claude", &["--model", "haiku"]);
    assert_eq!((ran.code, ran.code()), (1, "state_corrupt"));
}

/// At schema 13 `launch_mode` is one of three strings. Missing and unknown are `state_corrupt`.
#[test]
fn test_launch_mode_is_rejected_at_13_unless_it_is_one_of_the_three() {
    let cases = [
        (None, true, false),
        (Some("bogus"), true, false),
        (Some("allow-all"), true, true),
        (Some("ask-first"), false, true),
        (Some("legacy"), false, true),
    ];
    for (mode, allow_all, ok) in cases {
        let f = Fixture::new("sp-mode-13");
        let fake = FakeRex::new();
        f.spawned(&fake, "dev", &[]);
        f.edit_state(|r| {
            set(r, &["workers", "dev", "allow_all"], Value::from(allow_all));
            match mode {
                Some(mode) => {
                    set(r, &["workers", "dev", "launch_mode"], Value::str(mode));
                }
                None => support::del(r, &["workers", "dev", "launch_mode"]),
            }
        });
        let ran = f.cli(&fake, &["status", "--task", "t1"]);
        let label = mode.unwrap_or("missing");
        if ok {
            assert_eq!(ran.code, 0, "{label}");
        } else {
            assert_eq!((ran.code, ran.code()), (1, "state_corrupt"), "{label}");
            assert!(
                ran.message().contains("launch_mode"),
                "{label}: {}",
                ran.message()
            );
        }
    }
}

#[test]
fn test_a_bad_launch_mode_never_reaches_the_launch_flags() {
    let f = Fixture::new("sp-bad-mode");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    f.edit_state(|r| set(r, &["workers", "dev", "launch_mode"], Value::str("bogus")));
    let ran = spawn(&f, &fake, "dev", "claude", &["--model", "haiku"]);
    assert_eq!((ran.code, ran.code()), (1, "state_corrupt"));
    assert!(ran.message().contains("launch_mode"), "{}", ran.message());
    assert_eq!(ran.out, Value::Null, "{}", json::dumps(&ran.out));
    assert!(
        !ran.message().contains("--permission-mode"),
        "{}",
        ran.message()
    );
    assert!(
        !ran.message().contains("bypassPermissions"),
        "{}",
        ran.message()
    );
}

/// Schema 13: `allow-all` iff `allow_all`, and `ask-first` follows `ASK_FIRST_SINCE`.
#[test]
fn test_launch_mode_pairs_with_allow_all_at_schema_13() {
    let kinds = [
        ("claude", "haiku"),
        ("grok", "haiku"),
        ("codex", "haiku"),
        ("agy", "haiku"),
        ("pi", "ollama/llama"),
        ("copilot", "haiku"),
    ];
    let pairs = [
        ("allow-all", true),
        ("allow-all", false),
        ("legacy", false),
        ("legacy", true),
        ("ask-first", false),
        ("ask-first", true),
    ];
    for (agent, model) in kinds {
        for (mode, allow_all) in pairs {
            let ok = match (mode, allow_all) {
                ("allow-all", true) | ("legacy", false) => true,
                ("ask-first", false) => ["claude", "grok", "codex"].contains(&agent),
                _ => false,
            };
            let f = Fixture::new("sp-mode-pair");
            let fake = FakeRex::new();
            f.spawned(&fake, "dev", &[]);
            f.edit_state(|r| {
                set(r, &["workers", "dev", "agent"], Value::str(agent));
                set(r, &["workers", "dev", "model"], Value::str(model));
                set(r, &["workers", "dev", "allow_all"], Value::from(allow_all));
                set(r, &["workers", "dev", "launch_mode"], Value::str(mode));
            });
            let ran = f.cli(&fake, &["status", "--task", "t1"]);
            let label = format!("{agent} allow_all={allow_all} {mode}");
            if ok {
                assert_eq!(ran.code, 0, "{label}: {}", ran.message());
                continue;
            }
            assert_eq!(
                (ran.code, ran.code()),
                (1, "state_corrupt"),
                "{label}: {}",
                ran.message()
            );
            let message = ran.message();
            assert!(message.contains("launch_mode"), "{label}: {message}");
            if mode == "ask-first" && !allow_all {
                assert!(
                    message.contains(&format!("agent {agent} has no ask-first launch_mode")),
                    "{label}: {message}"
                );
                assert!(
                    !message.contains("disagrees with allow_all"),
                    "{label}: {message}"
                );
            } else if mode == "allow-all" {
                assert!(
                    message.contains("launch_mode allow-all disagrees with allow_all false"),
                    "{label}: {message}"
                );
            } else {
                assert!(
                    message.contains(&format!("launch_mode {mode} disagrees with allow_all true")),
                    "{label}: {message}"
                );
            }
        }
    }
}

#[test]
fn test_safe_cannot_reconnect_to_an_allow_all_worker() {
    let f = Fixture::new("sp-safe-reconnect");
    let fake = FakeRex::new();
    up(&f, &fake);
    spawn(&f, &fake, "w", "claude", &[]);
    let ran = spawn(&f, &fake, "w", "claude", &["--safe"]);
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
    let ran = spawn(&f, &fake, "w", "claude", &[]);
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(true)));
    assert_eq!(
        strs(ran.out(&["launch"])),
        ["claude", "--permission-mode", "bypassPermissions"]
    );
}

fn pi_spawn(f: &Fixture, fake: &Rc<FakeRex>, model: &str, extra: &[&str]) -> fake_rex::Ran {
    assert_eq!(up(f, fake).code, 0);
    let mut argv = vec!["--model", model];
    argv.extend_from_slice(extra);
    spawn(f, fake, "dev", "pi", &argv)
}

fn footer(fake: &Rc<FakeRex>, text: &str) {
    fake.with(|s| {
        s.footers.insert(FIRST_BLOCK.into(), text.into());
    });
}

fn no_model_wait(f: &Fixture) {
    f.shorten(|t| t.model_confirm_sec = 0.0);
}

#[test]
fn test_pi_launches_with_its_model_thinking_level_and_trust_flag() {
    let f = Fixture::new("sp-pi");
    let fake = FakeRex::new();
    footer(&fake, "Flint (rec) │ t1-dev │ 0%/65k");
    let ran = pi_spawn(&f, &fake, "rec/flint", &["--effort", "high"]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        strs(ran.out(&["launch"])),
        [
            "pi",
            "--model",
            "rec/flint",
            "--thinking",
            "high",
            "--approve"
        ]
    );
    assert_eq!(
        agent_part(&fake.launched()[0].argv),
        strs(ran.out(&["launch"]))
    );
}

#[test]
fn test_pi_safe_is_a_usage_error_on_a_fresh_spawn_and_on_a_held_worker() {
    let message = "pi cannot take --safe: pi --help lists --approve and --no-approve for project-local files and no ask-first mode. Spawn pi without --safe, or use claude, grok or codex";
    let f = Fixture::new("sp-pi-safe");
    let fake = FakeRex::new();
    footer(&fake, "Flint (rec) │ t1-dev");
    let ran = pi_spawn(&f, &fake, "rec/flint", &["--safe"]);
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    assert_eq!(ran.message(), message);
    assert!(fake.launched().is_empty());
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    let seated = pi_spawn(&f, &fake, "rec/flint", &[]);
    assert_eq!(seated.code, 0, "{:?}", seated.err);
    assert_eq!(
        strs(seated.out(&["launch"])),
        ["pi", "--model", "rec/flint", "--approve"]
    );
    let again = spawn(&f, &fake, "dev", "pi", &["--model", "rec/flint", "--safe"]);
    assert_eq!((again.code, again.code()), (2, "usage_error"));
    assert_eq!(again.message(), message);
    assert_eq!(
        at(&f.state(), &["workers", "dev", "allow_all"]),
        &Value::from(true)
    );
}

#[test]
fn copilot_fusion_uses_tiers_on_launch_and_reconnect() {
    for tier in ["standard", "high", "max"] {
        let f = Fixture::new("sp-fusion");
        let fake = FakeRex::new();
        assert_eq!(up(&f, &fake).code, 0);
        let args = ["--model", "fusion", "--effort", tier];
        for _ in 0..2 {
            let ran = spawn(&f, &fake, "dev", "copilot", &args);
            assert_eq!(ran.code, 0, "{:?}", ran.err);
            let launch = strs(ran.out(&["launch"]));
            assert_eq!(
                &launch[..5],
                ["copilot", "--model", "fusion", "--fusion-tier", tier]
            );
            let actual = agent_part(&fake.launched()[0].argv);
            assert_eq!(actual[0], "COPILOT_ALLOW_ALL=true");
            assert_eq!(actual[1..], launch);
        }
        assert_eq!(fake.launched().len(), 1);
    }
}

#[test]
fn fusion_rejects_unknown_tiers_and_respects_the_judge_floor() {
    let (f, fake, tip) = with_dev("fusion-floor");
    for tier in ["xhigh", "standard", "high"] {
        let result = spawn(
            &f,
            &fake,
            "judge",
            "copilot",
            &[
                "--ref",
                &tip,
                "--read-only",
                "--model",
                "fusion",
                "--effort",
                tier,
            ],
        );
        assert_eq!(
            result.code,
            if tier == "high" { 0 } else { 2 },
            "{:?}",
            result.err
        );
    }
}

#[test]
fn regular_copilot_keeps_reasoning_effort() {
    let f = Fixture::new("sp-ordinary");
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake).code, 0);
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "copilot",
        &["--model", "gpt-5", "--effort", "xhigh"],
    );
    assert_eq!(
        &strs(ran.out(&["launch"]))[..5],
        ["copilot", "--model", "gpt-5", "--reasoning-effort", "xhigh"]
    );
}

#[test]
fn test_copilot_safe_is_a_usage_error_on_a_fresh_spawn_and_on_a_held_worker() {
    let message = "copilot cannot take --safe: copilot --help lists no ask-first mode, and defaultPermissionMode allow-all or an inherited COPILOT_ALLOW_ALL bypasses prompts. Spawn copilot without --safe, or use claude, grok or codex";
    let f = Fixture::new("sp-copilot-safe");
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake).code, 0);
    let ran = spawn(&f, &fake, "dev", "copilot", &["--safe"]);
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    assert_eq!(ran.message(), message);
    assert!(fake.launched().is_empty());
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    let seated = spawn(&f, &fake, "dev", "copilot", &[]);
    assert_eq!(seated.code, 0, "{:?}", seated.err);
    assert_eq!(
        strs(seated.out(&["launch"])),
        [
            "copilot",
            "--allow-all-tools",
            "--allow-all-paths",
            "--no-ask-user"
        ]
    );
    let again = spawn(&f, &fake, "dev", "copilot", &["--safe"]);
    assert_eq!((again.code, again.code()), (2, "usage_error"));
    assert_eq!(again.message(), message);
    assert_eq!(
        at(&f.state(), &["workers", "dev", "allow_all"]),
        &Value::from(true)
    );
}

#[test]
fn test_pi_refuses_a_footer_that_shows_another_model_or_none() {
    for shown in [Some("Qwen3.8-27B-oQ4e-mtp │ t1-dev │ 0%/65k"), None] {
        let f = Fixture::new("sp-pi-footer");
        let fake = FakeRex::new();
        if let Some(shown) = shown {
            footer(&fake, shown);
        }
        no_model_wait(&f);
        let ran = pi_spawn(&f, &fake, "rec/flint", &[]);
        assert_eq!((ran.code, ran.code()), (1, "model_mismatch"), "{shown:?}");
        assert!(keys(at(&f.state(), &["workers"])).is_empty(), "{shown:?}");
    }
}

#[test]
fn test_pi_accepts_a_display_name_an_ollama_tag_and_a_thinking_suffix() {
    for (model, shown) in [
        (
            "omlx/claude-haiku-4-5",
            "Claude Haiku 4.5 (latest) │ t1-dev",
        ),
        (
            "ollama/qwen3.8:27b-mlx-ctx64k",
            "qwen3.8:27b-mlx-ctx64k │ t1-dev",
        ),
        ("rec/flint:high", "Flint (rec) │ t1-dev"),
    ] {
        let f = Fixture::new("sp-pi-names");
        let fake = FakeRex::new();
        footer(&fake, shown);
        let ran = pi_spawn(&f, &fake, model, &[]);
        assert_eq!(ran.code, 0, "{model}: {:?}", ran.err);
    }
}

#[test]
fn test_pi_refuses_a_footer_that_names_the_model_only_outside_its_model_field() {
    for (model, shown) in [
        ("rec/dev", "Other Model │ t1-dev │ 0%/65k"),
        ("ollama/llama3", "llama3.1 │ t1-dev"),
        ("ollama/qwen3", "Qwen3.8-27B-oQ4e-mtp │ t1-dev"),
        ("omlx/gpt-5", "gpt-5-mini │ t1-dev"),
        ("ollama/qwen3", "Qwen3 Coder 30B │ t1-dev"),
        ("rec/flint", "Flint Mini (rec) │ t1-dev"),
    ] {
        let f = Fixture::new("sp-pi-outside");
        let fake = FakeRex::new();
        footer(&fake, shown);
        no_model_wait(&f);
        let ran = pi_spawn(&f, &fake, model, &[]);
        assert_eq!(
            (ran.code, ran.code()),
            (1, "model_mismatch"),
            "{model} {shown}"
        );
    }
}

#[test]
fn test_a_pi_spawn_that_fails_the_model_check_leaves_no_worker_tab_or_worktree() {
    let f = Fixture::new("sp-pi-undo");
    let fake = FakeRex::new();
    no_model_wait(&f);
    let ran = pi_spawn(&f, &fake, "rec/flint", &[]);
    assert_eq!((ran.code, ran.code()), (1, "model_mismatch"));
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    assert_eq!(fake.closed(), [FIRST_BLOCK]);
    assert!(!worktree(&f, "dev").exists());
    assert_eq!(git_out(&f.repo, &["branch", "--list", "team/t1-dev"]), "");
    let brief = f.home().join("brief.md");
    std::fs::write(&brief, "do it").expect("brief");
    let brief = brief.display().to_string();
    assert_eq!(
        f.cli(
            &fake,
            &["assign", "--task", "t1", "--role", "dev", "--brief", &brief]
        )
        .code,
        1
    );
    fake.with(|s| {
        s.footers.insert(
            "block:01a1b969-0000-7000-8000-000000000002".into(),
            "Flint (rec) │ t1-dev".into(),
        );
    });
    let ran = spawn(&f, &fake, "dev", "pi", &["--model", "rec/flint"]);
    assert_eq!(
        (ran.code, ran.out(&["reused"])),
        (0, &Value::from(false)),
        "{:?}",
        ran.err
    );
}

#[test]
fn test_the_first_assign_to_a_pi_worker_confirms_its_model() {
    for broken in ["footer", "capture"] {
        let f = Fixture::new("sp-pi-assign");
        let fake = FakeRex::new();
        footer(&fake, "Flint (rec) │ t1-dev");
        assert_eq!(pi_spawn(&f, &fake, "rec/flint", &[]).code, 0);
        let brief = f.home().join("brief.md");
        std::fs::write(&brief, "do it").expect("brief");
        let brief = brief.display().to_string();
        if broken == "footer" {
            footer(&fake, "Qwen3.8 │ t1-dev");
        } else {
            fake.with(|s| s.fail_capture = true);
        }
        no_model_wait(&f);
        let ran = f.cli(
            &fake,
            &["assign", "--task", "t1", "--role", "dev", "--brief", &brief],
        );
        assert_eq!((ran.code, ran.code()), (1, "model_mismatch"), "{broken}");
        assert_eq!(
            at(&f.state(), &["workers", "dev", "dispatches"]),
            &j("[]"),
            "{broken}"
        );
        assert!(
            ran.message().contains("team down --task t1 --role dev"),
            "{broken}"
        );
        fake.with(|s| s.fail_capture = false);
        footer(&fake, "Flint (rec) │ t1-dev");
        assert_eq!(
            f.cli(
                &fake,
                &["assign", "--task", "t1", "--role", "dev", "--brief", &brief]
            )
            .code,
            0
        );
    }
}

#[test]
fn test_a_capture_failure_during_the_spawn_check_removes_the_worker() {
    let f = Fixture::new("sp-pi-capture");
    let fake = FakeRex::new();
    // The tab is gone: closing it fails too, and the record and worktree still go.
    fake.with(|s| {
        s.fail_capture = true;
        s.fail_close = true;
    });
    no_model_wait(&f);
    let ran = pi_spawn(&f, &fake, "rec/flint", &[]);
    assert_eq!((ran.code, ran.code()), (1, "model_mismatch"));
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    assert!(ran.message().contains("cleanup also failed"));
    assert!(!worktree(&f, "dev").exists());
}

#[test]
fn test_a_failed_pi_check_never_removes_a_worker_that_replaced_it() {
    let f = Rc::new(Fixture::new("sp-pi-replaced"));
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake).code, 0);
    let path = f.scratch.record_path("t1");
    // A `down` and a new spawn seat another block on the role while the model check reads the pane.
    fake.on_capture(move |_| {
        let mut record = support::j(&std::fs::read_to_string(&path).expect("record"));
        set(
            &mut record,
            &["workers", "dev"],
            j(r#"{"agent": "pi", "model": "rec/flint", "effort": null, "allow_all": true, "launch_mode": "allow-all", "window": "window:x", "block": "block:other",
                  "worktree": "/w", "branch": "team/t1-dev", "commit": "c", "dispatches": [], "check": null}"#),
        );
        std::fs::write(&path, json::dumps(&record)).expect("write");
    });
    no_model_wait(&f);
    let ran = spawn(&f, &fake, "dev", "pi", &["--model", "rec/flint"]);
    assert_eq!((ran.code, ran.code()), (1, "model_mismatch"));
    assert_eq!(s(&f.state(), &["workers", "dev", "block"]), "block:other");
    assert!(worktree(&f, "dev").exists());
}

#[test]
fn test_a_malformed_pi_record_is_state_corrupt() {
    let cases = [
        ("model", Value::Null),
        ("model", Value::str("flint")),
        ("model", Value::str("rec/")),
        ("model", Value::str("/flint")),
        ("model", Value::str("rec/a b")),
        ("branch", Value::Null),
    ];
    for (field, value) in cases {
        let f = Fixture::new("sp-pi-corrupt");
        let fake = FakeRex::new();
        footer(&fake, "Flint (rec) │ t1-dev");
        assert_eq!(pi_spawn(&f, &fake, "rec/flint", &[]).code, 0);
        f.edit_state(|r| set(r, &["workers", "dev", field], value.clone()));
        let ran = f.cli(&fake, &["status", "--task", "t1"]);
        assert_eq!(
            (ran.code, ran.code()),
            (1, "state_corrupt"),
            "{field} {value:?}"
        );
    }
}

#[test]
fn test_pi_refuses_a_malformed_model() {
    for model in ["flint", "/", "rec/", "/flint", "rec flint/x", ""] {
        let f = Fixture::new("sp-pi-model");
        let fake = FakeRex::new();
        let ran = pi_spawn(&f, &fake, model, &[]);
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{model}");
        assert!(fake.launched().is_empty());
    }
}

fn refused_below(agent: &str, below: i64) {
    for (version, ok) in [(below - 1, false), (below, true)] {
        let f = Fixture::new("sp-agent-since");
        let fake = FakeRex::new();
        footer(&fake, "Flint (rec) │ t1-dev");
        assert_eq!(up(&f, &fake).code, 0);
        let extra: &[&str] = if agent == "pi" {
            &["--model", "rec/flint"]
        } else {
            &[]
        };
        assert_eq!(spawn(&f, &fake, "dev", agent, extra).code, 0);
        set_version(&f, version);
        let ran = f.cli(&fake, &["status", "--task", "t1"]);
        if ok {
            assert_eq!(ran.code, 0, "{agent} {version}: {:?}", ran.err);
        } else {
            assert_eq!(
                (ran.code, ran.code()),
                (1, "state_corrupt"),
                "{agent} {version}"
            );
        }
    }
}

#[test]
fn test_a_pi_worker_is_refused_below_version_10_and_accepted_at_it() {
    refused_below("pi", 10);
}

#[test]
fn test_a_copilot_worker_is_refused_below_version_11_and_accepted_at_it() {
    refused_below("copilot", 11);
}

#[test]
fn test_an_agy_worker_is_refused_below_version_12_and_accepted_at_it() {
    refused_below("agy", 12);
}

#[test]
fn test_copilot_launches_with_model_reasoning_effort_and_allow_all() {
    let f = Fixture::new("sp-copilot");
    let fake = FakeRex::new();
    up(&f, &fake);
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "copilot",
        &["--model", "gpt-5", "--effort", "high"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        strs(ran.out(&["launch"])),
        [
            "copilot",
            "--model",
            "gpt-5",
            "--reasoning-effort",
            "high",
            "--allow-all-tools",
            "--allow-all-paths",
            "--no-ask-user"
        ]
    );
    let ran = spawn(&f, &fake, "other", "copilot", &[]);
    assert_eq!(
        (ran.code, strs(ran.out(&["launch"]))[0].as_str()),
        (0, "copilot")
    );
    assert_eq!(
        agent_part(&fake.launched()[0].argv)[..2],
        ["COPILOT_ALLOW_ALL=true", "copilot"]
    );
}

fn reviewer_of_another_kind(agent: &str, lists: &str) {
    let f = Fixture::new("sp-review-kind");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    let ran = spawn(&f, &fake, "review", agent, &["--ref", &tip, "--read-only"]);
    assert_eq!(
        (ran.code, ran.out(&["branch"])),
        (0, &Value::Null),
        "{:?}",
        ran.err
    );
    assert_eq!(spawn(&f, &fake, "dev2", agent, &[]).code, 0);
    let ran = spawn(&f, &fake, "review2", agent, &["--ref", &tip, "--read-only"]);
    assert_eq!((ran.code, ran.code()), (1, "not_independent"));
    assert!(ran.message().contains(lists), "{}", ran.message());
}

#[test]
fn test_copilot_can_review_a_developer_of_another_kind_and_not_its_own() {
    reviewer_of_another_kind("copilot", "codex, grok");
}

#[test]
fn test_agy_can_review_a_developer_of_another_kind_and_not_its_own() {
    reviewer_of_another_kind("agy", "codex");
}

#[test]
fn test_agy_launches_with_model_effort_and_allow_all() {
    let f = Fixture::new("sp-agy");
    let fake = FakeRex::new();
    up(&f, &fake);
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "agy",
        &["--model", "gemini-4-hydrogen-high", "--effort", "xhigh"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        strs(ran.out(&["launch"])),
        [
            "agy",
            "--model",
            "gemini-4-hydrogen-high",
            "--effort",
            "xhigh",
            "--dangerously-skip-permissions"
        ]
    );
    assert_eq!(
        agent_part(&fake.launched()[0].argv),
        strs(ran.out(&["launch"]))
    );
    let ran = spawn(&f, &fake, "judge", "agy", &["--effort", "medium"]);
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
}

#[test]
fn test_an_agy_judge_at_high_effort_is_accepted() {
    let f = Fixture::new("sp-agy-judge");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    let ran = spawn(
        &f,
        &fake,
        "judge",
        "agy",
        &["--effort", "high", "--ref", &tip, "--read-only"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(strs(ran.out(&["launch"]))[..3], ["agy", "--effort", "high"]);
}

fn copilot_assigned(f: &Fixture, fake: &Rc<FakeRex>, react_on: usize) -> fake_rex::Ran {
    assert_eq!(up(f, fake).code, 0);
    assert_eq!(spawn(f, fake, "dev", "copilot", &[]).code, 0);
    if react_on > 0 {
        fake.on_keys(FIRST_BLOCK, move |fake, presses| {
            if presses == react_on {
                fake.set_status(FIRST_BLOCK, status("working", AFTER));
            }
        });
    }
    let brief = f.home().join("brief.md");
    std::fs::write(&brief, "do it").expect("brief");
    f.shorten(|t| t.submit_confirm_sec = 0.0);
    f.cli(
        fake,
        &[
            "assign",
            "--task",
            "t1",
            "--role",
            "dev",
            "--brief",
            &brief.display().to_string(),
        ],
    )
}

fn enters(fake: &Rc<FakeRex>, block: &str) -> usize {
    fake.writes()
        .iter()
        .filter(|w| matches!(w, Write::Keys(b, _) if b == block))
        .count()
}

fn dispatch_count(f: &Fixture, role: &str) -> usize {
    at(&f.state(), &["workers", role, "dispatches"])
        .as_array()
        .map_or(0, Vec::len)
}

#[test]
fn test_copilot_assign_presses_enter_again_until_the_worker_reacts() {
    let f = Fixture::new("sp-copilot-enter");
    let fake = FakeRex::new();
    let ran = copilot_assigned(&f, &fake, 3);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(enters(&fake, FIRST_BLOCK), 3);
    assert_eq!(dispatch_count(&f, "dev"), 1);
}

#[test]
fn test_copilot_assign_that_never_reacts_is_delivery_unconfirmed() {
    let f = Fixture::new("sp-copilot-never");
    let fake = FakeRex::new();
    let ran = copilot_assigned(&f, &fake, 0);
    assert_eq!((ran.code, ran.code()), (1, "delivery_unconfirmed"));
    assert_eq!(enters(&fake, FIRST_BLOCK), 4);
    assert_eq!(dispatch_count(&f, "dev"), 1);
}

#[test]
fn test_copilot_assign_whose_status_cannot_be_read_is_delivery_unconfirmed() {
    let f = Fixture::new("sp-copilot-unread");
    let fake = FakeRex::new();
    up(&f, &fake);
    assert_eq!(spawn(&f, &fake, "dev", "copilot", &[]).code, 0);
    fake.with(|s| s.fail_events = true); // `rex events` cannot start once the brief is pasted
    let brief = f.home().join("brief.md");
    std::fs::write(&brief, "do it").expect("brief");
    let ran = f.cli(
        &fake,
        &[
            "assign",
            "--task",
            "t1",
            "--role",
            "dev",
            "--brief",
            &brief.display().to_string(),
        ],
    );
    assert_eq!((ran.code, ran.code()), (1, "delivery_unconfirmed"));
    let kinds: Vec<String> = at(&f.state(), &["attention"])
        .as_array()
        .map(|a| a.iter().map(|e| s(e, &["kind"]).to_string()).collect())
        .unwrap_or_default();
    assert_eq!(kinds, ["delivery_unconfirmed"]);
    assert_eq!(dispatch_count(&f, "dev"), 1);
}

#[test]
fn test_pi_needs_a_model_and_seats_a_developer_only() {
    let f = Fixture::new("sp-pi-dev-only");
    let fake = FakeRex::new();
    up(&f, &fake);
    let ran = spawn(&f, &fake, "dev", "pi", &[]);
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    let ran = spawn(
        &f,
        &fake,
        "review",
        "pi",
        &["--model", "rec/flint", "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (2, "usage_error"));
    assert!(fake.launched().is_empty());
}

#[test]
fn test_reader_gets_a_detached_checkout_at_the_candidate() {
    let f = Fixture::new("sp-reader");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let candidate = head(&f.repo);
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", &candidate, "--read-only"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        (ran.out(&["branch"]), s(&ran.out, &["commit"])),
        (&Value::Null, candidate.as_str())
    );
    assert_eq!(
        agent_part(&fake.launched()[1].argv),
        ["codex", "--dangerously-bypass-approvals-and-sandbox"]
    );
}

#[test]
fn test_agent_that_never_reports_ready_is_not_ready() {
    let f = Fixture::new("sp-not-ready");
    let fake = FakeRex::new();
    up(&f, &fake);
    fake.on_launch(|fake, block| fake.with(|s| s.statuses.retain(|(b, _)| b != block)));
    let ran = spawn(&f, &fake, "dev", "claude", &["--timeout", "0"]);
    assert_eq!((ran.code, ran.code()), (1, "not_ready"));
    assert!(ran.message().contains("startup dialog"));
    assert!(ran.message().contains("team status --task t1"));
}

#[test]
fn test_an_agent_that_errors_at_startup_is_named_not_left_to_time_out() {
    let f = Fixture::new("sp-agent-error");
    let fake = FakeRex::new();
    up(&f, &fake);
    fake.on_launch(|fake, block| fake.set_status(block, status("error", AFTER)));
    let ran = spawn(&f, &fake, "dev", "claude", &["--timeout", "5"]);
    assert_eq!((ran.code, ran.code()), (1, "agent_failed"));
    assert!(ran.message().contains("team down --task t1 --role dev"));
}

#[test]
fn test_the_reviewer_must_be_another_agent_kind_than_the_developer() {
    let f = Fixture::new("sp-review-indep");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = spawn(&f, &fake, "review", "claude", &["--read-only"]);
    assert_eq!((ran.code, ran.code()), (1, "not_independent"));
    assert!(!keys(at(&f.state(), &["workers"])).contains(&"review".to_string()));
    let ran = spawn(&f, &fake, "review", "grok", &["--read-only"]);
    assert_eq!((ran.code, ran.out(&["branch"])), (0, &Value::Null));
}

#[test]
fn test_repeating_a_spawn_reconnects_to_the_live_worker() {
    let f = Fixture::new("sp-reconnect");
    let fake = FakeRex::new();
    let first = f.spawned(&fake, "dev", &[]).out;
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!(
        (
            ran.code,
            s(&ran.out, &["block"]),
            ran.out(&["reused"]),
            fake.launched().len()
        ),
        (0, s(&first, &["block"]), &Value::from(true), 1)
    );
}

fn kept_after_down(f: &Fixture, fake: &Rc<FakeRex>) -> Value {
    let first = f.spawned(fake, "dev", &[]).out;
    f.cli(fake, &["down", "--task", "t1", "--role", "dev"]);
    first
}

fn commit_file(dir: &Path, name: &str, text: &str, message: &str) {
    std::fs::write(dir.join(name), text).expect("write");
    git(dir, &["add", name]);
    git(
        dir,
        &[
            "-c",
            "user.email=t@t",
            "-c",
            "user.name=t",
            "commit",
            "-qm",
            message,
        ],
    );
}

#[test]
fn test_spawn_ref_fast_forwards_a_clean_kept_worktree_and_reports_where_it_is() {
    let f = Fixture::new("sp-ff");
    let fake = FakeRex::new();
    let first = kept_after_down(&f, &fake);
    commit_file(&f.repo, "next.txt", "next\n", "next");
    let tip = head(&f.repo);
    assert_ne!(tip, s(&first, &["commit"]));
    let ran = spawn(&f, &fake, "dev", "claude", &["--ref", &tip]);
    assert_eq!((ran.code, s(&ran.out, &["commit"])), (0, tip.as_str()));
    assert_eq!(head(Path::new(s(&ran.out, &["worktree"]))), tip);
}

#[test]
fn test_spawn_ref_never_moves_a_kept_worktree_that_has_its_own_work() {
    let f = Fixture::new("sp-kept-own");
    let fake = FakeRex::new();
    let first = kept_after_down(&f, &fake);
    let dir = PathBuf::from(s(&first, &["worktree"]));
    commit_file(&dir, "mine.txt", "mine\n", "mine");
    let mine = head(&dir);
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "claude",
        &["--ref", s(&first, &["commit"])],
    );
    assert_eq!((ran.code, ran.code()), (1, "worktree_conflict"));
    assert_eq!(head(&dir), mine);
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, s(&ran.out, &["commit"])), (0, mine.as_str()));
}

#[test]
fn test_spawn_ref_covers_a_kept_branch_whose_worktree_was_removed() {
    let f = Fixture::new("sp-kept-removed");
    let fake = FakeRex::new();
    let first = kept_after_down(&f, &fake);
    let dir = PathBuf::from(s(&first, &["worktree"]));
    commit_file(&dir, "mine.txt", "mine\n", "mine");
    let mine = head(&dir);
    git(&f.repo, &["worktree", "remove", &dir.display().to_string()]);
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "claude",
        &["--ref", s(&first, &["commit"])],
    );
    assert_eq!((ran.code, ran.code()), (1, "worktree_conflict"));
    assert!(
        !dir.exists(),
        "the refused spawn removed the worktree it re-added"
    );
    assert_eq!(git_out(&f.repo, &["rev-parse", "team/t1-dev"]), mine);
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, s(&ran.out, &["commit"])), (0, mine.as_str()));
}

#[test]
fn test_an_ancestry_check_that_fails_is_a_git_failure_not_a_conflict() {
    // Python mocks `subprocess.run` to make `merge-base` exit 128; here a real
    // `--ref` naming a blob makes it fail the same way, with git's stderr withheld.
    let f = Fixture::new("sp-ancestry");
    let fake = FakeRex::new();
    let first = kept_after_down(&f, &fake);
    let dir = PathBuf::from(s(&first, &["worktree"]));
    commit_file(&dir, "mine.txt", "mine\n", "mine");
    let blob = git_out(&f.repo, &["rev-parse", "HEAD:lib.py"]);
    let ran = spawn(&f, &fake, "dev", "claude", &["--ref", &blob]);
    assert_eq!((ran.code, ran.code()), (1, "git_failed"), "{:?}", ran.err);
    assert!(
        ran.message()
            .contains("`git merge-base --is-ancestor` failed in")
    );
    assert!(!ran.message().contains("fatal"));
}

#[test]
fn test_role_held_by_another_agent_is_refused() {
    let f = Fixture::new("sp-role-taken");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let ran = spawn(&f, &fake, "dev", "codex", &[]);
    assert_eq!((ran.code, ran.code()), (1, "role_taken"));
}

#[test]
fn test_failed_launch_leaves_no_worktree_or_branch_and_can_be_retried() {
    let f = Fixture::new("sp-failed-launch");
    let fake = FakeRex::new();
    fake.with(|s| s.fail_run = true);
    up(&f, &fake);
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert_eq!(git_out(&f.repo, &["branch", "--list", "team/t1-dev"]), "");
    assert!(!worktree(&f, "dev").exists());
    fake.with(|s| s.fail_run = false);
    assert_eq!(spawn(&f, &fake, "dev", "claude", &[]).code, 0);
}

#[test]
fn test_after_a_rex_restart_the_task_resumes_on_its_worktree() {
    let f = Fixture::new("sp-restart");
    let fake = FakeRex::new();
    let first = f.spawned(&fake, "dev", &[]).out;
    std::fs::write(
        Path::new(s(&first, &["worktree"])).join("work.txt"),
        "in progress\n",
    )
    .expect("work");
    fake.with(|s| {
        s.live.clear();
        s.statuses.clear();
        s.new_session_id = "session:01a1b9ff-0000-7000-8000-000000000002".into();
    });
    let ran = up(&f, &fake);
    assert_eq!(
        (
            ran.code,
            ran.out(&["reused"]),
            strs(ran.out(&["workers"])),
            s(&ran.out, &["base"])
        ),
        (
            0,
            &Value::from(false),
            vec!["dev".to_string()],
            s(&f.state(), &["base"])
        )
    );
    assert_eq!(spawn(&f, &fake, "dev", "claude", &[]).code(), "role_taken");
    assert_eq!(
        f.cli(&fake, &["down", "--task", "t1", "--role", "dev"])
            .code,
        0
    );
    assert!(fake.closed().is_empty());
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(s(&ran.out, &["worktree"]), s(&first, &["worktree"]));
    assert_eq!(
        std::fs::read_to_string(Path::new(s(&ran.out, &["worktree"])).join("work.txt"))
            .expect("kept"),
        "in progress\n"
    );
}

#[test]
fn test_a_failed_launch_keeps_a_branch_it_did_not_create() {
    let f = Fixture::new("sp-keep-branch");
    git(&f.repo, &["branch", "team/t1-dev"]);
    let fake = FakeRex::new();
    fake.with(|s| s.fail_run = true);
    up(&f, &fake);
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert!(!ran.message().contains("launch failed"));
    assert!(ran.message().contains("`rex run` exited 1"));
    assert!(git_out(&f.repo, &["branch", "--list", "team/t1-dev"]).contains("team/t1-dev"));
}

#[test]
fn test_a_foreign_directory_at_the_worktree_path_is_refused() {
    let f = Fixture::new("sp-foreign");
    let fake = FakeRex::new();
    up(&f, &fake);
    std::fs::create_dir_all(worktree(&f, "dev")).expect("foreign");
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, ran.code()), (1, "worktree_conflict"));
}

#[test]
fn a_dangling_symlink_at_the_worktree_path_is_refused_never_followed() {
    let f = Fixture::new("sp-symlink");
    let fake = FakeRex::new();
    up(&f, &fake);
    let path = worktree(&f, "dev");
    std::fs::create_dir_all(path.parent().expect("parent")).expect("parent");
    std::os::unix::fs::symlink(f.root().join("elsewhere"), &path).expect("symlink");
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, ran.code()), (1, "worktree_conflict"));
    assert!(!f.root().join("elsewhere").exists());
}

#[test]
fn test_unknown_agent_and_bad_role_are_usage_errors() {
    let f = Fixture::new("sp-usage");
    let fake = FakeRex::new();
    up(&f, &fake);
    assert_eq!(spawn(&f, &fake, "dev", "vim", &[]).code, 2);
    assert_eq!(spawn(&f, &fake, "Dev", "claude", &[]).code, 2);
}

// ---- The judge's tier (DiagnoseTest) and the advisers (AdvisoryRoleTest)

fn with_dev(name: &str) -> (Fixture, Rc<FakeRex>, String) {
    let f = Fixture::new(name);
    let fake = FakeRex::new();
    let tip = s(&f.spawned(&fake, "dev", &[]).out, &["commit"]).to_string();
    (f, fake, tip)
}

#[test]
fn test_a_judge_below_the_effort_floor_or_without_an_effort_is_refused_before_anything_starts() {
    let (f, fake, tip) = with_dev("judge-floor");
    for (agent, effort) in [
        ("codex", None),
        ("codex", Some("medium")),
        ("codex", Some("minimal")),
        ("claude", Some("low")),
        ("claude", Some("turbo")),
        ("grok", Some("medium")),
    ] {
        let mut extra = vec!["--ref", tip.as_str(), "--read-only"];
        if let Some(effort) = effort {
            extra.extend(["--effort", effort]);
        }
        let ran = spawn(&f, &fake, "judge", agent, &extra);
        assert_eq!(
            (ran.code, ran.code()),
            (2, "usage_error"),
            "{agent} {effort:?}"
        );
    }
    assert!(
        !keys(at(&f.state(), &["workers"]))
            .iter()
            .any(|w| w.starts_with("judge"))
    );
}

#[test]
fn test_a_judge_at_or_above_the_floor_starts_and_the_launch_argv_proves_the_pair() {
    for effort in ["high", "xhigh"] {
        let (f, fake, tip) = with_dev("judge-at-floor");
        let ran = spawn(
            &f,
            &fake,
            "judge",
            "codex",
            &[
                "--model",
                "gpt-x",
                "--effort",
                effort,
                "--ref",
                &tip,
                "--read-only",
            ],
        );
        let flag = format!("model_reasoning_effort={effort}");
        assert_eq!(
            strs(ran.out(&["launch"])),
            [
                "codex",
                "-m",
                "gpt-x",
                "-c",
                flag.as_str(),
                "--dangerously-bypass-approvals-and-sandbox"
            ]
        );
    }
}

#[test]
fn test_a_reconnecting_spawn_returns_the_launch_argv_and_refuses_another_tier() {
    let (f, fake, tip) = with_dev("judge-reconnect");
    let argv = [
        "--model",
        "gpt-x",
        "--effort",
        "high",
        "--ref",
        &tip,
        "--read-only",
    ];
    let first = spawn(&f, &fake, "judge", "codex", &argv).out;
    let again = spawn(&f, &fake, "judge", "codex", &argv).out;
    assert_eq!(
        (
            at(&again, &["reused"]),
            at(&again, &["launch"]),
            at(&again, &["block"])
        ),
        (
            &Value::from(true),
            at(&first, &["launch"]),
            at(&first, &["block"])
        )
    );
    let ran = spawn(
        &f,
        &fake,
        "judge",
        "codex",
        &[
            "--model",
            "gpt-x",
            "--effort",
            "xhigh",
            "--ref",
            &tip,
            "--read-only",
        ],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
}

#[test]
fn test_a_held_judge_started_below_the_floor_is_not_reconnected_to() {
    let (f, fake, tip) = with_dev("judge-held-low");
    spawn(
        &f,
        &fake,
        "judge",
        "codex",
        &["--effort", "high", "--ref", &tip, "--read-only"],
    );
    f.edit_state(|r| set(r, &["workers", "judge", "effort"], Value::str("low")));
    let ran = spawn(
        &f,
        &fake,
        "judge",
        "codex",
        &["--effort", "high", "--ref", &tip, "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
}

#[test]
fn test_the_effort_floor_binds_every_judge_role_and_no_other_role() {
    let (f, fake, tip) = with_dev("judge-roles");
    assert_eq!(
        spawn(
            &f,
            &fake,
            "judge-2",
            "codex",
            &["--ref", &tip, "--read-only"]
        )
        .code(),
        "usage_error"
    );
    let ran = spawn(
        &f,
        &fake,
        "spec-investigator",
        "codex",
        &["--ref", &tip, "--read-only"],
    );
    assert_eq!(
        strs(ran.out(&["launch"])),
        ["codex", "--dangerously-bypass-approvals-and-sandbox"]
    );
}

#[test]
fn test_a_judge_must_be_another_agent_kind_than_the_developer() {
    let (f, fake, tip) = with_dev("judge-indep");
    let ran = spawn(
        &f,
        &fake,
        "judge",
        "claude",
        &["--ref", &tip, "--read-only", "--effort", "high"],
    );
    assert_eq!((ran.code, ran.code()), (1, "not_independent"));
}

fn others(f: &Fixture) -> Vec<String> {
    keys(at(&f.state(), &["workers"]))
        .into_iter()
        .filter(|w| w != "dev")
        .collect()
}

#[test]
fn test_a_designer_and_an_architect_must_be_read_only() {
    let (f, fake, _) = with_dev("adv-read-only");
    for role in ["design", "design-2", "architect", "architect-2"] {
        let ran = spawn(
            &f,
            &fake,
            role,
            "codex",
            &["--model", "gpt-x", "--effort", "high"],
        );
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{role}");
    }
    assert!(others(&f).is_empty());
}

#[test]
fn test_a_designer_starts_at_the_base_before_any_code_exists() {
    let (f, fake, _) = with_dev("adv-designer");
    let base = s(&f.state(), &["base"]).to_string();
    let ran = spawn(
        &f,
        &fake,
        "design",
        "codex",
        &["--ref", &base, "--read-only"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    assert_eq!(
        strs(ran.out(&["launch"])),
        ["codex", "--dangerously-bypass-approvals-and-sandbox"]
    );
    assert_eq!(ran.out(&["branch"]), &Value::Null);
}

#[test]
fn test_an_architect_without_a_model_or_below_the_floor_is_refused_before_anything_starts() {
    let (f, fake, _) = with_dev("adv-arch-floor");
    let base = s(&f.state(), &["base"]).to_string();
    let extras: [&[&str]; 5] = [
        &[],
        &["--effort", "high"],
        &["--model", "gpt-x"],
        &["--model", "gpt-x", "--effort", "medium"],
        &["--model", "gpt-x", "--effort", "turbo"],
    ];
    for extra in extras {
        let mut argv = vec!["--ref", base.as_str(), "--read-only"];
        argv.extend_from_slice(extra);
        let ran = spawn(&f, &fake, "architect", "codex", &argv);
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{extra:?}");
    }
    assert!(others(&f).is_empty());
}

#[test]
fn test_an_architect_on_a_named_model_at_the_floor_starts_and_the_launch_argv_proves_the_pair() {
    for effort in ["high", "xhigh"] {
        let (f, fake, _) = with_dev("adv-arch");
        let base = s(&f.state(), &["base"]).to_string();
        let ran = spawn(
            &f,
            &fake,
            "architect-2",
            "codex",
            &[
                "--ref",
                &base,
                "--read-only",
                "--model",
                "gpt-x",
                "--effort",
                effort,
            ],
        );
        assert_eq!(ran.code, 0, "{:?}", ran.err);
        let flag = format!("model_reasoning_effort={effort}");
        assert_eq!(
            strs(ran.out(&["launch"])),
            [
                "codex",
                "-m",
                "gpt-x",
                "-c",
                flag.as_str(),
                "--dangerously-bypass-approvals-and-sandbox"
            ]
        );
    }
}

#[test]
fn test_a_reconnecting_architect_spawn_returns_the_held_worker_and_refuses_another_tier() {
    let (f, fake, _) = with_dev("adv-arch-reconnect");
    let base = s(&f.state(), &["base"]).to_string();
    let argv = [
        "--ref",
        base.as_str(),
        "--read-only",
        "--model",
        "gpt-x",
        "--effort",
        "high",
    ];
    let first = spawn(&f, &fake, "architect", "codex", &argv).out;
    let again = spawn(&f, &fake, "architect", "codex", &argv).out;
    assert_eq!(
        (
            at(&again, &["reused"]),
            at(&again, &["block"]),
            at(&again, &["launch"])
        ),
        (
            &Value::from(true),
            at(&first, &["block"]),
            at(&first, &["launch"])
        )
    );
    let ran = spawn(
        &f,
        &fake,
        "architect",
        "codex",
        &[
            "--ref",
            &base,
            "--read-only",
            "--model",
            "gpt-x",
            "--effort",
            "xhigh",
        ],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
}

#[test]
fn test_an_adviser_role_never_reconnects_to_a_legacy_writer_held_under_its_name() {
    let cases: [(&str, &[&str]); 2] = [
        ("design", &[]),
        ("architect", &["--model", "gpt-x", "--effort", "high"]),
    ];
    for (role, extra) in cases {
        let (f, fake, _) = with_dev("adv-legacy");
        let base = s(&f.state(), &["base"]).to_string();
        let mut argv = vec!["--ref", base.as_str(), "--read-only"];
        argv.extend_from_slice(extra);
        assert_eq!(spawn(&f, &fake, role, "codex", &argv).code, 0);
        let branch = format!("team/t1-{role}");
        f.edit_state(|r| set(r, &["workers", role, "branch"], Value::str(branch.as_str())));
        let ran = spawn(&f, &fake, role, "codex", &argv);
        assert_eq!((ran.code, ran.code()), (1, "role_taken"), "{role}");
        assert!(
            ran.message().contains(&format!("as `{role}-2`")),
            "{}",
            ran.message()
        );
        assert_eq!(s(&f.state(), &["workers", role, "branch"]), branch);
    }
}

#[test]
fn test_the_legacy_writer_refusal_names_the_next_unused_numbered_role() {
    let (f, fake, _) = with_dev("adv-legacy-next");
    let base = s(&f.state(), &["base"]).to_string();
    assert_eq!(
        spawn(
            &f,
            &fake,
            "design-2",
            "codex",
            &["--ref", &base, "--read-only"]
        )
        .code,
        0
    );
    f.edit_state(|r| {
        set(
            r,
            &["workers", "design-2", "branch"],
            Value::str("team/t1-design-2"),
        )
    });
    let ran = spawn(
        &f,
        &fake,
        "design-2",
        "codex",
        &["--ref", &base, "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (1, "role_taken"));
    assert!(ran.message().contains("as `design-3`"));
}

#[test]
fn test_no_other_role_takes_the_architect_floor() {
    let (f, fake, _) = with_dev("adv-other");
    let base = s(&f.state(), &["base"]).to_string();
    assert_eq!(
        spawn(
            &f,
            &fake,
            "architecture-notes",
            "codex",
            &["--ref", &base, "--read-only"]
        )
        .code,
        0
    );
    assert_eq!(
        spawn(
            &f,
            &fake,
            "designer",
            "codex",
            &["--ref", &base, "--read-only"]
        )
        .code,
        0
    );
}

#[test]
fn test_the_next_pair_skips_roles_a_worker_still_holds() {
    let (f, fake, tip) = with_dev("next-pair");
    let block = s(
        &spawn(
            &f,
            &fake,
            "judge-1",
            "codex",
            &["--ref", &tip, "--read-only", "--effort", "high"],
        )
        .out,
        &["block"],
    )
    .to_string();
    fake.set_status(&block, status("done", BEFORE));
    let brief = f.brief.display().to_string();
    let sent = f
        .cli(
            &fake,
            &[
                "assign", "--task", "t1", "--role", "judge-1", "--brief", &brief,
            ],
        )
        .out;
    std::fs::write(
        s(&sent, &["report"]),
        format!("task-nonce: {}\n\nx\n", s(&sent, &["nonce"])),
    )
    .expect("report");
    fake.queue(event(&block, &status("done", AFTER)));
    assert_eq!(
        f.cli(
            &fake,
            &[
                "wait",
                "--task",
                "t1",
                "--role",
                "judge-1",
                "--timeout",
                "5"
            ]
        )
        .out(&["delivered"]),
        &Value::from(true)
    );
    let next = f.cli(&fake, &["status", "--task", "t1"]).out;
    assert_eq!(
        at(&next, &["next_diagnosis"]),
        &j(r#"{"investigator": "spec-investigator-2", "judge": "judge-2"}"#)
    );
}

#[test]
fn test_status_lists_the_recorded_diagnoses() {
    // Ported with the diagnosis written into the record: `diagnose` belongs to the gate port.
    let (f, fake, tip) = with_dev("status-diagnoses");
    assert_eq!(
        at(
            &f.cli(&fake, &["status", "--task", "t1"]).out,
            &["next_diagnosis"]
        ),
        &j(r#"{"investigator": "spec-investigator-1", "judge": "judge-1"}"#)
    );
    f.edit_state(|r| {
        set(
            r,
            &["diagnoses"],
            j(&format!(
                r#"[{{"judge": "judge", "nonce": "n1", "remedy": "restructure", "candidate": "{tip}", "assessment": "/a", "report": "/r",
                     "report_sha256": "{}", "recorded_at": "2026-11-07T12:00:00+00:00", "bound": 3}}]"#,
                "0".repeat(64)
            )),
        )
    });
    let out = f.cli(&fake, &["status", "--task", "t1"]).out;
    assert_eq!(
        at(&out, &["diagnoses"]),
        &j(&format!(
            r#"[{{"judge": "judge", "remedy": "restructure", "bound": 3, "candidate": "{tip}"}}]"#
        ))
    );
    assert_eq!(
        at(&out, &["next_diagnosis"]),
        &j(r#"{"investigator": "spec-investigator-2", "judge": "judge-2"}"#)
    );
    assert_eq!(
        at(&out, &["workers", "dev", "fix_allowance"]),
        &Value::int(5)
    );
}

#[test]
fn a_refused_paste_keeps_no_dispatch_and_names_the_failure() {
    let f = Fixture::new("assign-refused");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    fake.with(|s| s.fail_paste = Fail::Refuse);
    let brief = f.brief.display().to_string();
    let ran = f.cli(
        &fake,
        &["assign", "--task", "t1", "--role", "dev", "--brief", &brief],
    );
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert_eq!(dispatch_count(&f, "dev"), 0);
}

#[test]
fn pi_refuses_every_provider_but_a_local_one_before_anything_starts() {
    // The operator's rule: subscription only, so pi runs only on a local model server.
    assert_eq!(
        PI_LOCAL_PROVIDERS,
        [
            "ollama", "omlx", "rec", "splash", "unsloth", "mtplx", "inferd"
        ]
    );
    for model in [
        "anthropic/claude-haiku-4-5",
        "openai/gpt-5",
        "amazon-bedrock/anthropic.claude",
        "google-vertex/gemini-2.5-pro",
        "openrouter/qwen/qwen3",
        "nebius/qwen3",
        "OLLAMA/qwen3",
        "ollamax/qwen3",
        "ollama.example.com/qwen3",
    ] {
        let f = Fixture::new("sp-pi-hosted");
        let fake = FakeRex::new();
        let ran = pi_spawn(&f, &fake, model, &[]);
        assert_eq!((ran.code, ran.code()), (2, "usage_error"), "{model}");
        assert!(ran.message().contains("only on a local model"), "{model}");
        assert!(fake.launched().is_empty(), "{model}: a tab started");
        assert!(keys(at(&f.state(), &["workers"])).is_empty(), "{model}");
        assert!(
            !worktree(&f, "dev").exists(),
            "{model}: a worktree was made"
        );
    }
}

#[test]
fn pi_starts_on_each_local_provider() {
    for provider in PI_LOCAL_PROVIDERS {
        let f = Fixture::new("sp-pi-local");
        let fake = FakeRex::new();
        footer(&fake, "Flint │ t1-dev");
        let model = format!("{provider}/flint");
        let ran = pi_spawn(&f, &fake, &model, &[]);
        assert_eq!(ran.code, 0, "{model}: {:?}", ran.err);
        assert_eq!(fake.launched().len(), 1, "{model}");
    }
}

#[test]
fn test_a_repeated_spawn_cannot_move_a_worker_to_another_commit_or_kind() {
    let f = Fixture::new("sp-reconnect-ref");
    let fake = FakeRex::new();
    f.spawned(&fake, "dev", &[]);
    let tip = head(&f.repo);
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", &tip, "--read-only"],
    );
    assert_eq!(ran.code, 0, "{:?}", ran.err);
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", &tip, "--read-only"],
    );
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(true)));
    // Another commit would leave the reviewer on the old tree under the new SHA.
    let other = "0123456789abcdef0123456789abcdef01234567";
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", other, "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
    assert!(
        ran.message().contains("checked out at"),
        "{}",
        ran.message()
    );
    // A branch ref is resolved to the commit it names now: after the branch moves, the reviewer is refused.
    git(&f.repo, &["branch", "cand", &tip]);
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", "cand", "--read-only"],
    );
    assert_eq!((ran.code, ran.out(&["reused"])), (0, &Value::from(true)));
    std::fs::write(f.repo.join("later.txt"), "later\n").expect("write");
    git(&f.repo, &["add", "later.txt"]);
    git(&f.repo, &["commit", "-q", "-m", "later"]);
    git(&f.repo, &["branch", "-f", "cand", "HEAD"]);
    let ran = spawn(
        &f,
        &fake,
        "review",
        "codex",
        &["--ref", "cand", "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
    // A read-only request does not adopt a writer, and a writer request does not adopt a reviewer.
    let ran = spawn(
        &f,
        &fake,
        "dev",
        "claude",
        &["--model", "haiku", "--read-only"],
    );
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
    let ran = spawn(&f, &fake, "review", "codex", &[]);
    assert_eq!((ran.code, ran.code()), (1, "tier_mismatch"));
}

#[test]
fn test_copilot_assign_whose_retried_enter_fails_unreadably_is_delivery_unconfirmed() {
    let f = Fixture::new("sp-copilot-enter-io");
    let fake = FakeRex::new();
    assert_eq!(up(&f, &fake).code, 0);
    assert_eq!(spawn(&f, &fake, "dev", "copilot", &[]).code, 0);
    // The first Enter lands, the worker never reacts, and the retried Enter fails with an OSError.
    fake.on_keys(FIRST_BLOCK, |fake, _| fake.with(|s| s.fail_keys = Fail::Io));
    let brief = f.home().join("brief.md");
    std::fs::write(&brief, "do it").expect("brief");
    f.shorten(|t| t.submit_confirm_sec = 0.0);
    let ran = f.cli(
        &fake,
        &[
            "assign",
            "--task",
            "t1",
            "--role",
            "dev",
            "--brief",
            &brief.display().to_string(),
        ],
    );
    assert_eq!(
        (ran.code, ran.code()),
        (1, "delivery_unconfirmed"),
        "{:?}",
        ran.err
    );
    let kinds: Vec<String> = at(&f.state(), &["attention"])
        .as_array()
        .map(|a| a.iter().map(|e| s(e, &["kind"]).to_string()).collect())
        .unwrap_or_default();
    assert_eq!(kinds, ["delivery_unconfirmed"]);
    assert_eq!(dispatch_count(&f, "dev"), 1);
}

#[test]
fn test_a_close_that_fails_unreadably_keeps_the_model_cause_and_still_removes_the_worker() {
    let f = Fixture::new("sp-pi-close-io");
    let fake = FakeRex::new();
    fake.with(|s| s.close_io = true);
    no_model_wait(&f);
    let ran = pi_spawn(&f, &fake, "rec/flint", &[]);
    assert_eq!(
        (ran.code, ran.code()),
        (1, "model_mismatch"),
        "{:?}",
        ran.err
    );
    assert!(
        ran.message().contains("cleanup also failed"),
        "{}",
        ran.message()
    );
    assert!(
        ran.message().contains("Input/output error"),
        "{}",
        ran.message()
    );
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    assert!(!worktree(&f, "dev").exists());
}

/// A launch whose outcome is unknown: the tab may be running in the worktree.
fn unknown_launch(
    name: &str,
    failure: impl FnOnce(&mut fake_rex::State),
) -> (Fixture, Rc<FakeRex>, fake_rex::Ran) {
    let f = Fixture::new(name);
    let fake = FakeRex::new();
    up(&f, &fake);
    fake.with(failure);
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    (f, fake, ran)
}

#[test]
fn test_a_launch_with_no_answer_keeps_the_worktree_and_names_the_tab() {
    let (f, fake, ran) = unknown_launch("sp-launch-silent", |s| s.run_timeout = true);
    assert_eq!((ran.code, ran.code()), (1, "rex_failed"));
    assert!(
        ran.message().contains("did not answer within 30s"),
        "{}",
        ran.message()
    );
    assert!(
        ran.message().contains("tab t1-dev may be running"),
        "{}",
        ran.message()
    );
    assert!(worktree(&f, "dev").exists());
    assert!(git_out(&f.repo, &["branch", "--list", "team/t1-dev"]).contains("team/t1-dev"));
    assert!(keys(at(&f.state(), &["workers"])).is_empty());
    // Spawning again, as the message says, seats the worker on the kept worktree.
    fake.with(|s| s.run_timeout = false);
    let again = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!(again.code, 0, "{:?}", again.err);
    assert_eq!(
        s(&again.out, &["worktree"]),
        worktree(&f, "dev").display().to_string()
    );
}

#[test]
fn test_a_launch_answered_unreadably_keeps_the_worktree_and_names_the_tab() {
    for answer in ["not json", "{}"] {
        let (f, _, ran) = unknown_launch("sp-launch-garbled", |s| {
            s.run_answer = Some(answer.to_string());
        });
        assert_eq!((ran.code, ran.code()), (1, "rex_failed"), "{answer}");
        assert!(
            ran.message().contains("tab t1-dev may be running"),
            "{answer}: {}",
            ran.message()
        );
        assert!(worktree(&f, "dev").exists(), "{answer}");
    }
}

#[test]
fn test_a_record_that_cannot_be_saved_after_the_launch_closes_the_tab() {
    for close_fails in [false, true] {
        let f = Rc::new(Fixture::new("sp-launch-unsaved"));
        let fake = FakeRex::new();
        up(&f, &fake);
        let path = f.scratch.record_path("t1");
        // The record turns unreadable while the tab starts.
        fake.on_launch(move |_, _| std::fs::write(&path, "{").expect("corrupt"));
        fake.with(|s| s.fail_close = close_fails);
        let ran = spawn(&f, &fake, "dev", "claude", &[]);
        assert_eq!(
            (ran.code, ran.code()),
            (1, "state_corrupt"),
            "{close_fails}"
        );
        let closes = fake
            .state
            .borrow()
            .calls
            .iter()
            .filter(|c| c[1] == "block")
            .count();
        assert_eq!(closes, 1, "{close_fails}");
        if close_fails {
            assert!(
                ran.message().contains("tab t1-dev may be running"),
                "{}",
                ran.message()
            );
            assert!(worktree(&f, "dev").exists());
        } else {
            assert_eq!(fake.closed(), [FIRST_BLOCK]);
            assert!(!worktree(&f, "dev").exists());
        }
    }
}

thread_local! {
    /// The record the `directory_sync` seam acts on, and the bytes it writes back there.
    static SEAT: std::cell::RefCell<Option<(PathBuf, String)>> = const { std::cell::RefCell::new(None) };
}

/// A save fails after its rename, then the record is put back without this worker.
fn seat_rolled_back(_: &std::fs::File) -> std::io::Result<()> {
    SEAT.with_borrow(|seat| {
        let (path, before) = seat.as_ref().expect("the seat under test");
        std::fs::write(path, before).expect("roll the record back");
    });
    Err(std::io::Error::from_raw_os_error(libc::EIO))
}

/// A save fails after its rename, and the record can no longer be read back.
fn seat_unreadable(_: &std::fs::File) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    SEAT.with_borrow(|seat| {
        let (path, _) = seat.as_ref().expect("the seat under test");
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o000)).expect("chmod");
    });
    Err(std::io::Error::from_raw_os_error(libc::EIO))
}

/// A failed seat save whose record, read back, proves this worker absent closes the tab and removes the worktree.
#[test]
fn test_a_seat_save_that_failed_with_the_worker_absent_closes_the_tab_and_worktree() {
    let f = Fixture::new("sp-seat-absent");
    let fake = FakeRex::new();
    up(&f, &fake);
    let path = f.scratch.record_path("t1");
    let before = std::fs::read_to_string(&path).expect("record");
    SEAT.with_borrow_mut(|seat| *seat = Some((path, before)));
    f.directory_sync.set(Some(seat_rolled_back));
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    SEAT.with_borrow_mut(|seat| *seat = None);
    assert_eq!((ran.code, ran.code()), (1, "io_failed"), "{:?}", ran.err);
    assert!(at(&f.state(), &["workers", "dev"]).is_null());
    assert_eq!(fake.closed(), [FIRST_BLOCK]);
    assert!(!worktree(&f, "dev").exists());
}

/// A failed seat save whose record cannot be read back leaves it unknown whether the
/// record names this worker: the tab and the worktree stay, and the error names both.
#[test]
fn test_a_seat_save_that_failed_with_the_record_unreadable_keeps_the_tab_and_worktree() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new("sp-seat-unreadable");
    let fake = FakeRex::new();
    up(&f, &fake);
    let path = f.scratch.record_path("t1");
    SEAT.with_borrow_mut(|seat| *seat = Some((path.clone(), String::new())));
    f.directory_sync.set(Some(seat_unreadable));
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    SEAT.with_borrow_mut(|seat| *seat = None);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod back");
    assert_eq!((ran.code, ran.code()), (1, "io_failed"), "{:?}", ran.err);
    let message = ran.message();
    let kept = worktree(&f, "dev");
    for piece in [
        "tab t1-dev",
        &kept.display().to_string(),
        "`team down --task t1 --role dev`",
    ] {
        assert!(message.contains(piece), "{piece}: {message}");
    }
    assert!(fake.closed().is_empty());
    assert!(kept.exists());
}

#[test]
fn test_a_seat_saved_but_not_flushed_keeps_the_tab_and_worktree_the_record_names() {
    let f = Fixture::new("sp-seat-unflushed");
    let fake = FakeRex::new();
    up(&f, &fake);
    // The rename lands, the directory flush fails: the record already names the worker.
    f.directory_sync
        .set(Some(|_| Err(std::io::Error::from_raw_os_error(libc::EIO))));
    let ran = spawn(&f, &fake, "dev", "claude", &[]);
    assert_eq!((ran.code, ran.code()), (1, "io_failed"), "{:?}", ran.err);
    assert!(
        ran.message().contains("the record names this worker"),
        "{}",
        ran.message()
    );
    assert_eq!(s(&f.state(), &["workers", "dev", "block"]), FIRST_BLOCK);
    assert!(fake.closed().is_empty());
    assert!(worktree(&f, "dev").exists());
}
