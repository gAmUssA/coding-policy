//! The round itself: `up`, `status`, `suggest` and `down` (`team.py`).

use super::rex::RexError;
use super::spawn::{AGENTS, MODEL_REQUIRED_AGENTS, READ_ONLY_AGENTS};
use super::{
    Team, delivered, live_state, option_text, path_of, role, sort_key, text_field, workers_mut,
};
use crate::cli::Invocation;
use crate::commands::records::{flag, task};
use crate::context::Ctx;
use crate::error::Failure;
use crate::git;
use crate::json::{Object, Text, Value};
use crate::markers;
use crate::object;
use crate::records;
use crate::schema::{self, SCHEMA_VERSION};
use crate::store::LoadError;
use crate::usage::{Reader, Reason, Usage};
use std::ffi::OsString;
use std::os::unix::ffi::OsStrExt;

/// The text of a path as Python's `str(Path)`.
pub fn path_text(path: &std::path::Path) -> Text {
    Text::from_os_bytes(path.as_os_str().as_bytes())
}

/// `sorted(record["workers"])`.
fn sorted_roles(record: &Object) -> Vec<Value> {
    let mut roles: Vec<Text> = records::workers(record).keys().cloned().collect();
    roles.sort_by_key(sort_key);
    roles.into_iter().map(Value::Str).collect()
}

fn lead_value(ctx: &Ctx) -> Value {
    ctx.lead_session
        .as_ref()
        .map_or(Value::Null, |t| Value::Str(t.clone()))
}

fn title_of(record: &Object) -> Value {
    record.get("title").cloned().unwrap_or(Value::Null)
}

/// `Some` replaces `title`. `None` leaves one already stored and fills null on a record that has none.
fn apply_title(record: &mut Object, title: Option<&Text>) {
    match title {
        Some(title) => {
            record.insert("title", Value::Str(title.clone()));
        }
        None => {
            record.setdefault("title", Value::Null);
        }
    }
}

fn new_lead_task() -> String {
    format!(
        "a new task must not start with `{}`: the lead-marker locks use `lead-<session>.lock` in REX_TEAM_HOME; pick another task id",
        schema::LEAD_LOCK_PREFIX
    )
}

/// Why `up` refuses the `lead-*` task `task`; `None` for a regular-file record that loads,
/// which predates the refusal and keeps working.
fn lead_task_refusal(ctx: &Ctx, task: &str) -> Option<String> {
    let path = ctx.store.path(task);
    let why = match std::fs::symlink_metadata(&path) {
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Some(new_lead_task()),
        Err(err) => format!("cannot be inspected ({err})"),
        Ok(info) if info.file_type().is_symlink() => "a symlink".to_string(),
        Ok(info) if !info.is_file() => "not a regular file".to_string(),
        Ok(_) => match ctx.store.read(task) {
            Ok(_) => return None,
            Err(failure) => format!("not a record that loads ({})", failure.code()),
        },
    };
    Some(format!(
        "task {task} starts with `{}`, which only an existing record keeps: {} is {why} — restore the record, or pick another task id",
        schema::LEAD_LOCK_PREFIX,
        path.display()
    ))
}

