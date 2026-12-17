//! `team spawn`: provision a worker's worktree and launch its agent in a
//! new tab (`team.py` `Team.spawn`), and the pi model check `assign` shares.

use super::rex::{READY, RexError, duration, os_arg};
use super::round::{extend, path_text};
use super::{Team, int_option, option_text, path_of, role, text_field, workers_mut};
use crate::cli::Invocation;
use crate::commands::records::{flag, task};
use crate::context::Ctx;
use crate::error::Failure;
use crate::git;
use crate::json::{Object, Text, Value};
use crate::markers;
use crate::object;
use crate::pytext;
use crate::records;
use crate::schema::{self, effort_levels, model_ok};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Every agent kind `spawn` launches, sorted.
pub const AGENTS: [&str; 6] = ["agy", "claude", "codex", "copilot", "grok", "pi"];
/// Kinds that may seat a read-only role; pi is developer-only.
pub const READ_ONLY_AGENTS: [&str; 5] = ["agy", "claude", "codex", "copilot", "grok"];
/// Kinds with no default model: `--model <provider>/<id>` names one and the footer must show it.
pub const MODEL_REQUIRED_AGENTS: [&str; 1] = ["pi"];
/// Kinds whose first Enter can be dropped while they load startup state.
pub const SUBMIT_VERIFIED_AGENTS: [&str; 1] = ["copilot"];
/// A judge rules at this effort or above; no flag lowers it.
pub const JUDGE_EFFORT_FLOOR: &str = "high";
/// An architect runs on a named model at this effort or above.
pub const ARCHITECT_EFFORT_FLOOR: &str = "high";
/// The providers a pi worker may run on: local model servers only, never a
/// metered API (state-schema.md Worker Environment). `ollama` is the one the
/// docs and tests name; the rest are the installed pi's custom providers whose
/// endpoint is on loopback. Every pi built-in provider is hosted and absent.
pub const PI_LOCAL_PROVIDERS: [&str; 7] = [
    "ollama", "omlx", "rec", "splash", "unsloth", "mtplx", "inferd",
];

/// Cloud credential variables pi's bundled AWS and Google SDKs read; a pi
/// worker starts without them as well as without [`WORKER_UNSET_ENV`].
pub const PI_UNSET_ENV: [&str; 21] = [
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
];

/// A pi `--model`'s provider, the text before its first `/`, when it is one of [`PI_LOCAL_PROVIDERS`].
pub fn pi_local(model: &Text) -> bool {
    let text = model.to_lossy();
    text.split_once('/')
        .is_some_and(|(provider, _)| PI_LOCAL_PROVIDERS.contains(&provider))
}

/// API-key and cloud-billing variables every worker starts without, whatever
/// its kind or mode: agents run on the operator's subscriptions (state-schema.md
/// Worker Environment).
pub const WORKER_UNSET_ENV: [&str; 54] = [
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
];

/// `<family>` or `<family>-<n>`, the whole role.
pub fn family_role(role: &str, family: &str) -> bool {
    role == family
        || role.strip_prefix(family).is_some_and(|rest| {
            rest.strip_prefix('-')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

pub fn judge_role(role: &str) -> bool {
    family_role(role, "judge")
}

fn adviser_role(role: &str) -> bool {
    family_role(role, "design") || family_role(role, "architect")
}

/// The agent's argv: its executable, model and effort flags (`team.py` `AGENTS`).
fn agent_argv(agent: &str, model: Option<&Text>, effort: Option<&Text>) -> Vec<Text> {
    let (model_flag, effort_flag): (&[&str], &[&str]) = match agent {
        "claude" => (&["--model"], &["--effort"]),
        "codex" => (&["-m"], &["-c"]),
        "copilot" if model.and_then(Text::as_str) == Some("fusion") => {
            (&["--model"], &["--fusion-tier"])
        }
        "grok" | "copilot" => (&["--model"], &["--reasoning-effort"]),
        "agy" => (&["--model"], &["--effort"]),
        _ => (&["--model"], &["--thinking"]),
    };
    let mut argv = vec![Text::from(agent)];
    if let Some(model) = model.filter(|m| !m.is_empty()) {
        argv.extend(model_flag.iter().map(|f| Text::from(*f)));
        argv.push(model.clone());
    }
    if let Some(effort) = effort.filter(|e| !e.is_empty()) {
        argv.extend(effort_flag.iter().map(|f| Text::from(*f)));
        if agent == "codex" {
            argv.push(pytext::concat(&[
                &Text::from("model_reasoning_effort="),
                effort,
            ]));
        } else {
            argv.push(effort.clone());
        }
    }
    argv
}

/// Per-agent flags that turn off approval prompts (`ALLOW_ALL_FLAGS`).
fn allow_all_flags(agent: &str) -> &'static [&'static str] {
    match agent {
        "claude" => &["--permission-mode", "bypassPermissions"],
        "codex" => &["--dangerously-bypass-approvals-and-sandbox"],
        "grok" => &["--always-approve"],
        "agy" => &["--dangerously-skip-permissions"],
        "copilot" => &["--allow-all-tools", "--allow-all-paths", "--no-ask-user"],
        "pi" => &["--approve"],
        _ => &[],
    }
}

/// Ask-first flags for `--safe`, appended after the model and effort flags. `None` refuses the kind.
/// A kind returns flags only after a live check shows them beating a bypass config.
pub(crate) fn safe_flags(agent: &str) -> Option<&'static [&'static str]> {
    match agent {
        // Live check 2026-12-10: this flag beats a bypass `defaultMode`.
        // `default` parses but is not in claude `--help` choices; `manual` is.
        "claude" => Some(&["--permission-mode", "default"]),
        // Live check 2026-12-11: beats `permission_mode = "always-approve"` in config.
        "grok" => Some(&["--permission-mode", "default"]),
        // Live check 2026-12-11: beats `approval_policy = "never"` and `danger-full-access` in config.
        // `on-request` asks only for work outside the workspace sandbox; 0.174.0 has no `untrusted`.
        "codex" => Some(&[
            "--ask-for-approval",
            "on-request",
            "--sandbox",
            "workspace-write",
        ]),
        _ => None,
    }
}

fn safe_refusal(agent: &str) -> Failure {
    let why = match agent {
        "agy" => {
            "agy --help lists --dangerously-skip-permissions and --mode accept-edits, auto, plan, and no ask-first mode"
        }
        "pi" => {
            "pi --help lists --approve and --no-approve for project-local files and no ask-first mode"
        }
        "copilot" => {
            "copilot --help lists no ask-first mode, and defaultPermissionMode allow-all or an inherited COPILOT_ALLOW_ALL bypasses prompts"
        }
        _ => "its --help lists no ask-first mode",
    };
    Failure::Usage(format!(
        "{agent} cannot take --safe: {why}. Spawn {agent} without --safe, or use claude, grok or codex"
    ))
}

/// Which permission flags `launch` reports.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    AllowAll,
    AskFirst,
    /// A worker recorded before schema 13 whose mode was not allow-all.
    Legacy,
}

