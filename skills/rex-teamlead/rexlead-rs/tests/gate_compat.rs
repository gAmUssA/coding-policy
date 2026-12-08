//! Cross-language compatibility of the gate commands: Python `rexlead`
//! (the live implementation) and the Rust port run the same command on the
//! same round, one after the other from the same saved home, and must
//! answer the same exit code, stdout and stderr and leave the same files.
//! A check's `seconds` is the one field normalised: it is a measured time.
//!
//! Needs Python 3.11+ as tests/compat.rs does: `$REXLEAD_TEST_PYTHON`, else
//! `python3`; a missing or older interpreter fails the suite, never skips it.
//! Rust runs through `examples/driver.rs` (fixed clock, test-only).

mod gate_support;
mod support;

use gate_support::{Round, git, quote, s};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use support::SENT;

/// Runs `team.main` with a fixed clock and the driver's counting nonces.
const PY_CLI: &str = "import sys, datetime as dt, itertools\nfrom rexlead import team\nnow = dt.datetime.fromisoformat(sys.argv[1])\ncount = itertools.count(0xA11CE + 1)\nsys.exit(team.main(sys.argv[2:], now=lambda: now, nonce=lambda: '{:016x}'.format(next(count))))\n";

fn python() -> PathBuf {
    let candidate = std::env::var_os("REXLEAD_TEST_PYTHON")
        .map_or_else(|| PathBuf::from("python3"), PathBuf::from);
    let probe = Command::new(&candidate)
        .args(["-c", "import sys; print(sys.version_info >= (3, 11))"])
        .output();
    match probe {
        Ok(out) if String::from_utf8_lossy(&out.stdout).trim() == "True" => candidate,
        _ => panic!(
            "the gate compatibility suite needs Python 3.11+: set REXLEAD_TEST_PYTHON to one, or run through `uv run --no-project --python '>=3.11'` so python3 is it"
        ),
    }
}

fn driver() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable");
    exe.ancestors()
        .map(|dir| dir.join("examples").join("driver"))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| panic!("examples/driver is not built near {} — run `cargo test` (it builds the examples) first", exe.display()))
}

fn skill_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crate sits in the skill")
        .to_path_buf()
}