/// `team up`: open the round's session, or reuse a live one; bind the lead.
pub fn up(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let title = match option_text(invocation, "--title") {
        Some(raw) => Some(
            schema::normalize_title(&raw)
                .ok_or_else(|| Failure::Usage(schema::TITLE_USAGE.to_string()))?,
        ),
        None => None,
    };
    let task = task(invocation);
    let lead_task = !crate::cli::valid_new_task(std::ffi::OsStr::new(&task));
    // Refused before its lock exists: the lock itself is what collides with a lead marker's.
    if lead_task && let Some(refusal) = lead_task_refusal(ctx, &task) {
        return Err(Failure::Usage(refusal));
    }
    let team = Team::new(ctx);
    let lock = ctx.store.lock(&task, true)?;
    let given = invocation.text("--repo").unwrap_or_default().to_os_string();
    let repo = git::resolve(&crate::store::python_path(&given));
    git::git(&repo, &["rev-parse", "--git-dir"])?;
    let repo_text = path_text(&repo);
    let mut record = match ctx.store.load(&task, true) {
        Ok(record) => Some(record),
        // A `lead-*` record gone since the look above is never created again.
        Err(LoadError::Failed(Failure::Team { code, .. })) if code == "no_task" && lead_task => {
            return Err(Failure::Usage(new_lead_task()));
        }
        Err(LoadError::Failed(Failure::Team { code, .. })) if code == "no_task" => None,
        Err(err) => return Err(err.into()),
    };
    if let Some(record) = &record {
        let recorded = record.get("repo").and_then(Value::as_text);
        if recorded != Some(&repo_text) {
            return Err(Failure::team(
                "repo_mismatch",
                format!(
                    "task {task} belongs to {} — use another task id for {}",
                    recorded.map(Text::to_lossy).unwrap_or_default(),
                    repo.display()
                ),
            ));
        }
    }
    if let Some(record) = &mut record {
        let session = text_field(record, "session")?;
        if team.rex.session_live(&session)? {
            let mut dirty = false;
            if ctx.lead_session.is_some() && record.get("lead_session") != Some(&lead_value(ctx)) {
                // A replaced lead binds the round to its own terminal; the Stop gate reads this.
                record.insert("lead_session", lead_value(ctx));
                dirty = true;
            }
            if let Some(title) = &title {
                let next = Value::Str(title.clone());
                if record.get("title") != Some(&next) {
                    record.insert("title", next);
                    dirty = true;
                }
            }
            if dirty {
                ctx.store.save(record, &lock)?;
            }
            markers::mark_lead(ctx);
            let mut out = object! {
                "task" => task.clone(),
                "session" => session,
                "base" => record.get("base").cloned().unwrap_or(Value::Null),
                "reused" => true,
                "workers" => sorted_roles(record),
            };
            extend(&mut out, records::kept(record));
            extend(&mut out, [("title", title_of(record))]);
            return Ok(out);
        }
    }
    let (session, window) = team
        .rex
        .new_session(&format!("team-{task}"), &repo.clone().into_os_string())?;
    let name = repo
        .file_name()
        .map(|n| Text::from_os_bytes(n.as_bytes()))
        .unwrap_or_else(|| Text::from(""));
    let shell_tab = super::join(&[Text::from("shell"), name], " · ");
    let tab: Vec<(&str, Value)> = match team.rex.set_window_label(&session, &window, &shell_tab) {
        Ok(()) => vec![("tab_label", Value::Str(shell_tab))],
        Err(RexError::Other(failure)) => return Err(failure),
        Err(err) => vec![
            ("tab_label", Value::Null),
            ("tab_label_error", Value::str(err.message())),
        ],
    };
    let record = match record {
        Some(mut record) => {
            // The session died (a Rex restart): keep the base and the workers, whose tabs are gone.
            record.insert("session", Value::Str(session.clone()));
            if ctx.lead_session.is_some() {
                record.insert("lead_session", lead_value(ctx));
            }
            apply_title(&mut record, title.as_ref());
            record
        }
        None => {
            let base = git::git(&repo, &["rev-parse", "HEAD"])?;
            let fresh = object! {
                "schema_version" => SCHEMA_VERSION,
                "task" => task.clone(),
                "repo" => repo_text,
                "base" => base,
                "session" => session.clone(),
                "workers" => Object::new(),
                "prior_fixes" => Value::Null,
                "diagnoses" => Vec::<Value>::new(),
                "ledger" => Vec::<Value>::new(),
                "attention" => Vec::<Value>::new(),
                "stows" => Vec::<Value>::new(),
                "lead_session" => lead_value(ctx),
                "retros" => Vec::<Value>::new(),
            };
            let mut fresh = match fresh {
                Value::Object(o) => o,
                _ => Object::new(),
            };
            apply_title(&mut fresh, title.as_ref());
            fresh
        }
    };
    ctx.store.save(&record, &lock)?;
    markers::mark_lead(ctx);
    let mut out = object! {
        "task" => task.clone(),
        "session" => session,
        "base" => record.get("base").cloned().unwrap_or(Value::Null),
        "reused" => false,
        "workers" => sorted_roles(&record),
    };
    extend(&mut out, records::kept(&record));
    extend(&mut out, [("title", title_of(&record))]);
    extend(&mut out, tab);
    Ok(out)
}

/// Appends `pairs` to a result object.
pub fn extend<'k>(out: &mut Value, pairs: impl IntoIterator<Item = (&'k str, Value)>) {
    if let Value::Object(o) = out {
        for (key, value) in pairs {
            o.insert(key, value);
        }
    }
}