/// The agent's argv, then its permission flags for `mode`.
/// `Legacy` adds none: that is what a plugin before version 13 launched.
pub fn launch_argv(
    agent: &str,
    model: Option<&Text>,
    effort: Option<&Text>,
    mode: LaunchMode,
) -> Vec<Text> {
    let mut argv = agent_argv(agent, model, effort);
    let flags: &[&str] = match mode {
        LaunchMode::AllowAll => allow_all_flags(agent),
        LaunchMode::AskFirst => safe_flags(agent).unwrap_or(&[]),
        LaunchMode::Legacy => &[],
    };
    argv.extend(flags.iter().map(|f| Text::from(*f)));
    argv
}

fn launch_mode_of(held: &Object) -> Option<LaunchMode> {
    match held.get("launch_mode").and_then(Value::as_str) {
        Some(schema::LAUNCH_ALLOW_ALL) => Some(LaunchMode::AllowAll),
        Some(schema::LAUNCH_ASK_FIRST) => Some(LaunchMode::AskFirst),
        Some(schema::LAUNCH_LEGACY) => Some(LaunchMode::Legacy),
        _ => None,
    }
}

/// `team.py` `worker_env` and `launch_env`: `env`, the billing variables
/// removed (pi's cloud credentials too), the team markers, and copilot's allow-all variable.
pub fn worker_env(task: &str, role: &str, agent: &str, allow_all: bool) -> Vec<Text> {
    let mut argv = vec![Text::from("env")];
    let pi_only: &[&str] = if agent == "pi" { &PI_UNSET_ENV } else { &[] };
    for name in WORKER_UNSET_ENV.iter().chain(pi_only) {
        argv.push(Text::from("-u"));
        argv.push(Text::from(*name));
    }
    argv.push(Text::from(format!("REX_TEAM_TASK={task}")));
    argv.push(Text::from(format!("REX_TEAM_ROLE={role}")));
    if allow_all && agent == "copilot" {
        argv.push(Text::from("COPILOT_ALLOW_ALL=true"));
    }
    argv
}

const FUSION_TIERS: &[&str] = &["standard", "high", "max"];

fn launch_levels(agent: &str, model: Option<&str>) -> &'static [&'static str] {
    if agent == "copilot" && model == Some("fusion") {
        FUSION_TIERS
    } else {
        effort_levels(agent)
    }
}

fn floor_usage(what: &str, floor: &str, agent: &str, levels: &[&str]) -> Failure {
    let at = levels.iter().position(|l| *l == floor).unwrap_or(0);
    Failure::Usage(format!(
        "{what} runs at effort {floor} or above on {agent}: pass `--effort` as one of {}",
        levels[at..].join(", ")
    ))
}

/// Whether `effort` is one of `agent`'s levels at or above `floor`.
fn at_floor(levels: &[&str], effort: Option<&Value>, floor: &str) -> bool {
    let floor_at = levels.iter().position(|l| *l == floor).unwrap_or(0);
    effort
        .and_then(Value::as_str)
        .and_then(|e| levels.iter().position(|l| *l == e))
        .is_some_and(|at| at >= floor_at)
}

