//! Additive, display-only evidence for a checked candidate. No gate reads it.
use crate::cli::Invocation;
use crate::commands::records::task;
use crate::context::Ctx;
use crate::error::Failure;
use crate::json::{Object, Value};
use crate::{object, records, schema};

fn field(o: &Object, key: &str) -> Value {
    o.get(key).cloned().unwrap_or(Value::Null)
}

pub(crate) fn tool(name: Option<&str>) -> &str {
    name.filter(|s| {
        matches!(
            *s,
            "cargo"
                | "npm"
                | "pnpm"
                | "node"
                | "uv"
                | "python"
                | "python3"
                | "pytest"
                | "go"
                | "make"
                | "bash"
                | "swift"
                | "gradle"
                | "shellcheck"
                | "git"
                | "mvn"
                | "just"
        )
    })
    .unwrap_or("check")
}

fn current(check: &Object) -> bool {
    check
        .get("version")
        .and_then(Value::as_int)
        .and_then(|n| n.as_i64())
        == Some(1)
}

fn valid(kind: &str, result: &str) -> bool {
    match kind {
        "release" => matches!(result, "pending" | "failed" | "merged" | "published"),
        "liquid" | "decider" => matches!(result, "same" | "distinct" | "unclear" | "unavailable"),
        "jev" => matches!(
            result,
            "approval" | "match" | "different" | "unclear" | "cancelled"
        ),
        "lead" => matches!(result, "grouped" | "separate" | "needs-human"),
        _ => false,
    }
}

/// Record only bounded labels, never the input, reasoning or model payload.
pub fn evidence(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let lock = ctx.store.lock(&task, true)?;
    let mut record = ctx.store.load(&task, true)?;
    let arg = |flag| invocation.text(flag).and_then(|v| v.to_str()).unwrap_or("");
    let (candidate, kind, result) = (arg("--candidate"), arg("--kind"), arg("--result"));
    if !valid(kind, result) {
        return Err(Failure::Usage(
            "unknown evidence kind or result; see references/board.md".into(),
        ));
    }
    let pr = match invocation.text("--pr") {
        None => Value::Null,
        Some(v) => v
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&n| n > 0 && kind == "release")
            .map(|n| Value::int(i64::from(n)))
            .ok_or_else(|| Failure::Usage("--pr needs a positive release PR number".into()))?,
    };
    let check = record
        .get_mut("board_evidence")
        .and_then(Value::as_object_mut)
        .filter(|c| current(c))
        .filter(|c| {
            !candidate.is_empty() && c.get("candidate").and_then(Value::as_str) == Some(candidate)
        })
        .ok_or_else(|| {
            Failure::team(
                "candidate_mismatch",
                "record a check for this exact candidate first",
            )
        })?;
    let mut entries = records::list(check, "observations").to_vec();
    let event = object! {"kind"=>kind,"result"=>result,"pr"=>pr,"at"=>ctx.now().isoformat()};
    entries.push(event.clone());
    if entries.len() > 16 {
        entries.drain(..entries.len() - 16);
    }
    check.insert("observations", Value::Array(entries));
    ctx.store.save(&record, &lock)?;
    Ok(event)
}

pub fn snapshot(record: &Object) -> Value {
    let mut crew = Vec::new();

    for (role, worker) in records::workers(record).iter() {
        let Some(w) = worker.as_object() else {
            continue;
        };

        crew.push(object!{"role"=>role.clone(),"agent"=>field(w,"agent"),"model"=>field(w,"model"),
            "effort"=>field(w,"effort"),"branch"=>field(w,"branch"),"assignments"=>records::dispatches(w).len()});
    }
    let check = record
        .get("board_evidence")
        .and_then(Value::as_object)
        .filter(|c| current(c));
    let candidate = check
        .and_then(|c| c.get("candidate"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let branch = check
        .and_then(|c| c.get("branch"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let mut history = Vec::new();
    for entry in records::list(record, "ledger")
        .iter()
        .rev()
        .filter_map(Value::as_object)
    {
        if matches!(
            entry.get("event").and_then(Value::as_str),
            Some("check" | "verdict")
        ) {
            history.push(
                object! {"role"=>field(entry,"role"),"candidate"=>field(entry,"candidate"),
                "verdict"=>field(entry,"verdict"),"at"=>field(entry,"at")},
            );
            if history.len() == 16 {
                break;
            }
        }
    }
    let mut observations = Vec::new();
    let mut checks = Vec::new();
    if let Some(check) = check {
        for e in records::list(check, "observations")
            .iter()
            .rev()
            .take(16)
            .filter_map(Value::as_object)
        {
            let (Some(k), Some(v)) = (
                e.get("kind").and_then(Value::as_str),
                e.get("result").and_then(Value::as_str),
            ) else {
                continue;
            };
            if valid(k, v) {
                let pr = e
                    .get("pr")
                    .and_then(Value::as_int)
                    .and_then(|n| n.as_i64())
                    .filter(|n| *n > 0 && *n <= i64::from(u32::MAX));
                observations.push(object! {"kind"=>k,"result"=>v,"at"=>field(e,"at"),"pr"=>pr});
            }
        }
        for r in records::list(check, "runs")
            .iter()
            .take(64)
            .filter_map(Value::as_object)
        {
            let name = tool(r.get("tool").and_then(Value::as_str));
            let Some(verdict @ ("pass" | "fail" | "invalid")) =
                r.get("verdict").and_then(Value::as_str)
            else {
                continue;
            };
            let Some(Value::Float(seconds)) = r.get("seconds") else {
                continue;
            };
            if seconds.is_finite() && *seconds >= 0.0 {
                checks.push(
                    object! {"tool"=>name,"verdict"=>verdict,"seconds"=>Value::Float(*seconds)},
                );
            }
        }
    }
    let attention: Vec<Value> = records::list(record, "attention")
        .iter()
        .filter_map(Value::as_object)
        .filter(|e| e.get("resolved_at").is_some_and(Value::is_null))
        .map(|e| field(e, "kind"))
        .collect();
    object! {"version"=>1_i64,"candidate"=>candidate,"branch"=>branch,"workers"=>crew,"checks"=>checks,"observations"=>observations,
    "history"=>history,"repairs"=>records::task_fixes(record),"allowance"=>schema::FIX_ALLOWANCE,
    "attention"=>attention}
}
