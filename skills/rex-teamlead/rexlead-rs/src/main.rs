//! The `rexlead` binary: [`rexlead::run`] on the process's arguments.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    // A record may nest up to json::MAX_DEPTH levels, and writing or dropping one recurses per level.
    let worker = std::thread::Builder::new()
        .stack_size(rexlead::json::STACK_BYTES)
        .spawn(move || rexlead::run(&argv, &rexlead::context::Env::from_process()));
    let outcome = match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(outcome)) => outcome,
        // outer-boundary-process-contract: the lead reads a failure only as the JSON envelope on stderr; a thread that
        // cannot start or panics emits `internal_error` here, where a panic message would be unparseable text.
        _ => rexlead::Outcome {
            code: 1,
            stdout: String::new(),
            stderr: rexlead::error::Failure::internal("RuntimeError").envelope(),
        },
    };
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