/// `team spawn`.
pub fn spawn(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let role = role(invocation);
    if !crate::schema::valid_name(&role) {
        return Err(Failure::Usage(
            "role must match [a-z][a-z0-9-]{0,30}".to_string(),
        ));
    }
    let agent = invocation
        .text("--agent")
        .map(|a| a.to_string_lossy().into_owned())
        .unwrap_or_default();
    let Some(agent) = AGENTS.iter().find(|a| **a == agent).copied() else {
        return Err(Failure::Usage(format!(
            "agent must be one of {}",
            AGENTS.join(", ")
        )));
    };
    let model = option_text(invocation, "--model");
    let effort = option_text(invocation, "--effort");
    let reference = option_text(invocation, "--ref");
    let read_only = flag(invocation, "--read-only");
    let safe = flag(invocation, "--safe");
    // Before the held-worker check: a kind `safe_flags` refuses cannot reconnect under `--safe`.
    if safe && safe_flags(agent).is_none() {
        return Err(safe_refusal(agent));
    }
    let timeout = int_option(invocation, "--timeout");
    let given = |t: &Option<Text>| t.as_ref().filter(|t| !t.is_empty()).cloned();
    if MODEL_REQUIRED_AGENTS.contains(&agent) && !given(&model).is_some_and(|m| model_ok(agent, &m))
    {
        return Err(Failure::Usage(format!(
            "{agent} has no default model: pass `--model` as `<provider>/<id>`"
        )));
    }
    // Subscription only: pi never runs on a hosted, metered provider.
    if agent == "pi" && !given(&model).is_some_and(|m| pi_local(&m)) {
        return Err(Failure::Usage(format!(
            "pi runs only on a local model, never a metered API: pass `--model` with one of the providers {} (`PI_LOCAL_PROVIDERS` in rexlead/src/commands/session/spawn.rs)",
            PI_LOCAL_PROVIDERS.join(", ")
        )));
    }
    if read_only && !READ_ONLY_AGENTS.contains(&agent) {
        return Err(Failure::Usage(format!(
            "{agent} seats a developer only: spawn a read-only role with one of {}",
            READ_ONLY_AGENTS.join(", ")
        )));
    }
    let levels = launch_levels(agent, model.as_ref().and_then(Text::as_str));
    if levels == FUSION_TIERS
        && effort
            .as_ref()
            .is_some_and(|e| !levels.contains(&e.as_str().unwrap_or_default()))
    {
        return Err(Failure::Usage(
            "Copilot Fusion requires --effort standard, high or max when specified".to_string(),
        ));
    }
    let effort_value = effort.clone().map(Value::Str);
    if judge_role(&role) && !at_floor(levels, effort_value.as_ref(), JUDGE_EFFORT_FLOOR) {
        return Err(floor_usage("a judge", JUDGE_EFFORT_FLOOR, agent, levels));
    }
    if adviser_role(&role) && !read_only {
        return Err(Failure::Usage(format!(
            "{role} advises and edits nothing: spawn it with `--read-only` and `--ref <sha>`"
        )));
    }
    if family_role(&role, "architect") {
        if given(&model).is_none() {
            return Err(Failure::Usage("an architect runs on a model you name: pass `--model` (`references/advisory-roles.md` Tier names the pick)".to_string()));
        }
        if !at_floor(levels, effort_value.as_ref(), ARCHITECT_EFFORT_FLOOR) {
            return Err(floor_usage(
                "an architect",
                ARCHITECT_EFFORT_FLOOR,
                agent,
                levels,
            ));
        }
    }
    let team = Team::new(ctx);
    let record = ctx.store.load(&task, true)?;
    let session = text_field(&record, "session")?;
    if let Some(held) = records::workers(&record)
        .get(&role)
        .and_then(Value::as_object)
    {
        return reconnect(
            &team,
            &record,
            &task,
            &role,
            agent,
            held,
            model.as_ref(),
            effort.as_ref(),
            safe,
            read_only,
            reference.as_ref(),
        );
    }
    let writers: Vec<&str> = records::workers(&record)
        .iter()
        .filter_map(|(_, w)| w.as_object())
        .filter(|w| records::is_writer(w))
        .filter_map(|w| w.get("agent").and_then(Value::as_str))
        .collect();
    if read_only && writers.contains(&agent) {
        let free: Vec<&str> = READ_ONLY_AGENTS
            .iter()
            .copied()
            .filter(|k| !writers.contains(k))
            .collect();
        return Err(Failure::team(
            "not_independent",
            format!(
                "the developer is a {agent} agent; spawn the reviewer with a different `--agent` ({})",
                free.join(", ")
            ),
        ));
    }
    let repo = path_of(&text_field(&record, "repo")?)?;
    let repo_name = repo
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    let path = ctx
        .worktrees
        .join(&repo_name)
        .join(format!("{task}-{role}"));
    let start = match given(&reference) {
        Some(reference) => os_arg(&reference)?,
        None => os_arg(&text_field(&record, "base")?)?,
    };
    let rev: [OsString; 2] = ["rev-parse".into(), start];
    let mut commit = git::git(&repo, &rev)?;
    let branch = (!read_only).then(|| format!("team/{task}-{role}"));
    let created = provision(&repo, &path, branch.as_deref(), &commit)?;
    if branch.is_some() && !created.1 {
        // The branch pre-dates this call: kept work, whether or not its worktree survived.
        match align_kept(&path, &commit, reference.is_some()) {
            Ok(at) => commit = at,
            Err(failure) => {
                if let Err(undo) = unprovision(&repo, &path, branch.as_deref(), created.0, false) {
                    return Err(with_note(
                        failure,
                        &format!("cleanup also failed: {}", undo.message()),
                    ));
                }
                return Err(failure);
            }
        }
    }
    let label = format!("{task}-{role}");
    let allow_all = !safe;
    // `--safe` reaches here only for a kind `safe_flags` names.
    let mode = if allow_all {
        LaunchMode::AllowAll
    } else {
        LaunchMode::AskFirst
    };
    let launch_mode = if allow_all {
        schema::LAUNCH_ALLOW_ALL
    } else {
        schema::LAUNCH_ASK_FIRST
    };
    let mut argv = worker_env(&task, &role, agent, allow_all);
    argv.extend(launch_argv(agent, model.as_ref(), effort.as_ref(), mode));
    let argv: Vec<OsString> = argv.iter().map(os_arg).collect::<Result<_, _>>()?;
    let cwd = path.clone().into_os_string();
    let (window, block) = match team.rex.launch(&session, &label, &cwd, &argv) {
        Ok(launched) => launched,
        Err(
            err @ RexError::Failed {
                timed_out: false, ..
            },
        ) => {
            // Refused: no tab opened, so what this call created goes.
            let message = err.message();
            if let Err(undo) = unprovision(&repo, &path, branch.as_deref(), created.0, created.1) {
                // The launch failure stays the cause; the message names what is left behind.
                return Err(Failure::Rex(format!(
                    "{message} (cleanup also failed: {})",
                    undo.message()
                )));
            }
            return Err(err.into());
        }
        Err(err) => {
            // No answer, or one that cannot be read: an allow-all tab may be running in the worktree, which stays.
            return Err(Failure::Rex(format!(
                "{} — {}",
                err.cause(),
                running_tab(&label, &session, &path)
            )));
        }
    };
    let worker = object! {
        "agent" => agent,
        "model" => model.clone(),
        "effort" => effort.clone(),
        "allow_all" => allow_all,
        "launch_mode" => launch_mode,
        "window" => window,
        "block" => block.clone(),
        "worktree" => path_text(&path),
        "branch" => branch.clone(),
        "commit" => commit.clone(),
        "dispatches" => Vec::<Value>::new(),
        "check" => Value::Null,
    };
    // Only a save can fail with the record already naming this worker; a failed lock or load wrote nothing.
    let mut saving = false;
    let seated = (|| -> Result<Object, Failure> {
        let lock = ctx.store.lock(&task, true)?;
        let mut record = ctx.store.load(&task, true)?;
        if records::workers(&record).contains_key(&role) {
            // Another spawn of this role finished first: this launch is the orphan.
            return Err(Failure::team(
                "role_taken",
                format!(
                    "task {task} gained a {role} worker while this one started — `team down --task {task} --role {role}` closes the recorded one; close the tab {task}-{role} this spawn opened by hand"
                ),
            ));
        }
        workers_mut(&mut record)?.insert(role.as_str(), worker);
        saving = true;
        ctx.store.save(&record, &lock)?;
        Ok(record)
    })();
    let record = match seated {
        Ok(record) => record,
        Err(failure @ Failure::Team { .. }) if failure.code() == "role_taken" => {
            return Err(failure);
        }
        Err(failure) => {
            // A save can fail after its rename landed: only a record read back without this launch lets it go.
            if saving {
                match ctx.store.load(&task, true) {
                    Ok(record)
                        if records::workers(&record)
                            .get(role.as_str())
                            .and_then(Value::as_object)
                            .and_then(|w| w.get("block"))
                            == Some(&Value::Str(block.clone())) =>
                    {
                        return Err(with_note(
                            failure,
                            &format!(
                                "the record names this worker: tab {label} and its worktree stay — `team status --task {task}` shows it"
                            ),
                        ));
                    }
                    Ok(_) => {}
                    Err(reload) => {
                        return Err(with_note(
                            failure,
                            &format!(
                                "the record could not be read back ({}), so whether it names this worker is unknown: tab {label} in session {} and its worktree {} stay — once `team status --task {task}` reads, `team down --task {task} --role {role}` closes a recorded worker; otherwise close the tab by hand",
                                Failure::from(reload).message(),
                                session.to_lossy(),
                                path.display()
                            ),
                        ));
                    }
                }
            }
            // The tab runs with no record: close it, and only then remove what this call created.
            let undo = match team.rex.close(&session, &block) {
                Ok(()) => unprovision(&repo, &path, branch.as_deref(), created.0, created.1)
                    .err()
                    .map(|undo| undo.message()),
                Err(err) => Some(format!(
                    "closing it failed ({}) — {}",
                    err.cause(),
                    running_tab(&label, &session, &path)
                )),
            };
            return Err(match undo {
                Some(undo) => with_note(failure, &format!("cleanup also failed: {undo}")),
                None => failure,
            });
        }
    };
    // A terminal that spawns is leading a round, whether or not an earlier `down` released its marker.
    markers::mark_lead(ctx);
    let tab = team.label(&record, &role, None)?;
    let mut ready_state = |r: Option<&Object>| {
        r.is_some_and(|r| {
            !r.is_empty()
                && r.get("state")
                    .and_then(Value::as_str)
                    .is_some_and(|s| READY.contains(&s) || s == "error")
        })
    };
    let ready = match team
        .rex
        .wait_status(&session, &block, &mut ready_state, timeout as f64)
    {
        Ok(ready) => ready.unwrap_or_default(),
        Err(RexError::Timeout(_)) => {
            return Err(Failure::team(
                "not_ready",
                format!(
                    "{agent} in tab {label} reported no ready prompt within {timeout}s — answer its startup dialog there (trust the repository once), then `team status --task {task}` shows it idle"
                ),
            ));
        }
        Err(err) => return Err(err.into()),
    };
    let state = ready.get("state").cloned().unwrap_or(Value::Null);
    if state.as_str() == Some("error") {
        return Err(Failure::team(
            "agent_failed",
            format!(
                "{agent} in tab {label} failed at startup — read the error there and fix the agent (login, install, flags), then `team down --task {task} --role {role}` and spawn again"
            ),
        ));
    }
    if MODEL_REQUIRED_AGENTS.contains(&agent) {
        let model = model.clone().unwrap_or_else(|| Text::from(""));
        if let Err(failure) = confirm_model(
            &team,
            &session,
            &block,
            agent,
            &model,
            &label,
            "spawn again (this spawn closed the tab and removed what it created)",
        ) {
            return Err(unseat(
                ctx, &team, &task, &role, &session, &block, &repo, &path, &branch, created, failure,
            ));
        }
    }
    let mut out = object! {
        "task" => task,
        "role" => role,
        "block" => block,
        "worktree" => path_text(&path),
        "branch" => branch,
        "commit" => commit,
        "state" => state,
        "reused" => false,
        "launch" => texts(launch_argv(agent, model.as_ref(), effort.as_ref(), mode)),
    };
    extend(&mut out, tab);
    Ok(out)
}

