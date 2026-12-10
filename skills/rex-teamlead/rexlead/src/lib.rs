//! rexlead: the Rex team lead's `team` command (docs/adr/0047-rexlead-in-rust.md,
//! docs/adr/0049-rexlead-cutover-to-rust.md), run through
//! skills/rex-teamlead/rex-team.sh. It replaced the Python `rexlead` package
//! with the same commands, JSON, exit codes and task records.
//!
//! Contract of [`run`], the CLI behind the `rexlead` binary:
//!   stdout: one JSON object per successful command; help text for `-h/--help`.
//!   stderr: warnings, one per line; on failure, then one
//!           `{"error": {"code": …, "message": …}}` line.
//!   exit  : 0 success or help; 1 failure; 2 `usage_error`.
//!
//! Module map: [`json`], [`pytext`] and [`isotime`] reproduce the Python
//! semantics the records depend on; [`schema`] validates a record,
//! [`store`] reads, migrates, locks and writes it, [`records`] holds the
//! helpers commands share, [`markers`] the lead markers; [`commands`] is the
//! dispatch table; [`board`] and [`hook`] are the board and the Stop gate;
//! [`session_status`] is the session-start team status the binary runs for
//! its one private argument, outside this CLI; [`regular`] reads a record
//! without following a link; [`usage`] reads agent usage from the optional
//! `openusage` CLI.

pub mod board;
pub mod cli;
pub mod commands;
pub mod context;
pub mod error;
pub mod git;
pub mod hook;
pub mod interrupt;
pub mod isotime;
pub mod json;
pub mod markers;
pub mod process;
pub mod pytext;
pub mod records;
pub mod regular;
pub mod schema;
pub mod session_status;
pub mod store;
pub mod usage;

use context::{Ctx, Env};
use error::Failure;
use isotime::Stamp;
use std::ffi::OsString;

/// What one CLI invocation writes and how it exits.
#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs the CLI on `argv` (without the program name) in the process's world.
pub fn run(argv: &[OsString], env: &Env) -> Outcome {
    run_in(argv, env, |rex| Ctx::from_process(env, rex))
}

/// Runs the CLI with a fixed clock and nonce source: the test driver's entry.
pub fn run_with(
    argv: &[OsString],
    env: &Env,
    clock: Box<dyn Fn() -> Stamp>,
    nonce: Box<dyn FnMut() -> String>,
) -> Outcome {
    run_in(argv, env, |rex| Ctx::new(env, rex, clock, nonce))
}

/// Runs the CLI with a fixed clock, nonce source and session seams: the
/// session test suites' entry, with Rex faked at its argv boundary.
pub fn run_with_seams(
    argv: &[OsString],
    env: &Env,
    clock: Box<dyn Fn() -> Stamp>,
    nonce: Box<dyn FnMut() -> String>,
    seams: commands::session::Seams,
) -> Outcome {
    run_in(argv, env, |rex| {
        let mut ctx = Ctx::new(env, rex, clock, nonce);
        if let Some(sync) = seams.directory_sync {
            ctx.store.set_directory_sync(sync);
        }
        ctx.session = Some(seams);
        ctx
    })
}

fn run_in(argv: &[OsString], env: &Env, make: impl FnOnce(OsString) -> Ctx) -> Outcome {
    let rex_default = env
        .get("REX_TEAM_REX_BIN")
        .map_or_else(|| OsString::from("rex"), ToOwned::to_owned);
    let invocation = match cli::parse(argv, rex_default) {
        cli::Parsed::Help(text) => {
            return Outcome {
                code: 0,
                stdout: text,
                stderr: String::new(),
            };
        }
        cli::Parsed::Usage(message) => return failed(&Failure::Usage(message), &[]),
        cli::Parsed::Run(invocation) => invocation,
    };
    if invocation.command.name != "board" {
        let task = invocation.text("--task").unwrap_or_default();
        if !cli::valid_name(task) {
            return failed(
                &Failure::Usage("task must match [a-z][a-z0-9-]{0,30}".to_string()),
                &[],
            );
        }
        // Only `up` creates a record: an existing `lead-*` record keeps working for every other command.
        if invocation.command.name == "up" && !cli::valid_new_task(task) {
            return failed(
                &Failure::Usage(format!(
                    "a new task must not start with `{}`: the lead-marker locks use `lead-<session>.lock` in REX_TEAM_HOME; pick another task id",
                    schema::LEAD_LOCK_PREFIX
                )),
                &[],
            );
        }
    }
    let ctx = make(invocation.rex.clone());
    let result = match commands::find(invocation.command.name) {
        Some(handler) => handler(&ctx, &invocation),
        // Every command the parser accepts has a handler (tests/cli.rs); a gap is a bug.
        None => Err(Failure::internal("KeyError")),
    };
    let warnings = ctx.warnings();
    match result {
        Ok(mut value) => {
            if !warnings.is_empty()
                && let json::Value::Object(o) = &mut value
            {
                o.insert(
                    "warnings",
                    json::Value::Array(
                        warnings
                            .iter()
                            .map(|w| json::Value::str(w.as_str()))
                            .collect(),
                    ),
                );
            }
            Outcome {
                code: 0,
                stdout: json::dumps(&value) + "\n",
                stderr: lines(&warnings),
            }
        }
        Err(failure) => failed(&failure, &warnings),
    }
}

fn lines(warnings: &[String]) -> String {
    warnings.iter().map(|w| format!("{w}\n")).collect()
}

fn failed(failure: &Failure, warnings: &[String]) -> Outcome {
    Outcome {
        code: failure.exit_code(),
        stdout: String::new(),
        stderr: lines(warnings) + &failure.envelope(),
    }
}
