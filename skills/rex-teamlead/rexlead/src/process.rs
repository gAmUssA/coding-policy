//! A child process run to completion or a deadline: Python
//! `subprocess.run(argv, capture_output=True, timeout=…)`. The deadline
//! bounds the whole call, reading the output included: a descendant that
//! keeps a pipe open past the child's exit runs the call into its deadline,
//! as Python's `communicate` does. The child leads its own process group, so
//! a terminal's signal never reaches it: the wait holds [`Interrupts`]. At the
//! deadline, or on SIGINT, SIGTERM or SIGHUP, the whole group is killed, the
//! child is reaped and its pipes are never waited for; a signal rexlead was
//! started ignoring stays ignored, and the child inherits that. Inside a `check` the
//! interrupt answers `ErrorKind::Interrupted`; outside one, a signal caught on
//! any return path (a finished child, a deadline, a failed read included) is
//! raised again once the group is dead, so the command still dies of it. A
//! read error or a reader that panicked is an I/O error, never short output.

use crate::interrupt::{Interrupts, kill_group};
use std::io::{self, Read};
use std::os::unix::process::CommandExt;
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

/// Where a run's stderr goes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Stderr {
    /// Read to its end, as stdout is; it bounds the call as stdout does.
    Capture,
    /// Sent to the null device: `Done.stderr` is empty.
    Discard,
}

/// The exit code as Python's `returncode`: minus the signal for a killed child.
pub fn returncode(status: &ExitStatus) -> i64 {
    use std::os::unix::process::ExitStatusExt;
    match status.code() {
        Some(code) => i64::from(code),
        None => -i64::from(status.signal().unwrap_or(0)),
    }
}

/// A thread reading `pipe` to its end; no pipe reads as empty.
pub fn reader(pipe: Option<impl Read + Send + 'static>) -> JoinHandle<io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut out)?;
        }
        Ok(out)
    })
}

/// A finished reader's bytes; its read error, or its panic, as an I/O error.
pub fn collect(reader: JoinHandle<io::Result<Vec<u8>>>) -> io::Result<Vec<u8>> {
    reader
        .join()
        .unwrap_or_else(|_| Err(io::Error::other("the output reader panicked")))
}

/// Whether a `check` holding [`Interrupts`] was interrupted.
pub fn interrupted() -> bool {
    Interrupts::active() && Interrupts::fired()
}

/// Runs `command` with no stdin and captured output, killed at `timeout`.
pub fn run(command: &mut Command, timeout: Duration) -> io::Result<Timed> {
    run_with(command, timeout, Stderr::Capture)
}

/// [`run`] with stderr captured or discarded. An interrupt answers
/// `ErrorKind::Interrupted`; a failed spawn, wait or read answers its error.
pub fn run_with(command: &mut Command, timeout: Duration, stderr: Stderr) -> io::Result<Timed> {
    run_inner(command, timeout, stderr, None)
}

/// [`run_with`] reading at most `cap` bytes of stdout: more is
/// `ErrorKind::FileTooLarge`, and the child is killed and reaped.
pub fn run_capped(
    command: &mut Command,
    timeout: Duration,
    stderr: Stderr,
    cap: u64,
) -> io::Result<Timed> {
    run_inner(command, timeout, stderr, Some(cap))
}

/// A thread reading at most `cap` bytes of `pipe`; one byte more is `ErrorKind::FileTooLarge`.
pub fn capped_reader(
    pipe: Option<impl Read + Send + 'static>,
    cap: u64,
) -> JoinHandle<io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut out = Vec::new();
        if let Some(pipe) = pipe {
            pipe.take(cap.saturating_add(1)).read_to_end(&mut out)?;
        }
        if out.len() as u64 > cap {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                format!("the output passed {cap} bytes"),
            ));
        }
        Ok(out)
    })
}

fn run_inner(
    command: &mut Command,
    timeout: Duration,
    stderr: Stderr,
    cap: Option<u64>,
) -> io::Result<Timed> {
    command.stdin(Stdio::null()).stdout(Stdio::piped());
    match stderr {
        Stderr::Capture => command.stderr(Stdio::piped()),
        Stderr::Discard => command.stderr(Stdio::null()),
    };
    // Outside a `check`, this wait holds the handlers itself: a signal must end the child's group before it ends rexlead.
    let owned = (!Interrupts::active()).then(Interrupts::install);
    // Its own group: a deadline ends the helpers it started (`gh`, `git`) with it, as `git::run` does.
    let ran = match command.process_group(0).spawn() {
        Ok(mut child) => {
            let group = i32::try_from(child.id()).unwrap_or(0);
            (group, wait(&mut child, group, timeout, cap))
        }
        Err(failure) => (0, Err(failure)),
    };
    match owned {
        Some(guard) => release(guard, ran.0, ran.1),
        None => ran.1,
    }
}