fn texts(argv: Vec<Text>) -> Value {
    Value::Array(argv.into_iter().map(Value::Str).collect())
}

/// What the lead does about a tab that may run with no record.
fn running_tab(label: &str, session: &Text, path: &Path) -> String {
    format!(
        "tab {label} may be running in session {} with no record: close it by hand, then spawn again; its worktree {} is kept",
        session.to_lossy(),
        path.display()
    )
}

/// `failure` with `note` added to the message it reports, its code kept.
fn with_note(failure: Failure, note: &str) -> Failure {
    match failure {
        Failure::Team { code, message } => Failure::Team {
            code,
            message: format!("{message} ({note})"),
        },
        Failure::Rex(message) => Failure::Rex(format!("{message} ({note})")),
        Failure::Usage(message) => Failure::Usage(format!("{message} ({note})")),
        Failure::Io { class, strerror } => Failure::Io {
            class,
            strerror: format!("{strerror} ({note})"),
        },
        // The class is the only text an internal failure carries; its code and advice stay.
        Failure::Internal { class } => Failure::Internal {
            class: format!("{class}; {note}"),
        },
    }
}

/// A worker on the wrong model must not stay seated: each undo step runs
/// whether or not the one before it failed. Returns the failure to report.
// Each argument is one part of the half-made seat being undone, held by `command` as a separate local.
#[allow(clippy::too_many_arguments)]
fn unseat(
    ctx: &Ctx,
    team: &Team<'_>,
    task: &str,
    role: &str,
    session: &Text,
    block: &Text,
    repo: &Path,
    path: &Path,
    branch: &Option<String>,
    created: (bool, bool),
    failure: Failure,
) -> Failure {
    let mut failures: Vec<String> = Vec::new();
    // No undo step replaces `failure`: each one that fails is named beside it.
    if let Err(err) = team.rex.close(session, block) {
        failures.push(format!("closing tab {task}-{role}: {}", err.cause()));
    }
    // Whether the recorded worker is still this call's: a `down` and a new `spawn` may have replaced it.
    let seated = (|| -> Result<bool, Failure> {
        let lock = ctx.store.lock(task, true)?;
        let mut record = ctx.store.load(task, true)?;
        let seated = records::workers(&record)
            .get(role)
            .and_then(Value::as_object)
            .and_then(|w| w.get("block"))
            == Some(&Value::Str(block.clone()));
        if seated {
            workers_mut(&mut record)?.remove(role);
            ctx.store.save(&record, &lock)?;
        }
        Ok(seated)
    })();
    let seated = match seated {
        Ok(seated) => seated,
        Err(err @ (Failure::Team { .. } | Failure::Io { .. })) => {
            failures.push(err.message());
            true
        }
        // A record that cannot be read for another reason: what it seats is unknown, so its worktree stays.
        Err(other) => {
            failures.push(other.message());
            false
        }
    };
    if seated && let Err(undo) = unprovision(repo, path, branch.as_deref(), created.0, created.1) {
        failures.push(undo.message());
    }
    if failures.is_empty() {
        failure
    } else {
        with_note(
            failure,
            &format!("cleanup also failed: {}", failures.join("; ")),
        )
    }
}

