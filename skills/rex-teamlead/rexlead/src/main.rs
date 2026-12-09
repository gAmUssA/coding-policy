//! The `rexlead` binary: [`rexlead::run`] on the process's arguments, or, for
//! the one private argument [`rexlead::session_status::ARGUMENT`], the
//! session-start team status hooks/rex-team-status.sh prints.

use std::ffi::OsString;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<OsString> = std::env::args_os().skip(1).collect();
    let status = argv.len() == 1 && argv[0] == rexlead::session_status::ARGUMENT;
    if status {
        // The default panic hook prints a dump to stderr, outside the one-line stderr contract of the status mode.
        std::panic::set_hook(Box::new(|_| {}));
    }
    // A record may nest up to json::MAX_DEPTH levels, and writing or dropping one recurses per level.
    let worker = std::thread::Builder::new()
        .stack_size(rexlead::json::STACK_BYTES)
        .spawn(move || {
            let env = rexlead::context::Env::from_process();
            if status {
                // Test seam for the boundary below; debug builds only, so a release binary has none.
                #[cfg(debug_assertions)]
                if env.get("REXLEAD_TEST_STATUS_PANIC").is_some() {
                    panic!("forced status panic");
                }
                rexlead::session_status::run(&env)
            } else {
                rexlead::run(&argv, &env)
            }
        });
    let outcome = match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(outcome)) => outcome,
        // outer-boundary-process-contract: hooks/rex-team-status.sh reads only a zero exit's stdout as the status;
        // here it gets exit 1, empty stdout and one `rex-team-status:` stderr line, and turns that into its unknown
        // status. A propagating panic would print a dump outside that stderr contract instead of reaching this exit.
        _ if status => rexlead::Outcome {
            code: 1,
            stdout: String::new(),
            stderr: "rex-team-status: rexlead could not read the team status (RuntimeError) — run `rex-team.sh status --task <task>` to see where the team stands\n"
                .to_string(),
        },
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