/// Drops the handlers a run installed. A signal they caught, on any return path,
/// kills the child's group, then is raised again under the restored disposition.
fn release(guard: Interrupts, group: i32, ran: io::Result<Timed>) -> io::Result<Timed> {
    let caught = Interrupts::fired();
    if caught {
        kill_group_or_warn(group);
    }
    drop(guard);
    // A signal caught between that look and the drop is raised too.
    if Interrupts::fired() {
        if !caught {
            kill_group_or_warn(group);
        }
        if let Some(signal) = Interrupts::signal() {
            // SAFETY: raise has no memory preconditions.
            unsafe { libc::raise(signal) };
        }
    }
    // Still running: the restored disposition handles the signal, so the run answers as it ended.
    ran
}

/// Waits on a spawned `child` until it is done, its deadline passes or an
/// interrupt fires. The child is reaped on every return.
fn wait(child: &mut Child, group: i32, timeout: Duration, cap: Option<u64>) -> io::Result<Timed> {
    let mut out = Some(match cap {
        Some(cap) => capped_reader(child.stdout.take(), cap),
        None => reader(child.stdout.take()),
    });
    let mut stdout: Option<Vec<u8>> = None;
    let err = reader(child.stderr.take());
    let deadline = Instant::now() + timeout;
    let mut status = None;
    loop {
        if status.is_none() {
            status = match child.try_wait() {
                Ok(status) => status,
                Err(failure) => {
                    end_group(group, child, None);
                    return Err(failure);
                }
            };
        }
        // Uncapped stdout is collected only once the child exited and stderr closed.
        if out.as_ref().is_some_and(JoinHandle::is_finished)
            && (cap.is_some() || (status.is_some() && err.is_finished()))
            && let Some(finished) = out.take()
        {
            // A capped stdout that overflowed or failed ends the run now: the child may block writing.
            match collect(finished) {
                Ok(bytes) => stdout = Some(bytes),
                Err(failure) => {
                    end_group(group, child, status);
                    return Err(failure);
                }
            }
        }
        if let Some(status) = status
            && err.is_finished()
            && let Some(bytes) = stdout.take()
        {
            return Ok(Timed::Done {
                status,
                stdout: bytes,
                stderr: collect(err)?,
            });
        }
        if Instant::now() >= deadline {
            end_group(group, child, status);
            return Ok(Timed::TimedOut);
        }
        if interrupted() {
            // The wait stops on its child; a `check` then answers `check_interrupted`, and an owned guard raises the signal.
            end_group(group, child, status);
            return Err(io::Error::from(io::ErrorKind::Interrupted));
        }
        std::thread::sleep(POLL);
    }
}

fn kill_group_or_warn(group: i32) {
    if !kill_group(group) {
        eprintln!("rexlead: could not kill the process group {group}");
    }
}

/// SIGKILL the child's process group, a descendant that outlived the child
/// included, then reap the child unless `status` says it was reaped already.
fn end_group(group: i32, child: &mut Child, status: Option<ExitStatus>) {
    kill_group_or_warn(group);
    if status.is_none() {
        kill_and_reap(child);
    }
}