/// A repeated spawn reconnects to the worker it started, at the tier it started with.
// Each argument is one field of the spawn request, compared one by one against the recorded worker.
#[allow(clippy::too_many_arguments)]
fn reconnect(
    team: &Team<'_>,
    record: &Object,
    task: &str,
    role: &str,
    agent: &str,
    held: &Object,
    model: Option<&Text>,
    effort: Option<&Text>,
    safe: bool,
    read_only: bool,
    reference: Option<&Text>,
) -> Result<Value, Failure> {
    let workers = records::workers(record);
    if adviser_role(role)
        && let Some(branch) = held.get("branch").filter(|b| b.truthy())
    {
        // A schema-12 record may hold a writer under an adviser's name; an adviser never reuses one.
        let family = role.split('-').next().unwrap_or(role);
        let fresh = (2..)
            .map(|n| format!("{family}-{n}"))
            .find(|name| !workers.contains_key(name))
            .unwrap_or_default();
        return Err(Failure::team(
            "role_taken",
            format!(
                "{role} holds a writer worktree on branch {}, not a read-only adviser — `team down --task {task} --role {role}` closes it (its worktree stays), then spawn the adviser as `{fresh}`",
                pytext::str_value(branch).to_lossy()
            ),
        ));
    }
    let session = text_field(record, "session")?;
    let held_agent = held
        .get("agent")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let block = text_field(held, "block")?;
    if held_agent == agent && team.rex.live_blocks(&session)?.contains(&block.to_lossy()) {
        for (flag, asked, had) in [
            ("--model", model, held.get("model")),
            ("--effort", effort, held.get("effort")),
        ] {
            let had_text = had.and_then(Value::as_text);
            if let Some(asked) = asked
                && had_text != Some(asked)
            {
                let shown = match had {
                    Some(v) if v.truthy() => pytext::str_value(v).to_lossy(),
                    _ => "its default".to_string(),
                };
                return Err(Failure::team(
                    "tier_mismatch",
                    format!(
                        "{role} was started with {flag} {shown}, not {} — `team down --task {task} --role {role}`, then spawn again",
                        asked.to_lossy()
                    ),
                ));
            }
        }
        if read_only == records::is_writer(held) {
            let (held_is, asked_is) = if read_only {
                ("a writer", "read-only")
            } else {
                ("read-only", "a writer")
            };
            return Err(Failure::team(
                "tier_mismatch",
                format!(
                    "{role} is {held_is}, not {asked_is} — `team down --task {task} --role {role}`, then spawn again"
                ),
            ));
        }
        if let Some(asked) = reference.filter(|r| !r.is_empty()) {
            // Resolve the ref as a fresh spawn does, so a branch or tag is compared by the commit it names now.
            let repo = path_of(&text_field(record, "repo")?)?;
            let rev: [OsString; 2] = ["rev-parse".into(), os_arg(asked)?];
            let now = git::git(&repo, &rev)?;
            let had = held.get("commit").and_then(Value::as_text);
            if had.map(|h| h.to_lossy()).as_deref() != Some(now.as_str()) {
                return Err(Failure::team(
                    "tier_mismatch",
                    format!(
                        "{role} is checked out at {}, not {} — `team down --task {task} --role {role}`, then spawn again at the new commit",
                        had.map(Text::to_lossy).unwrap_or_default(),
                        now
                    ),
                ));
            }
        }
        let Some(mode) = launch_mode_of(held) else {
            return Err(Failure::team(
                "state_corrupt",
                format!(
                    "worker {role} field launch_mode is missing or not allow-all, ask-first or legacy — restore the task record, or `team down --task {task} --role {role}` and spawn again"
                ),
            ));
        };
        if safe && matches!(mode, LaunchMode::AllowAll) {
            return Err(Failure::team(
                "tier_mismatch",
                format!(
                    "{role} was started in allow-all mode — `team down --task {task} --role {role}`, then spawn again with `--safe`"
                ),
            ));
        }
        if safe && matches!(mode, LaunchMode::Legacy) {
            return Err(Failure::team(
                "tier_mismatch",
                format!(
                    "{role} was started by an earlier plugin version with unknown prompts — `team down --task {task} --role {role}`, then spawn again with `--safe`"
                ),
            ));
        }
        let levels = launch_levels(agent, held.get("model").and_then(Value::as_str));
        if levels == FUSION_TIERS
            && held
                .get("effort")
                .is_some_and(|e| e.truthy() && !levels.contains(&e.as_str().unwrap_or_default()))
        {
            return Err(Failure::team(
                "tier_mismatch",
                format!(
                    "{role} has an unsupported Fusion tier. Close the seat and spawn with standard, high or max"
                ),
            ));
        }
        if judge_role(role) && !at_floor(levels, held.get("effort"), JUDGE_EFFORT_FLOOR) {
            return Err(Failure::team(
                "tier_mismatch",
                format!(
                    "{role} was started below the judge effort floor — `team down --task {task} --role {role}`, then spawn again with `--effort`"
                ),
            ));
        }
        markers::mark_lead(team.ctx);
        let state = team
            .rex
            .status(&session, &block)?
            .and_then(|s| s.get("state").cloned())
            .unwrap_or(Value::Null);
        let held_text = |name: &str| held.get(name).and_then(Value::as_text).cloned();
        return Ok(object! {
            "task" => task,
            "role" => role,
            "block" => block,
            "worktree" => held.get("worktree").cloned().unwrap_or(Value::Null),
            "branch" => held.get("branch").cloned().unwrap_or(Value::Null),
            "commit" => held.get("commit").cloned().unwrap_or(Value::Null),
            "state" => state,
            "reused" => true,
            "launch" => texts(launch_argv(agent, held_text("model").as_ref(), held_text("effort").as_ref(), mode)),
        });
    }
    Err(Failure::team(
        "role_taken",
        format!(
            "task {task} has a {held_agent} {role} worker whose tab is gone or differs — `team down --task {task} --role {role}`, then spawn again"
        ),
    ))
}

