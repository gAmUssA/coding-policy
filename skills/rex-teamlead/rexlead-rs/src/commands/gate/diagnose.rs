//! `team diagnose`: record the judge's ruling on an exhausted fix loop
//! (state-schema.md Diagnoses). Holds the task's lock from the first read to
//! its one save, so the ruling, the exhaustion it settles and the `stopped`
//! obligation a `stop` opens are written together.

use super::git::detached_at;
use super::paths::field_path;
use super::review::{
    candidate, dispatch_text, last_dispatch, numbered, one_writer, prefixed, repo, report_lines,
    required, unquoted,
};
use crate::cli::Invocation;
use crate::commands::records::task;
use crate::context::Ctx;
use crate::error::Failure;
use crate::isotime::Stamp;
use crate::json::{Object, Text, Value};
use crate::object;
use crate::records::{
    self, allowance, delivery, dispatches, fix_rounds, is_writer, list, read_bytes, sha256_hex,
};
use crate::schema::{BOUND_CEILING, LADDER, MAX_DIAGNOSES};
use std::cmp::Ordering;

fn rung(remedy: &str) -> usize {
    LADDER.iter().position(|r| *r == remedy).unwrap_or(0)
}

fn text_of(entry: &Object, field: &str) -> Text {
    entry
        .get(field)
        .and_then(Value::as_text)
        .cloned()
        .unwrap_or_else(|| Text::from(""))
}

/// `team.py` `Team._verify_diagnoses`: each ruling's report is still the one that was read.
pub fn verify_diagnoses<'a>(entries: impl IntoIterator<Item = &'a Object>) -> Result<(), Failure> {
    for entry in entries {
        let report = text_of(entry, "report");
        let digest = match read_bytes(&report) {
            Ok(bytes) => Some(sha256_hex(&bytes)),
            Err(records::ReadError::Os(_)) => None,
            Err(err) => return Err(err.into()),
        };
        if digest.as_deref() != entry.get("report_sha256").and_then(Value::as_str) {
            return Err(Failure::team(
                "diagnosis_unverified",
                format!(
                    "the judge report {} for the recorded {} ruling is missing or changed — no fix round is granted on it; bring the diagnosis to the operator",
                    report.to_lossy(),
                    text_of(entry, "remedy").to_lossy()
                ),
            ));
        }
    }
    Ok(())
}

/// The single value of a `prefix` line, or None when there is not exactly one.
fn one(lines: &[String], prefix: &str) -> Option<String> {
    let found = prefixed(lines, prefix);
    (found.len() == 1).then(|| found[0].clone())
}

fn diagnoses(record: &Object) -> Vec<&Object> {
    list(record, "diagnoses")
        .iter()
        .filter_map(Value::as_object)
        .collect()
}

fn stamp(dispatch: &Object) -> Option<Stamp> {
    dispatch
        .get("sent_at")
        .and_then(Value::as_str)
        .and_then(Stamp::parse)
}

