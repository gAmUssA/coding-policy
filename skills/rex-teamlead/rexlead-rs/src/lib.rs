//! rexlead: the Rex team lead's `team` command (docs/adr/0047-rexlead-in-rust.md).
//!
//! Python `rexlead/team.py` is the live implementation and the behavior
//! specification. This crate parses its whole command line, answers usage
//! errors as it does, and runs the commands ported so far
//! ([`commands::find`]); every other command answers `not_ported`.
//!
//! Contract of [`run`], the CLI behind the `rexlead` binary:
//!   stdout: one JSON object per successful command; help text for `-h/--help`.
//!   stderr: warnings, one per line; on failure, then one
//!           `{"error": {"code": …, "message": …}}` line.
//!   exit  : 0 success or help; 1 failure (`not_ported` included); 2 `usage_error`.
//!
//! Module map: [`json`], [`pytext`] and [`isotime`] reproduce the Python
//! semantics the records depend on; [`schema`] validates a record,
//! [`store`] reads, migrates, locks and writes it, [`records`] holds the
//! helpers commands share, [`markers`] the lead markers; [`commands`] is the
//! dispatch table; [`board`] and [`hook`] are the board and the Stop gate.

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
pub mod schema;
pub mod store;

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
    }
    let ctx = make(invocation.rex.clone());
    let result = match commands::find(invocation.command.name) {
        Some(handler) => handler(&ctx, &invocation),
        None => Err(Failure::team(
            "not_ported",
            format!(
                "`team {}` is not ported to the Rust rexlead yet — run it through skills/rex-teamlead/rex-team.sh, which runs the Python implementation",
                invocation.command.name
            ),
        )),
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