/// Fail closed unless the tab's footer names the requested model: an agent
/// that cannot start it falls back to its settings default.
pub fn confirm_model(
    team: &Team<'_>,
    session: &Text,
    block: &Text,
    agent: &str,
    model: &Text,
    label: &str,
    remedy: &str,
) -> Result<(), Failure> {
    let model_text = model.to_lossy();
    let mut wanted: &str = model_text.split_once('/').map_or("", |(_, id)| id);
    if let Some((head, level)) = wanted.rsplit_once(':')
        && !head.is_empty()
        && effort_levels(agent).contains(&level)
    {
        // `<id>:<thinking>`; an Ollama tag such as `:27b` is part of the id.
        wanted = head;
    }
    let last = wanted.rsplit('/').next().unwrap_or_default();
    let words = ascii_words(&last.to_lowercase());
    let timings = team.seams.timings;
    let deadline = Instant::now() + duration(timings.model_confirm_sec);
    loop {
        let screen = match team.rex.capture(session, block) {
            Ok(screen) => screen,
            Err(RexError::Other(failure)) => return Err(failure),
            Err(err) => {
                // No verdict is a refusal, never a pass.
                return Err(Failure::team(
                    "model_mismatch",
                    format!(
                        "{agent} in tab {label} could not be read to confirm {model_text}: {} — {remedy}",
                        err.message()
                    ),
                ));
            }
        };
        let lines: Vec<&str> = pytext::splitlines(&screen)
            .into_iter()
            .filter(|l| !pytext::strip(l).is_empty())
            .collect();
        // The model field: before the tab label and the stats.
        let field = lines
            .last()
            .map(|l| l.split('│').next().unwrap_or_default().to_lowercase())
            .unwrap_or_default();
        if !words.is_empty() && ascii_words(&without_parenthetical(pytext::strip(&field))) == words
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(duration(timings.model_confirm_poll_sec));
    }
    Err(Failure::team(
        "model_mismatch",
        format!(
            "{agent} in tab {label} is not running {model_text} (its footer shows another model or none) — start the model's server, then {remedy}"
        ),
    ))
}

