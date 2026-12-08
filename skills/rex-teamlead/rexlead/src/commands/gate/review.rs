//! The review gates: `candidate` (is a commit the writer's branch tip),
//! `verdict` (a reviewer's or tester's report on that candidate) and
//! `package` (the base..candidate review package). Each answers from a
//! loaded record and notes its ledger fact on a fresh read under the lock.

use super::paths::{arg_of, field_path, owned_file, replace_file, shown};
use crate::cli::Invocation;
use crate::commands::records::task;
use crate::context::Ctx;
use crate::error::Failure;
use crate::git::{self, args, git, git_bytes};
use crate::json::{Object, Text, Value};
use crate::object;
use crate::pytext;
use crate::records::{self, delivery, dispatches, is_writer, read_bytes, record_saved, workers};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// `team.py` `PACKAGE_SCHEMA_VERSION`.
pub const PACKAGE_SCHEMA_VERSION: i64 = 1;
/// `team.py` `REVIEW_VERDICTS`: what a reviewer's report may say.
pub const REVIEW_VERDICTS: &[&str] = &["approve", "changes-requested"];
/// `team.py` `TEST_VERDICTS`: what a tester's report may say.
pub const TEST_VERDICTS: &[&str] = &["pass", "fail"];

/// A command-line text as Python shows it in a message.
pub fn shown_arg(arg: &OsStr) -> String {
    Text::from_os_bytes(arg.as_bytes()).to_lossy()
}