/// Every file under `dir` by relative path with its bytes; lock files are left out (each side creates them).
fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(here) = stack.pop() {
        for entry in fs::read_dir(&here).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if !path.extension().is_some_and(|e| e == "lock") {
                let relative = path
                    .strip_prefix(dir)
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

fn copy_tree(from: &Path, to: &Path) {
    if to.exists() {
        fs::remove_dir_all(to).expect("clear");
    }
    fs::create_dir_all(to).expect("dir");
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else {
            fs::copy(&src, &dst).expect("copy");
        }
    }
}

/// `"seconds": <float>` written as `"seconds": 0`.
fn timeless(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("\"seconds\": ") {
        let (head, tail) = rest.split_at(i + "\"seconds\": ".len());
        out.push_str(head);
        out.push('0');
        rest = tail.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
    }
    out.push_str(rest);
    out
}

/// Runs `argv` in Python, then in Rust, each from the home as it is now: the answers and the files must match.
fn same(round: &Round, argv: &[&str]) {
    same_after(round, argv, &|| {});
}

/// [`same`], with `reset` run before each side: for state outside the home, such as a worktree.
fn same_after(round: &Round, argv: &[&str], reset: &dyn Fn()) {
    let home = round.home();
    let saved = round.root().join("saved-home");
    copy_tree(&home, &saved);
    let interpreter = python();
    let run = |python: bool| {
        reset();
        copy_tree(&saved, &home);
        let mut command = if python {
            let mut c = Command::new(&interpreter);
            c.args(["-P", "-c", PY_CLI, SENT])
                .env("PYTHONPATH", skill_dir())
                .env("PYTHONDONTWRITEBYTECODE", "1");
            c
        } else {
            let mut c = Command::new(driver());
            c.args(["cli", SENT]);
            c
        };
        command.args(argv).env("LC_ALL", "C.UTF-8");
        for (k, v) in round.env_pairs() {
            command.env(k, v);
        }
        let out = command.output().expect("run");
        let shown = (
            out.status.code(),
            timeless(&String::from_utf8_lossy(&out.stdout)),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        );
        (shown, files(&home))
    };
    let (python, rust) = (run(true), run(false));
    assert_eq!(python.0, rust.0, "{argv:?}");
    assert_eq!(
        python.1.len(),
        rust.1.len(),
        "{argv:?}: the files left differ"
    );
    for (p, r) in python.1.iter().zip(&rust.1) {
        assert_eq!(p.0, r.0, "{argv:?}");
        assert_eq!(
            String::from_utf8_lossy(&p.1),
            String::from_utf8_lossy(&r.1),
            "{argv:?}: {}",
            p.0
        );
    }
}

#[test]
fn review_gates_answer_as_python_does() {
    let round = Round::new("compat-review");
    let (_, tip) = round.committed();
    round.reader("review", "codex", &tip);
    round.dispatch(
        "review",
        Some(&format!("reviewed: `{tip}`\nverdict: approve\n")),
        SENT,
        false,
    );
    round.reader("test", "grok", &tip);
    round.dispatch(
        "test",
        Some("reviewed: abc\nreviewed: 'q'\nverdict: pass\n"),
        SENT,
        false,
    );
    round.reader("test-2", "grok", &tip);
    round.dispatch(
        "test-2",
        Some(&format!("reviewed: {tip}\nverdict: approve\n")),
        SENT,
        false,
    );
    for argv in [
        vec!["candidate", "--task", "t1", "--role", "dev", "--sha", &tip],
        vec![
            "candidate",
            "--task",
            "t1",
            "--role",
            "dev",
            "--sha",
            "not-a-sha",
        ],
        vec![
            "candidate",
            "--task",
            "t1",
            "--role",
            "review",
            "--sha",
            &tip,
        ],
        vec![
            "candidate",
            "--task",
            "t1",
            "--role",
            "nobody",
            "--sha",
            &tip,
        ],
        vec![
            "verdict",
            "--task",
            "t1",
            "--role",
            "review",
            "--candidate",
            &tip,
        ],
        vec![
            "verdict",
            "--task",
            "t1",
            "--role",
            "test",
            "--candidate",
            &tip,
        ],
        vec![
            "verdict",
            "--task",
            "t1",
            "--role",
            "test-2",
            "--candidate",
            &tip,
        ],
        vec![
            "verdict",
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            &tip,
        ],
        vec!["package", "--task", "t1", "--candidate", &tip],
        vec!["package", "--task", "t1", "--candidate", &round.base],
    ] {
        same(&round, &argv);
    }
}

#[test]
fn check_answers_as_python_does() {
    let round = Round::new("compat-check");
    let (worktree, tip) = round.committed();
    let base = |argv: &[&'static str]| -> Vec<String> {
        let mut all = vec![
            "check",
            "--task",
            "t1",
            "--role",
            "dev",
            "--candidate",
            &tip,
        ]
        .iter()
        .map(|s| (*s).to_string())
        .collect::<Vec<_>>();
        all.extend(argv.iter().map(|s| (*s).to_string()));
        all
    };
    for argv in [
        base(&["--run", "true", "--run", "exit 3"]),
        base(&[
            "--run",
            "exit 1",
            "--run",
            "touch stray.txt",
            "--run",
            "true",
        ]),
        base(&["--run", "kill -TERM $$"]),
        base(&["--run", "true", "--timeout", "0"]),
    ] {
        let args: Vec<&str> = argv.iter().map(String::as_str).collect();
        let stray = worktree.join("stray.txt");
        same_after(&round, &args, &|| {
            if stray.exists() {
                fs::remove_file(&stray).expect("remove the stray file");
            }
        });
    }
    fs::write(worktree.join("dirty.txt"), "x\n").expect("dirty");
    let args = base(&["--run", "true"]);
    same(&round, &args.iter().map(String::as_str).collect::<Vec<_>>());
    fs::remove_file(worktree.join("dirty.txt")).expect("clean");
    git(
        &worktree,
        &["sparse-checkout", "set", "--no-cone", "/lib.py"],
    );
    same(&round, &args.iter().map(String::as_str).collect::<Vec<_>>());
    round.fake_rex(true);
    git(&worktree, &["sparse-checkout", "disable"]);
    same(&round, &args.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn authority_answers_as_python_does() {
    let round = Round::new("compat-authority");
    git(
        &round.repo,
        &[
            "remote",
            "add",
            "origin",
            "https://user:tok@github.com/gAmUssA/coding-policy.git",
        ],
    );
    let arm = |args: &str, exit: i32, out: &str, err: &str| {
        format!(
            "{}) printf '%s' {}; printf '%s' {} >&2; exit {exit};;\n",
            quote(args),
            quote(out),
            quote(err)
        )
    };
    let user = arm("auth status --hostname github.com", 0, "", "");
    let me = arm(
        "api --hostname github.com user",
        0,
        r#"{"login": "octo"}"#,
        "",
    );
    let repo = arm(
        "api --hostname github.com repos/gAmUssA/coding-policy",
        0,
        r#"{"owner": {"login": "gAmUssA", "type": "Organization"}, "permissions": {"push": true}}"#,
        "",
    );
    for membership in [
        arm(
            "api --hostname github.com orgs/gAmUssA/memberships/octo",
            0,
            r#"{"state": "active", "role": "admin"}"#,
            "",
        ),
        arm(
            "api --hostname github.com orgs/gAmUssA/memberships/octo",
            1,
            "",
            "gh: Not Found (HTTP 404)",
        ),
        arm(
            "api --hostname github.com orgs/gAmUssA/memberships/octo",
            1,
            "",
            "gh: HTTP 502 ghp_SECRET",
        ),
        arm(
            "api --hostname github.com orgs/gAmUssA/memberships/octo",
            0,
            "not json",
            "",
        ),
    ] {
        round.fake_gh(&format!("{user}{me}{repo}{membership}"));
        same(&round, &["authority", "--task", "t1"]);
    }
    round.fake_gh(&arm(
        "auth status --hostname github.com",
        1,
        "",
        "not logged in",
    ));
    same(&round, &["authority", "--task", "t1"]);
    git(
        &round.repo,
        &["remote", "set-url", "origin", "https://gitlab.com/o/r.git"],
    );
    same(&round, &["authority", "--task", "t1"]);
}

#[test]
fn notes_answer_as_python_does() {
    let round = Round::new("compat-notes");
    round.writer("dev", "claude");
    round.dispatch("dev", None, SENT, true);
    round.edit(|r| {
        support::set(r, &["attention"], support::j(&format!(
            r#"[{{"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": "{SENT}", "resolved_at": null, "resolution": null}}]"#
        )));
        support::set(r, &["ledger"], support::j(&format!(
            r#"[{{"event": "package", "at": "{SENT}", "candidate": "c", "package": "/p"}}, {{"event": "check", "at": "{SENT}", "role": "dev", "candidate": "c", "verdict": "pass"}}]"#
        )));
    });
    let note = round.note("note.md", "Learned: résumé — the loop.\n  \n".as_bytes());
    let empty = round.note("empty.md", b" \n\t");
    let binary = round.note("binary.md", b"\xff\xfe");
    let missing = round.root().join("missing.md").display().to_string();
    for argv in [
        vec![
            "resolve",
            "--task",
            "t1",
            "--id",
            "a1",
            "--resolution",
            "operator approved",
        ],
        vec!["resolve", "--task", "t1", "--id", "a9", "--resolution", "x"],
        vec![
            "resolve",
            "--task",
            "t1",
            "--id",
            "a1",
            "--resolution",
            "  ",
        ],
        vec!["stow", "--task", "t1", "--note", &note],
        vec!["stow", "--task", "t1", "--note", &empty],
        vec!["stow", "--task", "t1", "--note", &missing],
        vec!["retro", "--task", "t1", "--note", &note],
        vec!["retro", "--task", "t1", "--note", &binary],
        vec!["retro", "--task", "t1", "--note", &missing],
    ] {
        same(&round, &argv);
    }
    round.cli(&[
        "resolve",
        "--task",
        "t1",
        "--id",
        "a1",
        "--resolution",
        "done",
    ]);
    same(
        &round,
        &[
            "resolve",
            "--task",
            "t1",
            "--id",
            "a1",
            "--resolution",
            "again",
        ],
    );
}

#[test]
fn diagnose_answers_as_python_does() {
    let round = Round::new("compat-diagnose");
    round.writer("dev", "claude");
    let tip = round.base.clone();
    for i in 1..=5 {
        round.dispatch(
            "dev",
            None,
            &format!("2026-11-07T12:00:00.00{i}000+00:00"),
            true,
        );
    }
    round.edit(|r| {
        support::set(r, &["attention"], support::j(&format!(
            r#"[{{"id": "a1", "kind": "fix_exhausted", "role": "dev", "detail": "d", "opened_at": "{SENT}", "resolved_at": null, "resolution": null}}]"#
        )));
    });
    round.reader("spec-investigator", "codex", &tip);
    let (_, found) = round.dispatch(
        "spec-investigator",
        Some("assessment\n"),
        "2026-11-07T12:00:01+00:00",
        false,
    );
    let found = found.display().to_string();
    round.reader("judge", "grok", &tip);
    for body in [
        format!("reviewed: {tip}\nremedy: continue\nbound: 2\nassessment: `{found}`\n"),
        format!("reviewed: {tip}\nremedy: stop\nbound: none\nassessment: {found}\n"),
        format!("reviewed: {tip}\nremedy: continue\nbound: 9\nassessment: {found}\n"),
        format!("reviewed: {tip}\nremedy: retry\nbound: 1\nassessment: {found}\n"),
        format!("reviewed: {tip}\nremedy: continue\nbound: 1\nassessment: /elsewhere\n"),
    ] {
        round.dispatch("judge", Some(&body), "2026-11-07T12:00:02+00:00", false);
        same(
            &round,
            &[
                "diagnose",
                "--task",
                "t1",
                "--role",
                "judge",
                "--assessment",
                "spec-investigator",
                "--candidate",
                &tip,
            ],
        );
    }
    same(
        &round,
        &[
            "diagnose",
            "--task",
            "t1",
            "--role",
            "review",
            "--assessment",
            "spec-investigator",
            "--candidate",
            &tip,
        ],
    );
    assert_eq!(s(&round.state(), &["workers", "judge", "agent"]), "grok");
}