/// `team status`: every worker's live state, delivery and check, the diagnoses and the retrospective cadence.
pub fn status(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let team = Team::new(ctx);
    let record = ctx.store.load(&task, true)?;
    let mut usage = Reader::new(ctx.openusage_bin.as_deref(), ctx.now());
    let mut out = Object::new();
    for (role, worker) in records::workers(&record).iter() {
        let Some(worker) = worker.as_object() else {
            continue;
        };
        let state = live_state(&team, &record, worker, Value::str("unknown"))?;
        let found = worker
            .get("agent")
            .and_then(Value::as_str)
            .map_or(Usage::Unknown(Reason::NoWindow), |agent| usage.usage(agent));
        let mut entry = object! {
            "agent" => worker.get("agent").cloned().unwrap_or(Value::Null),
            "block" => worker.get("block").cloned().unwrap_or(Value::Null),
            "state" => state,
            "delivered" => delivered(worker)?,
            "check" => worker.get("check").cloned().unwrap_or(Value::Null),
            "usage" => found.to_value(),
        };
        if records::is_writer(worker) {
            extend(
                &mut entry,
                [
                    (
                        "fix_rounds",
                        Value::int(records::task_fixes(&record).unwrap_or(0)),
                    ),
                    ("fix_allowance", Value::int(records::allowance(&record))),
                ],
            );
        }
        out.insert(role.clone(), entry);
    }
    if let Some(problem) = usage.problem() {
        ctx.warn(problem);
    }
    let field = |d: &Object, name: &str| d.get(name).cloned().unwrap_or(Value::Null);
    let diagnoses: Vec<Value> = records::list(&record, "diagnoses")
        .iter()
        .filter_map(Value::as_object)
        .map(|d| {
            object! {
                "judge" => field(d, "judge"),
                "remedy" => field(d, "remedy"),
                "bound" => field(d, "bound"),
                "candidate" => field(d, "candidate"),
            }
        })
        .collect();
    // The smallest number past the recorded diagnoses whose roles no worker holds.
    let workers = records::workers(&record);
    let mut following = diagnoses.len() + 1;
    while workers.contains_key(&format!("judge-{following}"))
        || workers.contains_key(&format!("spec-investigator-{following}"))
    {
        following += 1;
    }
    Ok(object! {
        "task" => task,
        "session" => record.get("session").cloned().unwrap_or(Value::Null),
        "workers" => out,
        "diagnoses" => diagnoses,
        "retro" => records::retro_due(&record, ctx.now())?,
        "next_diagnosis" => object! {
            "investigator" => format!("spec-investigator-{following}"),
            "judge" => format!("judge-{following}"),
        },
    })
}

/// `hashlib.sha256(text).hexdigest()` as an integer, modulo `n`.
fn digest_mod(text: &str, n: usize) -> usize {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .fold(0usize, |acc, &b| (acc * 256 + usize::from(b)) % n)
}