fn role(invocation: &Invocation) -> String {
    invocation
        .text("--role")
        .map(|r| r.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The text of a required option.
pub fn required(invocation: &Invocation, flag: &str) -> OsString {
    invocation
        .text(flag)
        .map(OsStr::to_os_string)
        .unwrap_or_default()
}

/// The record's repository.
pub fn repo(record: &Object) -> Result<PathBuf, Failure> {
    field_path(record, "repo")
}

/// The record's writers: the workers with a branch, in record order.
pub fn writers(record: &Object) -> Vec<String> {
    workers(record)
        .iter()
        .filter(|(_, w)| w.as_object().is_some_and(is_writer))
        .map(|(name, _)| name.to_lossy())
        .collect()
}

/// The `candidate_mismatch` refusal of a task without exactly one writer.
pub fn one_writer(record: &Object, what: &str) -> Result<String, Failure> {
    let writers = writers(record);
    if writers.len() == 1 {
        return Ok(writers[0].clone());
    }
    let named = if writers.is_empty() {
        "none".to_string()
    } else {
        writers.join(", ")
    };
    Err(Failure::team(
        "candidate_mismatch",
        format!(
            "the task has {} writers ({named}), not one — {what} needs exactly one developer branch",
            writers.len()
        ),
    ))
}

/// `team.py` `Team.candidate`: `(branch, tip)` when `sha` is the tip of the writer's branch.
pub fn candidate(
    ctx: &Ctx,
    task: &str,
    role: &str,
    sha: &OsStr,
) -> Result<(Text, String), Failure> {
    let record = ctx.store.load(task, true)?;
    let worker = records::worker(&record, role)?;
    if !is_writer(worker) {
        return Err(Failure::Usage(format!(
            "{role} is a read-only worker; the candidate comes from the developer's branch"
        )));
    }
    let branch = match worker.get("branch") {
        Some(Value::Str(branch)) => branch.clone(),
        _ => return Err(Failure::internal("TypeError")),
    };
    let repo = repo(&record)?;
    let mut tip_ref = OsString::from("refs/heads/");
    tip_ref.push(arg_of(&branch)?);
    let tip = git(&repo, &[OsString::from("rev-parse"), tip_ref])?;
    let mut wanted = sha.to_os_string();
    wanted.push("^{commit}");
    let verify = vec![
        OsString::from("rev-parse"),
        "--verify".into(),
        "--quiet".into(),
        wanted,
    ];
    let given = match git(&repo, &verify) {
        Ok(given) => given,
        Err(Failure::Team { code, .. }) if code == "git_failed" => String::new(),
        Err(other) => return Err(other),
    };
    if given != tip {
        return Err(Failure::team(
            "candidate_mismatch",
            format!(
                "{} is not the tip of {} ({tip}) — use the branch tip as the candidate, or ask the developer why its report differs",
                shown_arg(sha),
                branch.to_lossy()
            ),
        ));
    }
    Ok((branch, tip))
}

/// `team candidate`: is `--sha` the tip of the writer's branch? The gate before review.
pub fn candidate_command(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    let (branch, tip) = candidate(ctx, &task, &role, &required(invocation, "--sha"))?;
    Ok(object! { "task" => task, "role" => role, "branch" => branch, "candidate" => tip })
}

/// A report's lines as `team.py` reads them: `read_text().splitlines()`, each stripped.
pub fn report_lines(path: &Text) -> Result<Vec<String>, Failure> {
    let bytes = read_bytes(path)?;
    let text = String::from_utf8(bytes).map_err(|_| Failure::internal("UnicodeDecodeError"))?;
    let text = pytext::universal_newlines(&text);
    Ok(pytext::splitlines(&text)
        .into_iter()
        .map(|line| pytext::strip(line).to_string())
        .collect())
}

/// The values of every line starting with `prefix`, stripped.
pub fn prefixed(lines: &[String], prefix: &str) -> Vec<String> {
    lines
        .iter()
        .filter_map(|line| line.strip_prefix(prefix))
        .map(|rest| pytext::strip(rest).to_string())
        .collect()
}

/// Python `text.strip("`")`.
pub fn unquoted(text: &str) -> &str {
    text.trim_matches('`')
}

/// A dispatch's string field.
pub fn dispatch_text(dispatch: &Object, field: &str) -> Result<Text, Failure> {
    match dispatch.get(field) {
        Some(Value::Str(text)) => Ok(text.clone()),
        Some(_) => Err(Failure::internal("TypeError")),
        None => Err(Failure::internal("KeyError")),
    }
}

/// A worker's latest dispatch, when it has one.
pub fn last_dispatch(worker: &Object) -> Option<&Object> {
    dispatches(worker).last().and_then(Value::as_object)
}

/// Whether `role` is `<base>` or `<base>-<n>`: `team.py`'s role patterns.
pub fn numbered(role: &str, base: &str) -> bool {
    match role.strip_prefix(base) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// `team verdict`: the reviewer's current report must review the candidate and give one verdict.
pub fn verdict(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    let sha = required(invocation, "--candidate");
    let record = ctx.store.load(&task, true)?;
    let worker = records::worker(&record, &role)?;
    let Some(dispatch) = last_dispatch(worker) else {
        return Err(Failure::team(
            "not_dispatched",
            format!("{role} has no report yet — `team assign` and `team wait` first"),
        ));
    };
    let (delivered, reason) = delivery(dispatch)?;
    if !delivered {
        return Err(Failure::team(
            "not_delivered",
            format!(
                "{role}'s current report is not delivered: {reason} — `team wait` for it first"
            ),
        ));
    }
    let report = dispatch_text(dispatch, "report")?;
    let lines = report_lines(&report)?;
    let reviewed = prefixed(&lines, "reviewed:");
    let verdicts = prefixed(&lines, "verdict:");
    let repo = repo(&record)?;
    let candidate = git(&repo, &[OsString::from("rev-parse"), sha])?;
    // The release ships the writer's branch, so it must still end at the reviewed commit.
    let writer = one_writer(&record, "the verdict")?;
    self::candidate(ctx, &task, &writer, OsStr::new(&candidate))?;
    // The recorded commit is a hint; the live checkout must still be the candidate.
    let read_only = worker.get("branch").is_none_or(Value::is_null);
    if read_only && !git::detached_at(&repo, &field_path(worker, "worktree")?, &candidate)? {
        return Err(Failure::team(
            "review_mismatch",
            format!(
                "{role}'s checkout at {} is no longer a detached checkout of the candidate {candidate} — spawn a fresh reviewer with `--ref {candidate}`",
                field_path(worker, "worktree")?.display()
            ),
        ));
    }
    if reviewed.len() != 1 || unquoted(&reviewed[0]) != candidate {
        let found = if reviewed.is_empty() {
            "no `reviewed:` line".to_string()
        } else {
            format!(
                "[{}]",
                reviewed
                    .iter()
                    .map(|r| pytext::repr(r))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        return Err(Failure::team(
            "review_mismatch",
            format!(
                "{role}'s report does not review exactly {candidate} (found {found}) — brief a fresh reviewer on the candidate"
            ),
        ));
    }
    // A role named `test`, `test-2`, ... is a tester; every other read-only role is a reviewer.
    let accepted: &[&str] = if numbered(&role, "test") {
        TEST_VERDICTS
    } else {
        REVIEW_VERDICTS
    };
    if verdicts.len() != 1 || !accepted.contains(&verdicts[0].as_str()) {
        let lines: Vec<String> = accepted.iter().map(|v| format!("`verdict: {v}`")).collect();
        return Err(Failure::team(
            "no_verdict",
            format!(
                "{role}'s report has no single {} line — send it one correction brief",
                lines.join(" or ")
            ),
        ));
    }
    let given = verdicts[0].clone();
    record_saved(
        &ctx.store,
        &task,
        "verdict",
        &[
            ("role", Value::str(role.as_str())),
            ("candidate", Value::str(candidate.as_str())),
            ("verdict", Value::str(given.as_str())),
            ("report", Value::Str(report.clone())),
        ],
        ctx.now(),
    )?;
    Ok(
        object! { "task" => task, "role" => role, "reviewed" => candidate, "verdict" => given, "report" => report },
    )
}

fn head(text: &Text, n: usize) -> String {
    text.to_lossy().chars().take(n).collect()
}

/// `team package`: the review package for base..candidate, named by both commits.
pub fn package(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let sha = required(invocation, "--candidate");
    let record = ctx.store.load(&task, true)?;
    let writer = one_writer(&record, "the package")?;
    let (_, candidate) = self::candidate(ctx, &task, &writer, &sha)?;
    let repo = repo(&record)?;
    let base = match record.get("base") {
        Some(Value::Str(base)) => base.clone(),
        _ => return Err(Failure::internal("TypeError")),
    };
    let mut range = arg_of(&base)?;
    range.push("..");
    range.push(&candidate);
    let diff = [
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--no-renames",
    ];
    let with = |lead: &[&str], tail: &[&str]| -> Vec<OsString> {
        let mut all = args(lead);
        all.push(range.clone());
        all.extend(args(tail));
        all
    };
    let log = git_bytes(
        &repo,
        &with(
            &[
                "log",
                "--no-color",
                "--no-decorate",
                "--reverse",
                "--topo-order",
                "--format=%H %s",
            ],
            &["--"],
        ),
    )?;
    let stat = git_bytes(
        &repo,
        &with(
            &[&["diff"][..], &diff[..], &["--stat=80", "--stat-count=0"]].concat(),
            &["--"],
        ),
    )?;
    let full = git_bytes(
        &repo,
        &with(
            &[
                &["diff"][..],
                &diff[..],
                &["--binary", "--full-index", "-U10"],
            ]
            .concat(),
            &["--"],
        ),
    )?;
    let header = format!(
        "Review package\nschema_version: {PACKAGE_SCHEMA_VERSION}\nBASE: {}\nHEAD: {candidate}\n\n## Commits",
        base.to_lossy()
    );
    let pieces: [&[u8]; 6] = [
        header.as_bytes(),
        &log,
        b"\n## Stat",
        &stat,
        b"\n## Diff",
        &full,
    ];
    let mut text = pieces.join(&b'\n');
    text.push(b'\n');
    let directory = super::paths::owned_dir(ctx.store.home(), &task, "reports")?;
    let path = directory.join(format!(
        "review-{}..{}.diff",
        head(&base, 7),
        &candidate[..candidate.len().min(7)]
    ));
    if let Some(existing) = owned_file(&path)?
        && existing != text
    {
        return Err(Failure::team(
            "package_conflict",
            format!(
                "{} exists with different content — move it away, then build the package again",
                path.display()
            ),
        ));
    }
    replace_file(&path, &text)?;
    let shown_path = shown(&path);
    record_saved(
        &ctx.store,
        &task,
        "package",
        &[
            ("candidate", Value::str(candidate.as_str())),
            ("package", Value::Str(shown_path.clone())),
        ],
        ctx.now(),
    )?;
    Ok(
        object! { "task" => task, "package" => shown_path, "base" => base, "candidate" => candidate },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_patterns_match_as_python_fullmatch_does() {
        // re.fullmatch(r"test(-[0-9]+)?", role) for each role.
        for (role, tester) in [
            ("test", true),
            ("test-2", true),
            ("test-12", true),
            ("test-", false),
            ("test-foo", false),
            ("tester", false),
            ("test-2a", false),
            ("atest", false),
        ] {
            assert_eq!(numbered(role, "test"), tester, "{role}");
        }
    }
}
