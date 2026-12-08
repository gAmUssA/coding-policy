//! A child process run to completion or a deadline: Python
//! `subprocess.run(argv, capture_output=True, timeout=…)`. At the deadline
//! the child is killed and reaped; its pipes are not waited for, as Python
//! does not wait for them either.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often a running child is polled.
const POLL: Duration = Duration::from_millis(10);

/// What a timed run produced.
pub enum Timed {
    Done {
        status: ExitStatus,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
    },
    TimedOut,
}

/// The exit code as Python's `returncode`: minus the signal for a killed child.
pub fn returncode(status: &ExitStatus) -> i64 {
    use std::os::unix::process::ExitStatusExt;
    match status.code() {
        Some(code) => i64::from(code),
        None => -i64::from(status.signal().unwrap_or(0)),
    }
}

/// A thread reading `pipe` to its end.
pub fn reader(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(mut pipe) = pipe {
            // A read error ends the capture with what arrived; Python's communicate reads until EOF the same way.
            let _read = pipe.read_to_end(&mut out);
        }
        out
    })
}

/// Runs `command` with no stdin and captured output, killed at `timeout`.
pub fn run(command: &mut Command, timeout: Duration) -> io::Result<Timed> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let out = reader(child.stdout.take());
    let err = reader(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let mut status = None;
    loop {
        if status.is_none() {
            status = child.try_wait()?;
        }
        if let Some(status) = status
            && out.is_finished()
            && err.is_finished()
        {
            return Ok(Timed::Done {
                status,
                stdout: out.join().unwrap_or_default(),
                stderr: err.join().unwrap_or_default(),
            });
        }
        if Instant::now() >= deadline {
            kill(&mut child, status.is_some());
            return Ok(Timed::TimedOut);
        }
        if crate::interrupt::Interrupts::fired() {
            // An interrupted `check` stops waiting on its tab label; the check then answers `check_interrupted`.
            kill(&mut child, status.is_some());
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        std::thread::sleep(POLL);
    }
}

fn kill(child: &mut Child, reaped: bool) {
    if !reaped {
        // The child may have exited since the last poll; then the kill finds nothing to signal.
        let _killed = child.kill();
        let _reaped = child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_child_past_its_deadline_is_killed_and_reaped() {
        let started = Instant::now();
        let timed = run(
            Command::new("sh").args(["-c", "exec sleep 30"]),
            Duration::from_millis(200),
        )
        .expect("sh starts");
        assert!(matches!(timed, Timed::TimedOut));
        // Upper bound only: four times the deadline plus fixed slack.
        assert!(started.elapsed() < Duration::from_millis(200 * 4 + 2000));
    }

    #[test]
    fn a_finished_child_answers_its_output_and_code() {
        let Timed::Done {
            status,
            stdout,
            stderr,
        } = run(
            Command::new("sh").args(["-c", "printf out; printf err >&2; exit 3"]),
            Duration::from_secs(30),
        )
        .expect("sh starts")
        else {
            panic!("sh finished");
        };
        assert_eq!(
            (returncode(&status), stdout, stderr),
            (3, b"out".to_vec(), b"err".to_vec())
        );
    }
}