/// `team suggest`: which agent kind should take `role`.
pub fn suggest(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    if !crate::schema::valid_name(&role) {
        return Err(Failure::Usage(
            "role must match [a-z][a-z0-9-]{0,30}".to_string(),
        ));
    }
    let avoid: Vec<String> = super::list_option(invocation, "--avoid")
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if avoid.iter().any(|kind| !AGENTS.contains(&kind.as_str())) {
        return Err(Failure::Usage(format!(
            "--avoid must be one of {}",
            AGENTS.join(", ")
        )));
    }
    let team = Team::new(ctx);
    let record = ctx.store.load(&task, true)?;
    let read_only = !(flag(invocation, "--writer") || role == "dev");
    let workers = records::workers(&record);
    let agent_of = |w: &Value| {
        w.as_object()
            .and_then(|w| w.get("agent"))
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let writers: Vec<String> = workers
        .iter()
        .filter(|(_, w)| w.as_object().is_some_and(records::is_writer))
        .filter_map(|(_, w)| agent_of(w))
        .collect();
    let seats = |kind: &str| {
        workers
            .iter()
            .filter(|(_, w)| agent_of(w).as_deref() == Some(kind))
            .count()
    };
    let held = workers.get(&role).and_then(agent_of);
    let mut reader = Reader::new(ctx.openusage_bin.as_deref(), ctx.now());
    let mut usage: Vec<(&str, Usage)> = Vec::new();
    let mut eligible: Vec<&str> = Vec::new();
    let mut excluded: Vec<(String, String)> = Vec::new();
    for kind in AGENTS {
        let reason = if avoid.iter().any(|a| a == kind) {
            "avoided by the lead".to_string()
        } else if MODEL_REQUIRED_AGENTS.contains(&kind) {
            "seated only on request: it needs `--model <provider>/<id>`".to_string()
        } else if read_only && !READ_ONLY_AGENTS.contains(&kind) {
            "seats a developer only".to_string()
        } else if read_only && writers.iter().any(|w| w == kind) {
            "the developer's kind".to_string()
        } else if !(team.seams.which)(kind) {
            "not installed on PATH".to_string()
        } else {
            let found = reader.usage(kind);
            let limit = found.limit_reason();
            usage.push((kind, found));
            match limit {
                Some(reason) => reason,
                None => {
                    eligible.push(kind);
                    continue;
                }
            }
        };
        excluded.push((kind.to_string(), reason));
    }
    if let Some(held) = &held
        && !usage.iter().any(|(k, _)| k == held)
        && let Some(kind) = AGENTS.iter().find(|k| *k == held)
    {
        usage.push((kind, reader.usage(kind)));
    }
    if let Some(problem) = reader.problem() {
        ctx.warn(problem);
    }
    let usage_of = |kind: &str| {
        usage
            .iter()
            .find(|(k, _)| *k == kind)
            .map_or(Usage::Unknown(Reason::NoWindow), |(_, u)| u.clone())
    };
    if eligible.is_empty() && held.is_none() {
        let reasons: Vec<String> = excluded.iter().map(|(a, r)| format!("{a} {r}")).collect();
        return Err(Failure::team(
            "no_agent",
            format!(
                "no agent can take {role}: {} — report the missing kinds to the operator with their install commands, drop an `--avoid`, or wait for a named window to reset",
                reasons.join("; ")
            ),
        ));
    }
    let start = if eligible.is_empty() {
        0
    } else {
        digest_mod(&format!("{task}:{role}"), eligible.len())
    };
    let n = eligible.len();
    let mut ranked: Vec<String> = eligible.iter().map(|k| k.to_string()).collect();
    let rotation = |kind: &str| {
        let index = eligible.iter().position(|e| *e == kind).unwrap_or(0);
        (index + n - start) % n.max(1)
    };
    ranked.sort_by(|a, b| {
        seats(a)
            .cmp(&seats(b))
            .then_with(|| usage_of(a).rank_cmp(&usage_of(b)))
            .then_with(|| rotation(a).cmp(&rotation(b)))
    });
    let pick = held.clone().unwrap_or_else(|| ranked[0].clone());
    let mut out = object! { "task" => task.clone(), "role" => role.clone(), "pick" => pick, "seated" => held.is_some() };
    if let Some(held) = &held {
        // A seated role reconnects only to its own kind: `spawn` refuses another with `role_taken`.
        let mut now: Vec<String> = excluded
            .iter()
            .filter(|(a, _)| a == held)
            .map(|(_, r)| r.clone())
            .collect();
        if let Some(limit) = usage_of(held).limit_reason()
            && !now.contains(&limit)
        {
            now.push(limit);
        }
        excluded.retain(|(a, _)| a != held);
        if !ranked.contains(held) {
            ranked.push(held.clone());
        }
        let note = format!(
            "{role} is seated as {held}{}; `spawn` reconnects only to it. To change the kind, run `team down --task {task} --role {role}` (it needs a saved retrospective), then `suggest` again",
            if now.is_empty() {
                String::new()
            } else {
                format!(" ({} now)", now.join("; "))
            }
        );
        extend(&mut out, [("note", Value::str(note))]);
    }
    let candidates: Vec<Value> = ranked
        .iter()
        .map(|kind| {
            object! {
                "agent" => kind.as_str(),
                "seats" => seats(kind),
                "usage" => usage_of(kind).to_value(),
            }
        })
        .collect();
    let excluded: Vec<Value> = excluded
        .iter()
        .map(|(a, r)| object! { "agent" => a.as_str(), "reason" => r.as_str() })
        .collect();
    extend(
        &mut out,
        [
            ("candidates", Value::from(candidates)),
            ("excluded", Value::from(excluded)),
        ],
    );
    Ok(out)
}

/// `team down`: close worker tabs, remove read-only checkouts, forget the workers.
pub fn down(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let team = Team::new(ctx);
    let lock = ctx.store.lock(&task, true)?;
    let mut record = ctx.store.load(&task, true)?;
    let roles: Vec<String> = match option_text(invocation, "--role").filter(|r| !r.is_empty()) {
        Some(role) => vec![role.to_lossy()],
        None => records::workers(&record)
            .keys()
            .map(Text::to_lossy)
            .collect(),
    };
    for name in &roles {
        records::worker(&record, name)?;
    }
    let uncovered = records::uncovered(&record, &roles)?;
    if !uncovered.is_empty() {
        return Err(Failure::team(
            "retro_required",
            format!(
                "no retrospective saved after the latest assignment of {} — write one with `team retro --task {task} --note <file>`, then run `team down` again (a worker that never had an assignment needs none)",
                uncovered.join(", ")
            ),
        ));
    }
    let session = text_field(&record, "session")?;
    let live = team.rex.live_blocks(&session)?;
    let repo = path_of(&text_field(&record, "repo")?)?;
    let (mut closed, mut removed, mut kept) = (Vec::new(), Vec::new(), Vec::new());
    let mut failed: Vec<(Text, String)> = Vec::new();
    for name in &roles {
        let worker = records::worker(&record, name)?.clone();
        let block = text_field(&worker, "block")?;
        if live.contains(&block.to_lossy()) {
            team.rex.close(&session, &block)?;
        }
        let worktree = text_field(&worker, "worktree")?;
        let branch_absent = worker.get("branch").is_none_or(Value::is_null);
        let path = path_of(&worktree)?;
        if branch_absent && path.exists() {
            // A read-only checkout is disposable by contract, removed with --force only while
            // live git still lists it as this worker's detached checkout.
            let commit = text_field(&worker, "commit")?;
            if !git::detached_at(&repo, &path, &commit.to_lossy())? {
                failed.push((
                    worktree.clone(),
                    format!(
                        "it is no longer this worker's detached checkout at {}",
                        commit.to_lossy()
                    ),
                ));
                continue;
            }
            let args: [OsString; 4] = [
                "worktree".into(),
                "remove".into(),
                "--force".into(),
                path.clone().into_os_string(),
            ];
            match git::git(&repo, &args) {
                Ok(_) => removed.push(Value::Str(worktree.clone())),
                Err(Failure::Team { message, .. }) => {
                    // The worker stays recorded so a later `down` retries the removal.
                    failed.push((worktree.clone(), message));
                    continue;
                }
                Err(other) => return Err(other),
            }
        } else if !branch_absent {
            kept.push(Value::Str(worktree.clone()));
        }
        if records::is_writer(&worker) && !records::dispatches(&worker).is_empty() {
            let spent = records::prior_fixes(&record)
                .unwrap_or(0)
                .saturating_add(records::fix_rounds(&worker) as i64);
            record.insert("prior_fixes", Value::int(spent));
        }
        workers_mut(&mut record)?.remove(name);
        ctx.store.save(&record, &lock)?;
        closed.push(Value::str(name.as_str()));
    }
    if !failed.is_empty() {
        let paths: Vec<String> = failed.iter().map(|(w, _)| w.to_lossy()).collect();
        let errors: Vec<&str> = failed.iter().map(|(_, e)| e.as_str()).collect();
        return Err(Failure::team(
            "worktree_remove_failed",
            format!(
                "could not remove {} — fix what git names ({}), then run `team down --task {task}` again; the worker stays recorded until it succeeds",
                paths.join(", "),
                errors.join("; ")
            ),
        ));
    }
    if records::workers(&record).is_empty() {
        markers::release_lead(ctx, &task, &mut |session: &Text| {
            team.rex.live_blocks(session).map_err(|err| match err {
                RexError::Other(failure) => failure.message(),
                err => err.message(),
            })
        })?;
    }
    Ok(object! {
        "task" => task,
        "session" => session,
        "closed" => closed,
        "worktrees_removed" => removed,
        "worktrees_kept" => kept,
        "workers_left" => records::workers(&record).len(),
    })
}
