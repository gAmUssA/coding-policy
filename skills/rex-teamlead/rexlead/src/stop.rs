//! The `rexlead-stop` binary: the lead's Stop gate ([`rexlead::hook::run`])
//! on this process's stdin and environment. It exits 0 with a verdict, and
//! [`rexlead::hook::NO_VERDICT_EXIT`] when it reached none, so that
//! hooks/rex-team-stop.sh holds a marked lead once (`stop_hook_active` respected).

use std::io::{Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdin = Vec::new();
    let read = std::io::stdin().read_to_end(&mut stdin);
    let evaluated = rexlead::hook::guarded(move || match read {
        Ok(_) => rexlead::hook::run(&stdin, &rexlead::context::Env::from_process()),
        // As the wrapper does: without the Stop JSON there is no stop_hook_active, and holding would wedge the handoff.
        Err(_) => rexlead::hook::Verdict {
            stdout: String::new(),
            stderr: "rex-team-stop: the Stop input could not be read — the stop is allowed\n"
                .to_string(),
        },
    });
    let Some(verdict) = evaluated else {
        // No verdict: a non-zero exit makes the wrapper hold a marked lead once, where an empty stdout would allow.
        eprintln!("rex-team-stop: could not evaluate (RuntimeError)");
        return ExitCode::from(rexlead::hook::NO_VERDICT_EXIT);
    };
    let mut out = std::io::stdout();
    if out
        .write_all(verdict.stdout.as_bytes())
        .and_then(|()| out.flush())
        .is_err()
    {
        eprintln!("rex-team-stop: could not write the verdict");
        return ExitCode::from(rexlead::hook::NO_VERDICT_EXIT);
    }
    if std::io::stderr()
        .write_all(verdict.stderr.as_bytes())
        .is_err()
    {
        // stderr is closed: the warnings are lost, and the verdict on stdout stands.
    }
    ExitCode::SUCCESS
}
