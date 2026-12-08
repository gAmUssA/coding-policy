//! rexlead: the Rex team lead's `team` command (docs/adr/0047-rexlead-in-rust.md).
//!
//! Python `rexlead/team.py` is the live implementation and the behavior
//! specification. This crate parses its whole command line and answers
//! usage errors as it does; every command still answers `not_ported`.
//!
//! Contract of [`run`], the CLI behind the `rexlead` binary:
//!   stdout: help text for `-h/--help`; nothing otherwise.
//!   stderr: one `{"error": {"code": …, "message": …}}` line on failure.
//!   exit  : 0 help; 1 `not_ported`; 2 `usage_error`.

pub mod cli;
pub mod json;

use std::ffi::OsString;

/// What one CLI invocation writes and how it exits.
#[derive(Debug, PartialEq)]
pub struct Outcome {
    pub code: u8,
    pub stdout: String,
    pub stderr: String,
}

/// Runs the CLI on `argv` (without the program name); `rex_default` is
/// `$REX_TEAM_REX_BIN` when set.
pub fn run(argv: &[OsString], rex_default: Option<OsString>) -> Outcome {
    let invocation = match cli::parse(argv, rex_default.unwrap_or_else(|| OsString::from("rex"))) {
        cli::Parsed::Help(text) => {
            return Outcome {
                code: 0,
                stdout: text,
                stderr: String::new(),
            };
        }
        cli::Parsed::Usage(message) => return usage_error(&message),
        cli::Parsed::Run(invocation) => invocation,
    };
    if invocation.command.name != "board" {
        let task = invocation.text("--task").unwrap_or_default();
        if !cli::valid_name(task) {
            return usage_error("task must match [a-z][a-z0-9-]{0,30}");
        }
    }
    let message = format!(
        "`team {}` is not ported to the Rust rexlead yet — run it through skills/rex-teamlead/rex-team.sh, which runs the Python implementation",
        invocation.command.name
    );
    Outcome {
        code: 1,
        stdout: String::new(),
        stderr: json::envelope("not_ported", &message),
    }
}

fn usage_error(message: &str) -> Outcome {
    Outcome {
        code: 2,
        stdout: String::new(),
        stderr: json::envelope("usage_error", message),
    }
}
