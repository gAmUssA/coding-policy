//! `team authority`: namespace ownership of the repository the round pushes
//! to. `gh` is a fake script at the process boundary answering from a table
//! of argument strings. Ported from test_team.py AuthorityTest.

mod gate_support;
mod support;

use gate_support::{Round, git, quote, s, script};
use rexlead::json::{self, Value};
use std::ffi::OsString;
use std::fs;
use support::{at, code, j, message};

/// One `gh` answer: exit code, stdout, stderr.
type Answer = (i32, String, String);

struct Answers(Vec<(String, Answer)>);

impl Answers {
    fn new(viewer: &Value, owner: &Value, owner_type: &str, perms: &Value) -> Answers {
        let repo = j(&format!(
            r#"{{"owner": {{"login": {}, "type": "{owner_type}"}}, "permissions": {}}}"#,
            json::dumps(owner),
            json::dumps(perms)
        ));
        Answers(vec![
            (
                "auth status --hostname github.com".into(),
                (0, String::new(), String::new()),
            ),
            (
                "api --hostname github.com user".into(),
                (
                    0,
                    json::dumps(&j(&format!(r#"{{"login": {}}}"#, json::dumps(viewer)))),
                    String::new(),
                ),
            ),
            (
                "api --hostname github.com repos/gAmUssA/coding-policy".into(),
                (0, json::dumps(&repo), String::new()),
            ),
        ])
    }

    /// test_team.py AuthorityTest.answers.
    fn of(viewer: &str, owner: &str, owner_type: &str, perms: &str) -> Answers {
        Answers::new(
            &Value::str(viewer),
            &Value::str(owner),
            owner_type,
            &j(perms),
        )
    }

    fn default() -> Answers {
        Answers::of("gAmUssA", "gAmUssA", "User", "null")
    }

    fn set(mut self, args: &str, answer: Answer) -> Answers {
        self.0.retain(|(a, _)| a != args);
        self.0.push((args.to_string(), answer));
        self
    }

    fn membership(self, owner: &str, viewer: &str, answer: Answer) -> Answers {
        self.set(
            &format!("api --hostname github.com orgs/{owner}/memberships/{viewer}"),
            answer,
        )
    }

    fn arms(&self) -> String {
        self.0
            .iter()
            .map(|(args, (exit, out, err))| {
                format!(
                    "{}) printf '%s' {}; printf '%s' {} >&2; exit {exit};;\n",
                    quote(args),
                    quote(out),
                    quote(err)
                )
            })
            .collect()
    }
}

fn ok(body: &str) -> Answer {
    (0, body.to_string(), String::new())
}

fn fail(exit: i32, err: &str) -> Answer {
    (exit, String::new(), err.to_string())
}

/// test_team.py AuthorityTest.gh: the fake gh, and `origin` set to `remote`.
fn round_with(name: &str, answers: &Answers, remote: Option<&str>) -> Round {
    let round = Round::new(name);
    round.fake_gh(&answers.arms());
    if let Some(remote) = remote {
        git(&round.repo, &["remote", "add", "origin", remote]);
    }
    round
}

const ORIGIN: &str = "https://github.com/gAmUssA/coding-policy.git";

fn verdict(name: &str, answers: &Answers) -> (u8, Value, Value, String) {
    round_with(name, answers, Some(ORIGIN)).cli(&["authority", "--task", "t1"])
}

/// test_team.py AuthorityTest.test_the_operator_owning_the_namespace_is_authorized_whatever_the_case
#[test]
fn test_the_operator_owning_the_namespace_is_authorized_whatever_the_case() {
    let (exit, out, _, _) = verdict(
        "owner",
        &Answers::of("gamussa", "gAmUssA", "User", r#"{"admin": true}"#),
    );
    assert_eq!(
        (
            exit,
            at(&out, &["namespace_owner"]),
            at(&out, &["authorized"]),
            s(&out, &["repo"]),
            s(&out, &["viewer_permission"])
        ),
        (
            0,
            &Value::Bool(true),
            &Value::Bool(true),
            "gAmUssA/coding-policy",
            "admin"
        )
    );
    assert_eq!(
        (
            s(&out, &["viewer_login"]),
            s(&out, &["owner_login"]),
            s(&out, &["owner_type"])
        ),
        ("gamussa", "gAmUssA", "User")
    );
}

/// test_team.py AuthorityTest.test_a_collaborator_with_write_access_is_reported_but_not_authorized
#[test]
fn test_a_collaborator_with_write_access_is_reported_but_not_authorized() {
    let answers = Answers::of("octo", "someone", "User", r#"{"push": true, "pull": true}"#);
    let (exit, out, _, _) = verdict("collaborator", &answers);
    assert_eq!(
        (
            exit,
            at(&out, &["authorized"]),
            s(&out, &["viewer_permission"])
        ),
        (0, &Value::Bool(false), "write")
    );
}

fn org(perms: &str, membership: Answer) -> Answers {
    Answers::of("octo", "gAmUssA", "Organization", perms).membership("gAmUssA", "octo", membership)
}

/// test_team.py AuthorityTest.test_an_org_admin_owns_the_org_namespace
#[test]
fn test_an_org_admin_owns_the_org_namespace() {
    let (exit, out, _, _) = verdict(
        "org-admin",
        &org(
            r#"{"push": true}"#,
            ok(r#"{"role": "admin", "state": "active"}"#),
        ),
    );
    assert_eq!(
        (exit, at(&out, &["authorized"]), s(&out, &["owner_type"])),
        (0, &Value::Bool(true), "Organization")
    );
}

/// test_team.py AuthorityTest.test_a_pending_admin_invitation_is_not_ownership
#[test]
fn test_a_pending_admin_invitation_is_not_ownership() {
    let out = verdict(
        "pending",
        &org(
            r#"{"pull": true}"#,
            ok(r#"{"role": "admin", "state": "pending"}"#),
        ),
    )
    .1;
    assert_eq!(at(&out, &["authorized"]), &Value::Bool(false));
}

/// test_team.py AuthorityTest.test_an_org_member_who_is_not_an_admin_is_not_authorized
#[test]
fn test_an_org_member_who_is_not_an_admin_is_not_authorized() {
    let out = verdict(
        "member",
        &org(
            r#"{"push": true}"#,
            ok(r#"{"role": "member", "state": "active"}"#),
        ),
    )
    .1;
    assert_eq!(at(&out, &["authorized"]), &Value::Bool(false));
}

/// test_team.py AuthorityTest.test_a_404_from_the_membership_lookup_is_a_non_member_not_a_failure
#[test]
fn test_a_404_from_the_membership_lookup_is_a_non_member_not_a_failure() {
    let (exit, out, _, _) = verdict(
        "org-404",
        &org(r#"{"pull": true}"#, fail(1, "gh: Not Found (HTTP 404)")),
    );
    assert_eq!((exit, at(&out, &["authorized"])), (0, &Value::Bool(false)));
}

/// test_team.py AuthorityTest.test_any_other_membership_failure_is_no_verdict
#[test]
fn test_any_other_membership_failure_is_no_verdict() {
    let (exit, out, err, _) = verdict(
        "org-502",
        &org(r#"{"pull": true}"#, fail(1, "gh: HTTP 502")),
    );
    assert_eq!(
        (exit, out, code(&err)),
        (1, Value::Null, "authority_failed")
    );
}

/// test_team.py AuthorityTest.test_an_api_failure_is_no_verdict_never_not_owned
#[test]
fn test_an_api_failure_is_no_verdict_never_not_owned() {
    let answers = Answers::default().set("api --hostname github.com user", fail(1, "gh: HTTP 500"));
    let (exit, out, err, _) = verdict("api-500", &answers);
    assert_eq!(
        (exit, out, code(&err)),
        (1, Value::Null, "authority_failed")
    );
}

/// test_team.py AuthorityTest.test_a_session_that_is_not_logged_in_says_how_to_log_in
#[test]
fn test_a_session_that_is_not_logged_in_says_how_to_log_in() {
    let answers = Answers::default().set(
        "auth status --hostname github.com",
        fail(1, "You are not logged into any GitHub hosts"),
    );
    let err = verdict("logged-out", &answers).2;
    assert_eq!(code(&err), "authority_failed");
    assert!(message(&err).contains("gh auth login"));
}

/// test_team.py AuthorityTest.test_equal_empty_or_malformed_logins_are_never_ownership
#[test]
fn test_equal_empty_or_malformed_logins_are_never_ownership() {
    for login in [
        Value::str(""),
        Value::str(" "),
        Value::str("a/b"),
        Value::Null,
        Value::int(7),
    ] {
        let answers = Answers::new(&login, &login, "User", &Value::Null);
        let (exit, out, err, _) = verdict("logins", &answers);
        assert_eq!(
            (exit, out, code(&err)),
            (1, Value::Null, "authority_failed"),
            "{login:?}"
        );
    }
}

/// test_team.py AuthorityTest.test_two_push_urls_naming_different_repos_have_no_single_verdict
#[test]
fn test_two_push_urls_naming_different_repos_have_no_single_verdict() {
    let round = round_with("two-pushes", &Answers::default(), Some(ORIGIN));
    git(
        &round.repo,
        &["remote", "set-url", "--push", "origin", ORIGIN],
    );
    git(
        &round.repo,
        &[
            "remote",
            "set-url",
            "--add",
            "--push",
            "origin",
            "https://github.com/other/repo.git",
        ],
    );
    let (exit, _, err, _) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "authority_failed"));
    assert!(message(&err).contains("different locations"));
}

/// test_team.py AuthorityTest.test_two_push_urls_naming_the_same_repo_are_one_destination
#[test]
fn test_two_push_urls_naming_the_same_repo_are_one_destination() {
    let round = round_with(
        "same-pushes",
        &Answers::of("gAmUssA", "gAmUssA", "User", r#"{"admin": true}"#),
        Some(ORIGIN),
    );
    git(
        &round.repo,
        &["remote", "set-url", "--push", "origin", ORIGIN],
    );
    git(
        &round.repo,
        &[
            "remote",
            "set-url",
            "--add",
            "--push",
            "origin",
            "git@github.com:gAmUssA/coding-policy.git",
        ],
    );
    assert_eq!(
        at(
            &round.cli(&["authority", "--task", "t1"]).1,
            &["authorized"]
        ),
        &Value::Bool(true)
    );
}

/// test_team.py AuthorityTest.test_an_unknown_owner_type_is_no_verdict
#[test]
fn test_an_unknown_owner_type_is_no_verdict() {
    let answers = Answers::of("octo", "other", "Mannequin", r#"{"pull": true}"#);
    assert_eq!(code(&verdict("mannequin", &answers).2), "authority_failed");
}

/// test_team.py AuthorityTest.test_a_membership_answer_without_a_known_state_and_role_is_no_verdict
#[test]
fn test_a_membership_answer_without_a_known_state_and_role_is_no_verdict() {
    for body in [
        "{}",
        r#"{"role": "admin"}"#,
        r#"{"state": "active"}"#,
        r#"{"state": "active", "role": "owner"}"#,
        "[]",
    ] {
        assert_eq!(
            code(&verdict("membership-shape", &org(r#"{"pull": true}"#, ok(body))).2),
            "authority_failed",
            "{body}"
        );
    }
}

#[test]
fn a_membership_answer_that_is_not_json_is_no_verdict() {
    let err = verdict("membership-text", &org(r#"{"pull": true}"#, ok("<html>"))).2;
    assert_eq!(code(&err), "authority_failed");
    assert!(message(&err).contains("was not JSON"));
}

/// test_team.py AuthorityTest.test_a_gh_that_is_not_executable_is_authority_failed_with_its_own_advice
#[test]
fn test_a_gh_that_is_not_executable_is_authority_failed_with_its_own_advice() {
    let mut round = round_with("plain-gh", &Answers::default(), Some(ORIGIN));
    let plain = round.root().join("plain-gh");
    fs::write(&plain, "not a program\n").expect("plain");
    round
        .extra
        .push(("REX_TEAM_GH_BIN".into(), plain.into_os_string()));
    let (exit, _, err, _) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "authority_failed"));
    assert!(message(&err).contains("executable"));
    assert!(!message(&err).contains("REX_TEAM_HOME"));
}

/// test_team.py AuthorityTest.test_a_missing_gh_binary_says_to_install_it
#[test]
fn test_a_missing_gh_binary_says_to_install_it() {
    let mut round = round_with("no-gh", &Answers::default(), Some(ORIGIN));
    round.extra.push((
        "REX_TEAM_GH_BIN".into(),
        OsString::from(round.root().join("no-such-gh")),
    ));
    let err = round.cli(&["authority", "--task", "t1"]).2;
    assert_eq!(code(&err), "authority_failed");
    assert!(message(&err).contains("install the GitHub CLI"));
}

/// test_team.py AuthorityTest.test_a_repo_with_no_origin_stays_read_only
#[test]
fn test_a_repo_with_no_origin_stays_read_only() {
    let (exit, _, err, _) =
        round_with("no-origin", &Answers::default(), None).cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "no_remote"));
}

/// test_team.py AuthorityTest.test_a_repo_whose_origin_is_not_github_stays_read_only
#[test]
fn test_a_repo_whose_origin_is_not_github_stays_read_only() {
    let round = round_with(
        "gitlab",
        &Answers::default(),
        Some("https://gitlab.com/o/r.git"),
    );
    let (exit, _, err, _) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "no_remote"));
}

/// test_team.py AuthorityTest.test_the_authority_verdict_is_recorded_once
#[test]
fn test_the_authority_verdict_is_recorded_once() {
    let round = round_with(
        "recorded",
        &Answers::of("gamussa", "gAmUssA", "User", r#"{"admin": true}"#),
        Some(ORIGIN),
    );
    for _ in 0..2 {
        assert_eq!(round.cli(&["authority", "--task", "t1"]).0, 0);
    }
    let entries = round.ledger();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        (
            s(&entries[0], &["event"]),
            s(&entries[0], &["repo"]),
            s(&entries[0], &["viewer_login"]),
            s(&entries[0], &["owner_login"]),
            at(&entries[0], &["authorized"])
        ),
        (
            "authority",
            "gAmUssA/coding-policy",
            "gamussa",
            "gAmUssA",
            &Value::Bool(true)
        )
    );
}

/// test_team.py AuthorityTest.test_an_authority_that_reached_no_verdict_records_nothing
#[test]
fn test_an_authority_that_reached_no_verdict_records_nothing() {
    let answers = Answers::default().set("api --hostname github.com user", fail(1, "gh: HTTP 500"));
    let round = round_with("unrecorded", &answers, Some(ORIGIN));
    round.cli(&["authority", "--task", "t1"]);
    assert!(round.ledger().is_empty());
}

/// test_team.py AuthorityTest.test_a_git_failure_other_than_a_missing_remote_keeps_its_own_error
#[test]
fn test_a_git_failure_other_than_a_missing_remote_keeps_its_own_error() {
    let round = round_with("git-broken", &Answers::default(), Some(ORIGIN));
    fs::remove_dir_all(round.repo.join(".git").join("refs")).expect("break the repository");
    let (exit, _, err, _) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "git_failed"));
}

/// test_team.py AuthorityTest.test_no_gh_or_git_diagnostic_is_ever_echoed_into_the_error
#[test]
fn test_no_gh_or_git_diagnostic_is_ever_echoed_into_the_error() {
    let secret = "ghp_SECRET123 https://user:hunter2@github.com";
    let cases = [
        Answers::default().set("auth status --hostname github.com", fail(1, secret)),
        Answers::default().set("api --hostname github.com user", fail(1, secret)),
        org(r#"{"pull": true}"#, fail(1, secret)),
    ];
    for answers in &cases {
        let (_, _, err, stderr) = verdict("secret", answers);
        assert_eq!(code(&err), "authority_failed");
        assert!(
            !stderr.contains("hunter2") && !stderr.contains("ghp_SECRET123"),
            "{stderr}"
        );
    }
}

#[test]
fn a_push_url_carrying_a_token_never_reaches_the_answer() {
    let remote = "https://x-access-token:ghs_TOKEN123@github.com/gAmUssA/coding-policy.git";
    let round = round_with(
        "url-token",
        &Answers::of("gamussa", "gAmUssA", "User", r#"{"admin": true}"#),
        Some(remote),
    );
    let (exit, out, _, stderr) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, s(&out, &["repo"])), (0, "gAmUssA/coding-policy"));
    assert!(!json::dumps(&out).contains("ghs_TOKEN123") && !stderr.contains("ghs_TOKEN123"));
    assert!(!json::dumps(&round.state()).contains("ghs_TOKEN123"));
}

/// test_team.py AuthorityTest.test_a_404_that_is_not_gh_http_status_is_no_verdict
#[test]
fn test_a_404_that_is_not_gh_http_status_is_no_verdict() {
    let err = verdict(
        "proxy-404",
        &org(
            r#"{"pull": true}"#,
            fail(1, "gh: proxy error request id 4041"),
        ),
    )
    .2;
    assert_eq!(code(&err), "authority_failed");
}

/// test_team.py AuthorityTest.test_the_push_url_decides_which_repo_is_checked
#[test]
fn test_the_push_url_decides_which_repo_is_checked() {
    let round = round_with("push-url", &Answers::default(), Some(ORIGIN));
    git(
        &round.repo,
        &[
            "remote",
            "set-url",
            "--push",
            "origin",
            "https://github.com/gAmUssA/fork.git",
        ],
    );
    let err = round.cli(&["authority", "--task", "t1"]).2;
    assert!(
        message(&err).contains("repos/gAmUssA/fork"),
        "{}",
        message(&err)
    );
}

#[test]
fn an_unexpected_gh_call_never_passes() {
    let round = Round::new("unexpected-gh");
    git(&round.repo, &["remote", "add", "origin", ORIGIN]);
    script(
        &round.root().join("fake-gh"),
        "#!/bin/sh\nprintf 'unexpected gh call' >&2\nexit 99\n",
    );
    let (exit, _, err, _) = round.cli(&["authority", "--task", "t1"]);
    assert_eq!((exit, code(&err)), (1, "authority_failed"));
}