/// `team diagnose`.
pub fn command(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let lock = ctx.store.lock(&task, true)?;
    let text = |flag: &str| {
        invocation
            .text(flag)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    let (role, assessment_role) = (text("--role"), text("--assessment"));
    if !numbered(&role, "judge") {
        return Err(Failure::Usage(format!(
            "{role} is not a judge: a judge role is `judge` or `judge-<n>`"
        )));
    }
    if !numbered(&assessment_role, "spec-investigator") {
        return Err(Failure::Usage(format!(
            "{assessment_role} is not an investigator: its role is `spec-investigator` or `spec-investigator-<n>`"
        )));
    }
    let mut record = ctx.store.load(&task, true)?;
    let worker = records::worker(&record, &role)?;
    if is_writer(worker) {
        return Err(Failure::Usage(format!(
            "{role} is not a judge: its checkout must be read-only"
        )));
    }
    let investigator = records::worker(&record, &assessment_role)?;
    if is_writer(investigator) {
        return Err(Failure::Usage(format!(
            "{assessment_role} is not an investigator: its role is `spec-investigator` or `spec-investigator-<n>` and its checkout is read-only"
        )));
    }
    let writer = one_writer(&record, "a diagnosis")?;
    let developer = records::worker(&record, &writer)?;
    let (_, candidate) = candidate(ctx, &task, &writer, &required(invocation, "--candidate"))?;
    if let Some(latest) = last_dispatch(worker) {
        // Idempotent: a retry after a lost answer returns the ruling already recorded, for the same candidate and assessment.
        let nonce = latest.get("nonce");
        if let Some(entry) = diagnoses(&record)
            .into_iter()
            .find(|e| e.get("nonce") == nonce)
        {
            let same = entry.get("candidate").and_then(Value::as_str) == Some(candidate.as_str())
                && last_dispatch(investigator)
                    .is_some_and(|d| d.get("report") == entry.get("assessment"));
            if !same {
                return Err(Failure::team(
                    "replay_mismatch",
                    format!(
                        "{role}'s ruling is recorded for candidate {} and assessment {} — repeat `diagnose` with those, or `team status` shows the recorded diagnoses",
                        text_of(entry, "candidate").to_lossy(),
                        text_of(entry, "assessment").to_lossy()
                    ),
                ));
            }
            verify_diagnoses([entry])?;
            return Ok(object! {
                "task" => task,
                "role" => role,
                "remedy" => entry.get("remedy").cloned().unwrap_or(Value::Null),
                "bound" => entry.get("bound").cloned().unwrap_or(Value::Null),
                "allowance" => allowance(&record),
                "diagnoses" => diagnoses(&record).len(),
                "report" => latest.get("report").cloned().unwrap_or(Value::Null),
                "replayed" => true,
            });
        }
    }
    let repo = repo(&record)?;
    for (name, held) in [(&role, worker), (&assessment_role, investigator)] {
        // The recorded checkout is a hint; the live one must still be the candidate.
        let worktree = field_path(held, "worktree")?;
        if !detached_at(&repo, &worktree, &candidate)? {
            return Err(Failure::team(
                "checkout_moved",
                format!(
                    "{name}'s checkout at {} is no longer a detached checkout of the candidate {candidate} — `down` the judge and the investigator, then run the diagnosis again from the investigator's spawn",
                    worktree.display()
                ),
            ));
        }
    }
    verify_diagnoses(diagnoses(&record))?;
    let rounds = i64::try_from(fix_rounds(developer)).unwrap_or(i64::MAX);
    let granted = allowance(&record);
    if rounds < granted {
        return Err(Failure::team(
            "not_exhausted",
            format!(
                "{writer} has used {rounds} of {granted} fix rounds — a diagnosis follows an exhausted allowance only"
            ),
        ));
    }
    if rounds > granted {
        return Err(Failure::team(
            "fix_overrun",
            format!(
                "{writer} has had {rounds} fix rounds against an allowance of {granted} — the record is inconsistent; bring it to the operator"
            ),
        ));
    }
    let ruled = diagnoses(&record);
    let last_remedy = ruled.last().map(|d| text_of(d, "remedy").to_lossy());
    if last_remedy.as_deref() == Some("stop") {
        return Err(Failure::team(
            "fix_stopped",
            "the judge already ruled `stop`: implementation on this task has ended, and no later diagnosis runs",
        ));
    }
    // A backstop: the ladder ends the legal sequences (five diagnoses at most) before this fires.
    if ruled.len() >= MAX_DIAGNOSES {
        return Err(Failure::team(
            "diagnoses_spent",
            format!(
                "the task has had {} diagnoses — bring the remaining findings to the operator",
                ruled.len()
            ),
        ));
    }
    let unassigned: Vec<&str> = [
        (writer.as_str(), developer),
        (assessment_role.as_str(), investigator),
        (role.as_str(), worker),
    ]
    .into_iter()
    .filter(|(_, held)| dispatches(held).is_empty())
    .map(|(name, _)| name)
    .collect();
    if !unassigned.is_empty() {
        return Err(Failure::team(
            "not_dispatched",
            format!(
                "{} has no assignment yet — `team assign` it, then `team wait`",
                unassigned.join(", ")
            ),
        ));
    }
    let (Some(verdict), Some(found), Some(attempt)) = (
        last_dispatch(worker),
        last_dispatch(investigator),
        last_dispatch(developer),
    ) else {
        return Err(Failure::internal("IndexError"));
    };
    for (name, dispatch) in [(&role, verdict), (&assessment_role, found)] {
        let (delivered, reason) = delivery(dispatch)?;
        if !delivered {
            return Err(Failure::team(
                "not_delivered",
                format!(
                    "{name}'s current report is not delivered: {reason} — `team wait` for it first"
                ),
            ));
        }
    }
    let after = match (stamp(found), stamp(attempt)) {
        (Some(investigated), Some(attempted)) => {
            investigated
                .compare(&attempted)
                .map_err(|_| Failure::internal("TypeError"))?
                == Ordering::Greater
        }
        _ => false,
    };
    if !after {
        return Err(Failure::team(
            "assessment_stale",
            format!(
                "{assessment_role}'s assignment predates the developer's latest attempt — assign a fresh investigation, then diagnose"
            ),
        ));
    }
    let report = dispatch_text(verdict, "report")?;
    let found_report = dispatch_text(found, "report")?;
    let lines = report_lines(&report)?;
    let (reviewed, remedy, bound, assessment, progress) = (
        one(&lines, "reviewed:"),
        one(&lines, "remedy:"),
        one(&lines, "bound:"),
        one(&lines, "assessment:"),
        one(&lines, "progress:"),
    );
    if reviewed.as_deref().map(unquoted) != Some(candidate.as_str()) {
        return Err(Failure::team(
            "review_mismatch",
            format!(
                "{role}'s report does not name the candidate {candidate} on one `reviewed:` line — send it one correction brief"
            ),
        ));
    }
    let Some(remedy) = remedy.filter(|r| LADDER.contains(&r.as_str())) else {
        return Err(Failure::team(
            "no_verdict",
            format!(
                "{role}'s report has no single `remedy: continue`, `remedy: restructure` or `remedy: stop` line — send it one correction brief"
            ),
        ));
    };
    if assessment.as_deref().map(|a| Text::from(unquoted(a))) != Some(found_report.clone()) {
        return Err(Failure::team(
            "assessment_mismatch",
            format!(
                "{role}'s report does not cite the investigator report {} on one `assessment:` line — the judge rules on that assessment, never investigates from scratch",
                found_report.to_lossy()
            ),
        ));
    }
    let number = if remedy == "stop" {
        if bound.as_deref() != Some("none") {
            return Err(Failure::team(
                "bound_invalid",
                "a `stop` remedy carries `bound: none`",
            ));
        }
        None
    } else {
        let parsed = bound
            .as_deref()
            .filter(|b| !b.is_empty() && b.bytes().all(|c| c.is_ascii_digit()))
            .map(|b| b.parse::<i64>().unwrap_or(i64::MAX));
        match parsed {
            Some(n) if (1..=BOUND_CEILING).contains(&n) => Some(n),
            _ => {
                return Err(Failure::team(
                    "bound_invalid",
                    format!(
                        "a `{remedy}` remedy needs one `bound: <attempts>` line from 1 to {BOUND_CEILING} — the ceiling is never silently honoured"
                    ),
                ));
            }
        }
    };
    if let Some(last) = last_remedy.as_deref() {
        let previous = rung(last);
        if rung(&remedy) < previous {
            return Err(Failure::team(
                "ladder_backwards",
                format!(
                    "the ladder runs continue, restructure, stop and never backwards: the last remedy was `{last}`"
                ),
            ));
        }
        if rung(&remedy) == previous {
            let before = ruled
                .len()
                .checked_sub(2)
                .map(|i| text_of(ruled[i], "remedy").to_lossy());
            if ruled.len() > 1 && before.as_deref() == Some(remedy.as_str()) {
                return Err(Failure::team(
                    "rung_spent",
                    format!("the `{remedy}` rung was already repeated once — descend the ladder"),
                ));
            }
            if progress.as_deref().is_none_or(str::is_empty) {
                return Err(Failure::team(
                    "progress_missing",
                    format!(
                        "repeating the `{remedy}` rung needs one `progress:` line naming what the prior remedy changed"
                    ),
                ));
            }
        }
    }
    let nonce = verdict.get("nonce").cloned().unwrap_or(Value::Null);
    let report_sha256 = sha256_hex(&read_bytes(&report)?);
    let mut entry = object! {
        "judge" => role.as_str(),
        "nonce" => nonce,
        "remedy" => remedy.as_str(),
        "candidate" => candidate.as_str(),
        "assessment" => found_report,
        "report" => report.clone(),
        "report_sha256" => report_sha256,
        "recorded_at" => ctx.now().isoformat(),
    };
    if let (Some(n), Value::Object(e)) = (number, &mut entry) {
        e.insert("bound", Value::int(n));
    }
    let Some(Value::Array(list)) = record.get_mut("diagnoses") else {
        return Err(Failure::internal("KeyError"));
    };
    list.push(entry);
    let count = list.len();
    // One atomic save: the ruling settles the exhaustion it answers, so a later exhaustion opens a new obligation.
    if let Some(Value::Array(attention)) = record.get_mut("attention") {
        for open_one in attention.iter_mut().filter_map(Value::as_object_mut) {
            let settles = open_one.get("kind").and_then(Value::as_str) == Some("fix_exhausted")
                && open_one.get("role").and_then(Value::as_str) == Some(writer.as_str())
                && open_one.get("resolved_at").is_some_and(Value::is_null);
            if settles {
                open_one.insert("resolved_at", Value::str(ctx.now().isoformat()));
                let resolution = match number {
                    None => "the judge ruled stop".to_string(),
                    Some(n) => {
                        format!("the judge ruled {remedy} and granted {n} more fix round(s)")
                    }
                };
                open_one.insert("resolution", Value::str(resolution));
            }
        }
    }
    if remedy == "stop" {
        // One atomic save: a ruling that ends the task never lacks the obligation that tells the operator.
        records::open(
            &mut record,
            "stopped",
            &writer,
            &format!(
                "the judge ruled stop on {candidate}: implementation has ended with blocking work open"
            ),
            ctx.now(),
        );
    }
    ctx.store.save(&record, &lock)?;
    Ok(object! {
        "task" => task,
        "role" => role,
        "remedy" => remedy,
        "bound" => number,
        "allowance" => allowance(&record),
        "diagnoses" => count,
        "report" => report,
    })
}
