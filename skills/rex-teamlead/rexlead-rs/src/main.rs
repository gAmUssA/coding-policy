//! The `rexlead` binary: [`rexlead::run`] on the process's arguments.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    let outcome = rexlead::run(&argv, std::env::var_os("REX_TEAM_REX_BIN"));
    let written = std::io::stdout()
        .write_all(outcome.stdout.as_bytes())
        .and_then(|()| std::io::stdout().flush())
        .and_then(|()| std::io::stderr().write_all(outcome.stderr.as_bytes()));
    match written {
        Ok(()) => ExitCode::from(outcome.code),
        // A closed stdout or stderr leaves no channel to report on; the exit code still fails.
        Err(_) if outcome.code == 0 => ExitCode::FAILURE,
        Err(_) => ExitCode::from(outcome.code),
    }
}
