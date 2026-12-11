//! Interrupts for `team check`: while a check holds [`Interrupts`], SIGINT,
//! SIGTERM and SIGHUP only set a flag that every wait polls, and
//! [`kill_group`] ends a child's process group. A signal rexlead was started
//! ignoring (`nohup`, a background job) stays ignored and never sets the flag. Git and Rex calls made
//! during a check poll the same flag ([`crate::git::run`],
//! [`crate::process::run`]).

use crate::error::Failure;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// `team.py` `CHECK_POLL_SEC`: how often a refused group kill is retried.
pub const CHECK_POLL: Duration = Duration::from_millis(50);
/// `team.py` `CHECK_KILL_SETTLE_SEC`: how long a refused group kill is retried, and a killed leader awaited.
pub const CHECK_KILL_SETTLE: Duration = Duration::from_secs(1);
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
/// The last interrupt caught, so a caller can raise it again once its child is dead.
static SIGNAL: AtomicI32 = AtomicI32::new(0);
/// Ref-counted installs and the dispositions to restore when the last guard drops.
static INSTALLED: Mutex<(usize, Vec<(libc::c_int, libc::sigaction)>)> = Mutex::new((0, Vec::new()));
const INTERRUPTS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

extern "C" fn on_interrupt(signal: libc::c_int) {
    SIGNAL.store(signal, Ordering::SeqCst);
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// SIGINT, SIGTERM and SIGHUP set a flag while held; the previous dispositions return on drop.
/// A signal already ignored when the first guard installs stays ignored, never caught: under
/// `nohup` or a shell without job control the operator chose to ignore it.
pub struct Interrupts;

impl Interrupts {
    pub fn install() -> Interrupts {
        let mut installed = INSTALLED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if installed.0 == 0 {
            INTERRUPTED.store(false, Ordering::SeqCst);
            for signal in INTERRUPTS {
                // SAFETY: the handler only stores to an atomic, which is async-signal-safe;
                // sigaction is given valid pointers to initialised structures.
                unsafe {
                    let mut old: libc::sigaction = std::mem::zeroed();
                    // Read before replacing: a handler set even briefly would catch a signal the operator ignores.
                    // Only a read that shows SIG_IGN skips; an unreadable disposition is installed over as before.
                    if libc::sigaction(signal, std::ptr::null(), &raw mut old) == 0
                        && old.sa_sigaction == libc::SIG_IGN
                    {
                        continue;
                    }
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = on_interrupt as extern "C" fn(libc::c_int) as usize;
                    libc::sigemptyset(&raw mut action.sa_mask);
                    if libc::sigaction(signal, &raw const action, &raw mut old) == 0 {
                        installed.1.push((signal, old));
                    }
                }
            }
        }
        installed.0 += 1;
        Interrupts
    }

    pub fn fired() -> bool {
        INTERRUPTED.load(Ordering::SeqCst)
    }

    /// The interrupt that fired last, once one has.
    pub fn signal() -> Option<libc::c_int> {
        Some(SIGNAL.load(Ordering::SeqCst)).filter(|&s| s != 0)
    }

    /// Whether a `check` holds the handlers now.
    pub fn active() -> bool {
        INSTALLED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
            > 0
    }
}

impl Drop for Interrupts {
    fn drop(&mut self) {
        let mut installed = INSTALLED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        installed.0 -= 1;
        if installed.0 == 0 {
            for (signal, old) in installed.1.drain(..) {
                // SAFETY: restores a disposition sigaction itself returned.
                unsafe {
                    libc::sigaction(signal, &raw const old, std::ptr::null_mut());
                }
            }
        }
    }
}

/// The `check_interrupted` answer.
pub fn interrupted() -> Failure {
    Failure::team(
        "check_interrupted",
        "check was interrupted without a verdict — stop and report this to the operator before rerunning the check",
    )
}

/// `team.py` `kill_group`: SIGKILL what is left in process group `pgid`;
/// false when the kill is still refused after [`CHECK_KILL_SETTLE`].
pub fn kill_group(pgid: i32) -> bool {
    if pgid <= 1 {
        // Never a group this check made: killpg(0) or (1) would reach the caller's own group or init.
        return true;
    }
    let deadline = Instant::now() + CHECK_KILL_SETTLE;
    loop {
        // SAFETY: killpg has no memory preconditions.
        if unsafe { libc::killpg(pgid, libc::SIGKILL) } == 0 {
            return true;
        }
        match std::io::Error::last_os_error().raw_os_error() {
            Some(libc::ESRCH) => return true,
            // macOS also refuses a group whose only members are zombies, until they are reaped.
            Some(libc::EPERM) if Instant::now() < deadline => std::thread::sleep(CHECK_POLL),
            _ => return false,
        }
    }
}
