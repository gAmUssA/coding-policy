//! The `rexlead-stop` binary: the lead's Stop gate ([`rexlead::hook::run`])
//! on this process's stdin and environment. It always exits 0.

use std::io::{Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdin = Vec::new();
    let read = std::io::stdin().read_to_end(&mut stdin);
    // A record may nest up to json::MAX_DEPTH levels, and dropping one recurses per level.
    let worker = std::thread::Builder::new()
        .stack_size(rexlead::json::STACK_BYTES)
        .spawn(move || match read {
            Ok(_) => rexlead::hook::run(&stdin, &rexlead::context::Env::from_process()),
            Err(_) => rexlead::hook::Verdict {
                stdout: String::new(),
                stderr: "rex-team-stop: the Stop input could not be read — the stop is allowed\n"
                    .to_string(),
            },
        });
    let verdict = match worker.map(std::thread::JoinHandle::join) {
        Ok(Ok(verdict)) => verdict,
        // outer-boundary-process-contract: the agent reads a Stop hook's non-zero exit or unparseable stdout as a
        // silent allow; a thread that cannot start or panics emits only a stderr warning and exits 0, as the
        // Python gate's catch-all does, so the contract's empty stdout still means "allowed".
        _ => rexlead::hook::Verdict {
            stdout: String::new(),
            stderr: "rex-team-stop: could not evaluate (RuntimeError)\n".to_string(),
        },
    };
    let mut out = std::io::stdout();
    if out
        .write_all(verdict.stdout.as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        eprintln!("rex-team-stop: could not write the verdict");
    }
    if std::io::stderr()
        .write_all(verdict.stderr.as_bytes())
        .is_err()
    {
        // stderr is closed: no channel is left, and the exit status stays 0 by contract.
    }
    ExitCode::SUCCESS
}