/// `re.findall(r"[a-z0-9]+", text)`.
fn ascii_words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// `re.sub(r"\s*\([^)]*\)\s*$", "", text)` on a stripped text: a trailing parenthetical removed.
fn without_parenthetical(text: &str) -> String {
    let Some(body) = text.strip_suffix(')') else {
        return text.to_string();
    };
    let after = body.rfind(')').map_or(0, |i| i + 1);
    let Some(open) = body[after..].find('(').map(|i| i + after) else {
        return text.to_string();
    };
    text[..open]
        .trim_end_matches(|c: char| pytext::is_space(u32::from(c)))
        .to_string()
}

/// `team.py` `Team._align_kept`: a kept writer worktree keeps its work.
/// Returns the commit it is really at; a requested `--ref` ahead of it moves
/// it only by a fast-forward of a clean tree.
fn align_kept(path: &Path, commit: &str, asked: bool) -> Result<String, Failure> {
    let head = git::git(path, &["rev-parse", "HEAD"])?;
    if !asked || head == commit {
        return Ok(head);
    }
    let clean = git::git(path, &["status", "--porcelain"])?.is_empty();
    let verdict = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["merge-base", "--is-ancestor", &head, commit])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()?;
    let ancestor = match verdict.code() {
        Some(0) => true,
        Some(1) => false,
        _ => {
            return Err(Failure::team(
                "git_failed",
                format!(
                    "`git merge-base --is-ancestor` failed in {} — check the repository path, permissions and Git configuration, then retry",
                    path.display()
                ),
            ));
        }
    };
    if !(clean && ancestor) {
        return Err(Failure::team(
            "worktree_conflict",
            format!(
                "{} is a kept worktree at {} with its own work, not at the requested ref {} — spawn without `--ref` to keep working on it, or merge the ref into the branch yourself first",
                path.display(),
                prefix(&head, 12),
                prefix(commit, 12)
            ),
        ));
    }
    git::git(path, &["merge", "--ff-only", commit])?;
    Ok(commit.to_string())
}