/// SIGKILL and reap; a child that already exited is only reaped.
pub fn kill_and_reap(child: &mut Child) {
    match child.kill() {
        Ok(()) => {}
        // InvalidInput: the child was already reaped; nothing is left to kill.
        Err(err) if err.kind() == io::ErrorKind::InvalidInput => return,
        Err(err) => eprintln!("rexlead: could not kill a child process ({err})"),
    }
    if let Err(err) = child.wait() {
        eprintln!("rexlead: could not reap a child process ({err})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The deadline under test, and the upper bound on a timed-out run: four times the deadline plus fixed slack.
    const DEADLINE: Duration = Duration::from_millis(200);
    const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 200 + 2000);

    /// A scratch directory unique to this process and test name.
    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rexlead-process-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch");
        dir
    }

    fn kill_pid_in(file: &std::path::Path) {
        let pid: i32 = std::fs::read_to_string(file)
            .expect("pid file")
            .trim()
            .parse()
            .expect("a pid");
        // SAFETY: kill has no memory preconditions; the target is this test's own background sleep.
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }

    #[test]
    fn a_child_past_its_deadline_is_killed_and_reaped() {
        let started = Instant::now();
        let timed =
            run(Command::new("sh").args(["-c", "exec sleep 30"]), DEADLINE).expect("sh starts");
        assert!(matches!(timed, Timed::TimedOut));
        assert!(started.elapsed() < ELAPSED_BOUND);
    }

    #[test]
    fn a_descendant_holding_stdout_past_the_childs_exit_runs_the_call_into_its_deadline() {
        let dir = scratch("descendant");
        let pid = dir.join("sleep.pid");
        let started = Instant::now();
        let timed = run_with(
            Command::new("sh").args([
                "-c",
                &format!("sleep 30 & echo $! > '{}'; printf out", pid.display()),
            ]),
            DEADLINE,
            Stderr::Discard,
        )
        .expect("sh starts");
        let elapsed = started.elapsed();
        kill_pid_in(&pid);
        std::fs::remove_dir_all(&dir).expect("clean");
        assert!(matches!(timed, Timed::TimedOut));
        assert!(elapsed < ELAPSED_BOUND, "{elapsed:?}");
    }

    /// Whether `pid` is gone or a zombie, polled up to `ELAPSED_BOUND`: an orphan is reaped asynchronously.
    fn ended(pid: i32) -> bool {
        let deadline = Instant::now() + ELAPSED_BOUND;
        loop {
            // SAFETY: kill with signal 0 only checks that `pid` exists.
            let gone = unsafe { libc::kill(pid, 0) } != 0;
            let zombie = Command::new("ps")
                .args(["-o", "stat=", "-p", &pid.to_string()])
                .output()
                .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim().starts_with('Z'));
            if gone || zombie {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_deadline_kills_what_the_child_started_too() {
        let dir = scratch("group");
        let pid = dir.join("sleep.pid");
        // The helper's pipes go elsewhere: only the group kill can end it, never a closed pipe.
        let timed = run_with(
            Command::new("sh").args([
                "-c",
                &format!(
                    "sleep 30 >/dev/null 2>&1 </dev/null & echo $! > '{}'; wait",
                    pid.display()
                ),
            ]),
            DEADLINE,
            Stderr::Discard,
        )
        .expect("sh starts");
        let helper: i32 = std::fs::read_to_string(&pid)
            .expect("pid file")
            .trim()
            .parse()
            .expect("a pid");
        let gone = ended(helper);
        if !gone {
            kill_pid_in(&pid);
        }
        std::fs::remove_dir_all(&dir).expect("clean");
        assert!(matches!(timed, Timed::TimedOut));
        assert!(gone, "the helper {helper} outlived its parent's deadline");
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

    #[test]
    fn discarded_stderr_answers_empty() {
        let Timed::Done { stdout, stderr, .. } = run_with(
            Command::new("sh").args(["-c", "printf out; printf err >&2"]),
            Duration::from_secs(30),
            Stderr::Discard,
        )
        .expect("sh starts") else {
            panic!("sh finished");
        };
        assert_eq!((stdout, stderr), (b"out".to_vec(), Vec::new()));
    }

    /// Answers `first`, then fails.
    struct FailsAfter(&'static [u8], bool);

    impl Read for FailsAfter {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            if self.1 {
                return Err(io::Error::other("the pipe broke"));
            }
            self.1 = true;
            buf[..self.0.len()].copy_from_slice(self.0);
            Ok(self.0.len())
        }
    }

    struct Panics;

    impl Read for Panics {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            panic!("a reader that panics");
        }
    }

    #[test]
    fn a_read_error_is_an_error_never_short_output() {
        let read = collect(reader(Some(FailsAfter(b"partial", false))));
        assert_eq!(
            read.map_err(|e| e.to_string()),
            Err("the pipe broke".to_string())
        );
    }

    #[test]
    fn a_reader_that_panicked_is_an_error_never_empty_output() {
        let read = collect(reader(Some(Panics)));
        assert_eq!(
            read.map_err(|e| e.to_string()),
            Err("the output reader panicked".to_string())
        );
    }

    #[test]
    fn capped_output_past_the_cap_is_an_error_and_the_child_is_killed() {
        let ran = run_capped(
            Command::new("sh").args(["-c", "exec yes"]),
            Duration::from_secs(30),
            Stderr::Discard,
            1024,
        );
        assert_eq!(
            ran.map(|_| ()).map_err(|e| e.kind()),
            Err(io::ErrorKind::FileTooLarge)
        );
    }

    #[test]
    fn capped_output_within_the_cap_is_read_whole() {
        let Timed::Done { stdout, .. } = run_capped(
            Command::new("sh").args(["-c", "printf 12345"]),
            Duration::from_secs(30),
            Stderr::Discard,
            5,
        )
        .expect("sh starts") else {
            panic!("sh finished");
        };
        assert_eq!(stdout, b"12345".to_vec());
    }

    #[test]
    fn no_pipe_reads_as_empty() {
        assert_eq!(
            collect(reader(None::<&'static [u8]>)).expect("empty"),
            Vec::<u8>::new()
        );
    }
}