fn prefix(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// `team.py` `Team._provision`: create the worker's worktree, or adopt the
/// one an interrupted spawn left at `path`. Returns `(worktree, branch)` this call created.
fn provision(
    repo: &Path,
    path: &Path,
    branch: Option<&str>,
    commit: &str,
) -> Result<(bool, bool), Failure> {
    let listing = git::git(repo, &["worktree", "list", "--porcelain"])?;
    if let Some(entry) = git::worktree_entry(&listing, path) {
        let lines = pytext::splitlines(entry);
        let on_branch = match branch {
            Some(branch) => lines.contains(&format!("branch refs/heads/{branch}").as_str()),
            None => lines.contains(&"detached"),
        };
        let at_commit = branch.is_some() || lines.contains(&format!("HEAD {commit}").as_str());
        if on_branch && at_commit {
            return Ok((false, false));
        }
        return Err(Failure::team(
            "worktree_conflict",
            format!(
                "{} is already a worktree on another branch or commit — remove it with `git worktree remove {}` or use another role name",
                path.display(),
                path.display()
            ),
        ));
    }
    // Anything at the path, a dangling symlink included, is never adopted or replaced.
    if path.symlink_metadata().is_ok() {
        return Err(Failure::team(
            "worktree_conflict",
            format!(
                "{} exists but is not a worktree of {} — move it away or use another role name",
                path.display(),
                repo.display()
            ),
        ));
    }
    let target = path.as_os_str();
    let Some(branch) = branch else {
        git::git(
            repo,
            &[
                "worktree".as_ref(),
                "add".as_ref(),
                "--detach".as_ref(),
                target,
                commit.as_ref(),
            ],
        )?;
        return Ok((true, false));
    };
    if !git::git(repo, &["branch", "--list", branch])?.is_empty() {
        git::git(
            repo,
            &["worktree".as_ref(), "add".as_ref(), target, branch.as_ref()],
        )?;
        return Ok((true, false));
    }
    git::git(
        repo,
        &[
            "worktree".as_ref(),
            "add".as_ref(),
            "-b".as_ref(),
            branch.as_ref(),
            target,
            commit.as_ref(),
        ],
    )?;
    Ok((true, true))
}

/// `team.py` `Team._unprovision`: undo only what this spawn created, before any work landed in it.
fn unprovision(
    repo: &Path,
    path: &Path,
    branch: Option<&str>,
    created_worktree: bool,
    created_branch: bool,
) -> Result<(), Failure> {
    if created_worktree {
        git::git(
            repo,
            &["worktree".as_ref(), "remove".as_ref(), path.as_os_str()],
        )?;
    }
    if created_branch && let Some(branch) = branch {
        git::git(repo, &["branch", "-d", branch])?;
    }
    Ok(())
}

/// Where a worker's checkout lives: `~/.worktrees/<repo>/<task>-<role>`.
pub fn worktree_path(ctx: &Ctx, repo: &Path, task: &str, role: &str) -> PathBuf {
    let name = repo
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    ctx.worktrees.join(name).join(format!("{task}-{role}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_keeps_an_internal_failure_internal_with_its_advice() {
        let noted = with_note(Failure::internal("KeyError"), "cleanup also failed: x");
        assert_eq!(noted.code(), "internal_error");
        assert_eq!(
            noted.message(),
            "team failed unexpectedly (KeyError; cleanup also failed: x) — rerun the same command; if it repeats, report it with the command"
        );
    }

    #[test]
    fn a_trailing_parenthetical_is_dropped_as_the_regex_drops_it() {
        assert_eq!(without_parenthetical("flint (rec)"), "flint");
        assert_eq!(
            without_parenthetical("claude haiku 4.5 (latest)"),
            "claude haiku 4.5"
        );
        assert_eq!(without_parenthetical("a (b) c (d)"), "a (b) c");
        assert_eq!(without_parenthetical("a (b (c)"), "a");
        assert_eq!(without_parenthetical("plain"), "plain");
        assert_eq!(ascii_words("gpt-5-mini"), ["gpt", "5", "mini"]);
    }

    #[test]
    fn the_unset_list_matches_the_python_launcher() {
        assert_eq!(WORKER_UNSET_ENV.len(), 54);
        let argv = worker_env("t1", "dev", "copilot", true);
        assert_eq!(argv[0], *"env");
        assert_eq!(argv[1], *"-u");
        assert_eq!(argv[argv.len() - 1], *"COPILOT_ALLOW_ALL=true");
        assert_eq!(argv[argv.len() - 2], *"REX_TEAM_ROLE=dev");
    }
}
