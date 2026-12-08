//! `team check`: the lead's own check commands, run with `bash -c` in the
//! writer's worktree at the candidate, each classified `pass`, `fail` or
//! `invalid`. Output is discarded and never kept.
//!
//! Each command runs in its own session (`setsid`), with no stdin; its whole
//! process group is killed at its timeout, once its leader exits, and when
//! the check is interrupted. SIGINT, SIGTERM and SIGHUP interrupt the check:
//! the group is killed, nothing is recorded, and the command answers
//! `check_interrupted`. SIGKILL cannot trigger cleanup; a process that left
//! the group with `setsid` is not killed. A refused kill makes the run
//! `invalid`. The worktree is compared by content before and after each run
//! through a temporary index, so neither the stat cache, `assume-unchanged`,
//! `skip-worktree`, an fsmonitor nor `core.fileMode=false` hides a change.

use super::git::{self, args, first_two, git};
use super::label::label;
use super::paths::field_path;
use super::review::{self, required};
use crate::cli::{Invocation, Value as Opt};
use crate::commands::records::task;
use crate::context::Ctx;
use crate::error::{Failure, strerror};
use crate::json::{Object, Value};
use crate::object;
use crate::records::{self, dispatches, is_writer, note};
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// `team.py` `CHECK_POLL_SEC`: how often a refused group kill is retried.
pub const CHECK_POLL: Duration = Duration::from_millis(50);
/// `team.py` `CHECK_KILL_SETTLE_SEC`: how long a refused group kill is retried, and a killed leader awaited.
pub const CHECK_KILL_SETTLE: Duration = Duration::from_secs(1);
/// How often a running command is polled for its exit and an interrupt.
const WAIT_POLL: Duration = Duration::from_millis(10);
/// `team.py` `CONTENT_CONFIG`: forced on every content read.
const CONTENT_CONFIG: [&str; 1] = ["core.fileMode=true"];
/// `team.py` `SPARSE`.
pub const SPARSE: &str = "sparse checkout: the check cannot see the candidate's full tree";

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
/// Ref-counted installs and the dispositions to restore when the last guard drops.
static INSTALLED: Mutex<(usize, Vec<(libc::c_int, libc::sigaction)>)> = Mutex::new((0, Vec::new()));
const INTERRUPTS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

extern "C" fn on_interrupt(_: libc::c_int) {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// SIGINT, SIGTERM and SIGHUP set a flag while held; the previous dispositions return on drop.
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
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = on_interrupt as extern "C" fn(libc::c_int) as usize;
                    libc::sigemptyset(&raw mut action.sa_mask);
                    let mut old: libc::sigaction = std::mem::zeroed();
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

/// `team.py` `signal_name`: the signal's name, or its number when the platform names none.
pub fn signal_name(number: i32) -> String {
    let named: &[(i32, &str)] = &[
        (libc::SIGHUP, "SIGHUP"),
        (libc::SIGINT, "SIGINT"),
        (libc::SIGQUIT, "SIGQUIT"),
        (libc::SIGILL, "SIGILL"),
        (libc::SIGTRAP, "SIGTRAP"),
        (libc::SIGABRT, "SIGABRT"),
        (libc::SIGBUS, "SIGBUS"),
        (libc::SIGFPE, "SIGFPE"),
        (libc::SIGKILL, "SIGKILL"),
        (libc::SIGUSR1, "SIGUSR1"),
        (libc::SIGSEGV, "SIGSEGV"),
        (libc::SIGUSR2, "SIGUSR2"),
        (libc::SIGPIPE, "SIGPIPE"),
        (libc::SIGALRM, "SIGALRM"),
        (libc::SIGTERM, "SIGTERM"),
        (libc::SIGCHLD, "SIGCHLD"),
        (libc::SIGCONT, "SIGCONT"),
        (libc::SIGSTOP, "SIGSTOP"),
        (libc::SIGTSTP, "SIGTSTP"),
        (libc::SIGTTIN, "SIGTTIN"),
        (libc::SIGTTOU, "SIGTTOU"),
        (libc::SIGURG, "SIGURG"),
        (libc::SIGXCPU, "SIGXCPU"),
        (libc::SIGXFSZ, "SIGXFSZ"),
        (libc::SIGVTALRM, "SIGVTALRM"),
        (libc::SIGPROF, "SIGPROF"),
        (libc::SIGWINCH, "SIGWINCH"),
        (libc::SIGIO, "SIGIO"),
        (libc::SIGSYS, "SIGSYS"),
        #[cfg(target_os = "macos")]
        (libc::SIGEMT, "SIGEMT"),
        #[cfg(target_os = "macos")]
        (libc::SIGINFO, "SIGINFO"),
        #[cfg(target_os = "linux")]
        (libc::SIGPWR, "SIGPWR"),
        #[cfg(target_os = "linux")]
        (libc::SIGSTKFLT, "SIGSTKFLT"),
    ];
    named
        .iter()
        .find(|(n, _)| *n == number)
        .map_or_else(|| number.to_string(), |(_, name)| (*name).to_string())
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

/// One classified run.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub command: OsString,
    pub exit: Option<i64>,
    pub verdict: &'static str,
    pub reason: String,
    pub seconds: f64,
}

impl Run {
    fn value(&self) -> Value {
        object! {
            "command" => crate::json::Text::from_os_bytes(self.command.as_bytes()),
            "exit" => self.exit,
            "verdict" => self.verdict,
            "reason" => self.reason.as_str(),
            "seconds" => Value::Float(self.seconds),
        }
    }
}

/// Python `round(x, 2)` for a duration.
fn rounded(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 100.0).round() / 100.0
}

/// `team.py` `run_check`: one command with `<shell> -c` in `cwd`, in its own
/// session. `Err` when the check was interrupted (its group already killed).
pub fn run_check(shell: &OsStr, command: &OsStr, cwd: &Path, timeout: u64) -> Result<Run, Failure> {
    let started = Instant::now();
    let ran = |exit: Option<i64>, verdict: &'static str, reason: String| Run {
        command: command.to_os_string(),
        exit,
        verdict,
        reason,
        seconds: rounded(started),
    };
    let mut spawn = Command::new(shell);
    spawn
        .arg("-c")
        .arg(command)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // SAFETY: setsid is async-signal-safe and touches no memory of the parent.
    unsafe {
        spawn.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = match spawn.spawn() {
        Ok(child) => child,
        Err(err) => {
            return Ok(ran(
                None,
                "invalid",
                format!("bash could not start: {}", strerror(&err)),
            ));
        }
    };
    let pgid = i32::try_from(child.id()).unwrap_or(0);
    let deadline = started + Duration::from_secs(timeout);
    let mut reasons = Vec::new();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(err) => {
                kill_group(pgid);
                let _reaped = child.wait();
                return Err(err.into());
            }
        }
        if Interrupts::fired() {
            kill_group(pgid);
            let _reaped = child.wait();
            return Err(interrupted());
        }
        if Instant::now() >= deadline {
            kill_group(pgid);
            if !reaped_within(&mut child, CHECK_KILL_SETTLE) {
                // The group remains ours while any member lives; try once more before giving up on it.
                kill_group(pgid);
                return Ok(ran(
                    None,
                    "invalid",
                    format!(
                        "timed out after {timeout}s and could not be killed; its process group {pgid} may still be running"
                    ),
                ));
            }
            reasons.push(format!("timed out after {timeout}s and was killed"));
            break None;
        }
        std::thread::sleep(WAIT_POLL);
    };
    // The group remains ours while any member lives, even after its leader exits.
    if !kill_group(pgid) {
        reasons.push(format!(
            "the kill of its process group {pgid} was refused, so a process it left running may still be alive"
        ));
    }
    let code = status.and_then(|s| s.code()).map(i64::from);
    if let Some(signal) = status.and_then(|s| s.signal()) {
        reasons.push(format!("killed by signal {}", signal_name(signal)));
    }
    if !reasons.is_empty() {
        return Ok(ran(code, "invalid", reasons.join("; ")));
    }
    let code = code.unwrap_or(0);
    // Any non-zero exit is a failure, 126 and 127 included: the command launched, so its own status stands.
    let verdict = if code == 0 { "pass" } else { "fail" };
    Ok(ran(Some(code), verdict, format!("exit {code}")))
}

fn reaped_within(child: &mut std::process::Child, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if let Ok(Some(_)) = child.try_wait() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(WAIT_POLL);
    }
}

/// `team.py` `sparse_checkout`: whether the checkout is sparse, by its own `core.sparseCheckout`.
pub fn sparse_checkout(root: &Path) -> Result<bool, Failure> {
    let done = git::output(
        root,
        &args(["config", "--type=bool", "--get", "core.sparseCheckout"]),
    )?;
    // Exit 1: the setting is unset.
    if !matches!(done.status.code(), Some(0 | 1)) {
        return Err(Failure::team(
            "git_failed",
            format!(
                "`git config core.sparseCheckout` failed in {} — check repository permissions and the core.sparseCheckout boolean setting, then retry",
                root.display()
            ),
        ));
    }
    Ok(crate::pytext::strip(&git::text(done.stdout)?) == "true")
}

/// `team.py` `gitlinks`: paths of the submodules in `root`'s HEAD tree.
pub fn gitlinks(root: &Path) -> Result<Vec<String>, Failure> {
    let listing = git::git_bytes(root, &args(["ls-tree", "-r", "-z", "HEAD"]))?;
    Ok(listing
        .split(|&b| b == 0)
        .filter(|entry| entry.starts_with(b"160000 "))
        .filter_map(|entry| {
            let tab = entry.iter().position(|&b| b == b'\t')?;
            Some(String::from_utf8_lossy(&entry[tab + 1..]).into_owned())
        })
        .collect())
}

/// A temporary directory removed when dropped; a failed removal is reported as a warning, never as the result.
struct TempDir<'a> {
    path: PathBuf,
    ctx: &'a Ctx,
}

impl Drop for TempDir<'_> {
    fn drop(&mut self) {
        if let Err(err) = std::fs::remove_dir_all(&self.path) {
            self.ctx.warn(format!(
                "team: could not remove the temporary index {} ({}) — remove it by hand",
                self.path.display(),
                crate::error::os_error_class(&err)
            ));
        }
    }
}

fn temp_dir<'a>(ctx: &'a Ctx, parent: &Path) -> Result<TempDir<'a>, Failure> {
    use std::os::unix::fs::DirBuilderExt;
    loop {
        let path = parent.join(format!("rex-team-index-{}", crate::store::token_hex(4)));
        match std::fs::DirBuilder::new().mode(0o700).create(&path) {
            Ok(()) => return Ok(TempDir { path, ctx }),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(err.into()),
        }
    }
}

/// `team.py` `content_diff`: `root`'s working tree against its own HEAD, by
/// content, one line each, through a temporary index in the checkout's own
/// git directory. The real index is never read or written.
pub fn content_diff(ctx: &Ctx, root: &Path) -> Result<Vec<String>, Failure> {
    let git_dir = git(root, &args(["rev-parse", "--absolute-git-dir"]))?;
    let tmp = temp_dir(ctx, Path::new(&git_dir))?;
    let index = tmp.path.join("index");
    let run = |list: Vec<OsString>| -> Result<Vec<u8>, Failure> {
        let mut command = Command::new("git");
        command.arg("-C").arg(root);
        for setting in CONTENT_CONFIG {
            command.args(["-c", setting]);
        }
        let done = git::run(command.args(&list).env("GIT_INDEX_FILE", &index))?;
        if !done.status.success() {
            return Err(Failure::team(
                "git_failed",
                format!(
                    "`git {}` failed in {} — check repository permissions and clean-filter configuration, then retry",
                    first_two(&list),
                    root.display()
                ),
            ));
        }
        Ok(done.stdout)
    };
    run(args(["read-tree", "HEAD"]))?;
    // `ls-files --others` lists a nested repository as `<path>/`, never its files.
    let others = run(args(["ls-files", "--others", "--exclude-standard", "-z"]))?;
    let nested: Vec<&[u8]> = others
        .split(|&b| b == 0)
        .filter(|p| p.ends_with(b"/"))
        .collect();
    let mut add = args(["add", "-A", "--", "."]);
    for path in &nested {
        let mut spec = b":(exclude,literal)".to_vec();
        spec.extend_from_slice(path);
        add.push(OsStr::from_bytes(&spec).to_os_string());
    }
    run(add)?;
    let fields = run(args([
        "diff",
        "--cached",
        "--name-status",
        "--no-renames",
        "--ignore-submodules=none",
        "-z",
        "HEAD",
    ]))?;
    let fields: Vec<&[u8]> = fields.split(|&b| b == 0).collect();
    let lossy = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut lines: Vec<String> = fields
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[status, path]| format!("{} {}", lossy(status), lossy(path)))
        .collect();
    lines.extend(
        nested
            .iter()
            .map(|p| format!("A {} (nested repository)", lossy(p))),
    );
    Ok(lines)
}

/// `team.py` `changes`: every difference between the worktree and its candidate; empty when clean.
pub fn changes(ctx: &Ctx, worktree: &Path) -> Result<String, Failure> {
    if sparse_checkout(worktree)? {
        return Ok(SPARSE.to_string());
    }
    Ok(content_diff(ctx, worktree)?.join("\n"))
}

/// `team.py` `unsupported`: why `check` cannot vouch for this checkout, or None.
pub fn unsupported(worktree: &Path) -> Result<Option<String>, Failure> {
    if sparse_checkout(worktree)? {
        return Ok(Some(SPARSE.to_string()));
    }
    let paths = gitlinks(worktree)?;
    if paths.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "the candidate has submodules at {}: the check does not support submodules",
        paths.join(", ")
    )))
}

fn first_three(dirty: &str) -> String {
    crate::pytext::splitlines(dirty)
        .into_iter()
        .take(3)
        .collect::<Vec<_>>()
        .join("; ")
}

/// `team.py` `worktree_change`: why the worktree is no longer a clean checkout of `candidate`, or None.
pub fn worktree_change(
    ctx: &Ctx,
    worktree: &Path,
    candidate: &str,
) -> Result<Option<String>, Failure> {
    let read = git(worktree, &args(["rev-parse", "HEAD"]))
        .and_then(|head| Ok((head, changes(ctx, worktree)?)));
    let (head, dirty) = match read {
        Ok(read) => read,
        Err(Failure::Team { message, .. }) => {
            return Ok(Some(format!(
                "the worktree is unreadable after the run: {message}"
            )));
        }
        Err(other) => return Err(other),
    };
    if head != candidate {
        return Ok(Some(format!("the run moved HEAD to {head}")));
    }
    if !dirty.is_empty() {
        return Ok(Some(format!(
            "the run left uncommitted or untracked changes: {}",
            first_three(&dirty)
        )));
    }
    Ok(None)
}

/// `team check`.
pub fn command(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let _interrupts = Interrupts::install();
    let task = task(invocation);
    let role = invocation
        .text("--role")
        .map(|r| r.to_string_lossy().into_owned())
        .unwrap_or_default();
    let sha = required(invocation, "--candidate");
    let commands: Vec<OsString> = match invocation.value("--run") {
        Some(Opt::List(list)) => list.clone(),
        _ => Vec::new(),
    };
    let timeout = match invocation.value("--timeout") {
        Some(Opt::Int(n)) => n.saturating(),
        // The parser always holds `--timeout`, its default included.
        _ => return Err(Failure::internal("KeyError")),
    };
    if commands.is_empty() {
        return Err(Failure::Usage(
            "name at least one check command with --run".to_string(),
        ));
    }
    if timeout < 1 {
        return Err(Failure::Usage(
            "--timeout must be at least 1 second".to_string(),
        ));
    }
    let timeout = u64::try_from(timeout).unwrap_or(u64::MAX);
    let outcome = checked(ctx, &task, &role, &sha, &commands, timeout);
    if Interrupts::fired() {
        // team.py: an interrupt anywhere in `check` answers check_interrupted.
        return Err(interrupted());
    }
    outcome
}

fn checked(
    ctx: &Ctx,
    task: &str,
    role: &str,
    sha: &OsStr,
    commands: &[OsString],
    timeout: u64,
) -> Result<Value, Failure> {
    let record = ctx.store.load(task, true)?;
    let worker = records::worker(&record, role)?;
    if !is_writer(worker) {
        return Err(Failure::team(
            "check_mismatch",
            format!(
                "{role} is a read-only worker — run the checks in the developer's worktree, `--role` of the writer"
            ),
        ));
    }
    let candidate = match review::candidate(ctx, task, role, sha) {
        Ok((_, tip)) => tip,
        Err(Failure::Team { code, message }) if code == "candidate_mismatch" => {
            return Err(Failure::team("check_mismatch", message));
        }
        Err(other) => return Err(other),
    };
    let worktree = field_path(worker, "worktree")?;
    let head = git(&worktree, &args(["rev-parse", "HEAD"]))?;
    if head != candidate {
        return Err(Failure::team(
            "check_mismatch",
            format!(
                "{role}'s worktree {} is at {head}, not the candidate {candidate} — ask the developer to check out its branch tip, then check again",
                worktree.display()
            ),
        ));
    }
    match unsupported(&worktree)? {
        Some(reason) if reason == SPARSE => {
            return Err(Failure::team(
                "check_unsupported",
                format!(
                    "{role}'s worktree {} is a {SPARSE} — stop and report this to the operator for a decision",
                    worktree.display()
                ),
            ));
        }
        Some(reason) => {
            return Err(Failure::team(
                "check_unsupported",
                format!(
                    "{role}'s worktree {}: {reason} — stop and report this to the operator for a decision",
                    worktree.display()
                ),
            ));
        }
        None => {}
    }
    let dirty = changes(ctx, &worktree)?;
    if !dirty.is_empty() {
        return Err(Failure::team(
            "check_dirty",
            format!(
                "{role}'s worktree {} has uncommitted or untracked changes ({}) — the run would not test the candidate; ask the developer to commit or remove them, then confirm the new tip as the candidate",
                worktree.display(),
                first_three(&dirty)
            ),
        ));
    }
    let mut runs: Vec<Run> = Vec::new();
    let mut stopped: Option<&str> = None;
    for command in commands {
        if let Some(reason) = stopped {
            runs.push(Run {
                command: command.clone(),
                exit: None,
                verdict: "invalid",
                reason: reason.to_string(),
                seconds: 0.0,
            });
            continue;
        }
        if Interrupts::fired() {
            return Err(interrupted());
        }
        let mut run = run_check(OsStr::new("bash"), command, &worktree, timeout)?;
        if let Some(moved) = worktree_change(ctx, &worktree, &candidate)? {
            run.reason = if run.verdict == "invalid" {
                format!("{}; {moved}", run.reason)
            } else {
                moved
            };
            run.verdict = "invalid";
            stopped = Some("not run: an earlier run changed the worktree");
        }
        runs.push(run);
    }
    let verdict = ["invalid", "fail", "pass"]
        .into_iter()
        .find(|v| runs.iter().any(|r| r.verdict == *v))
        .unwrap_or("pass");
    // Re-read before writing, under the lock: the runs may have taken long.
    let fresh = {
        let lock = interruptible_lock(ctx, task)?;
        let mut fresh = ctx.store.load(task, true)?;
        set_check(&mut fresh, role, &candidate, verdict, ctx)?;
        note(
            &mut fresh,
            "check",
            &[
                ("role", Value::str(role)),
                ("candidate", Value::str(candidate.as_str())),
                ("verdict", Value::str(verdict)),
            ],
            ctx.now(),
        );
        if Interrupts::fired() {
            return Err(interrupted());
        }
        ctx.store.save(&fresh, &lock)?;
        fresh
    };
    let n = dispatches(records::worker(&fresh, role)?).len();
    let suffix = format!(
        "{}checks {verdict}",
        if n > 0 {
            format!("#{n} ")
        } else {
            String::new()
        }
    );
    let tab = label(ctx, &fresh, role, Some(&suffix))?;
    let mut result = Object::new();
    result.insert("task", Value::str(task));
    result.insert("role", Value::str(role));
    result.insert("candidate", Value::str(candidate.as_str()));
    result.insert("verdict", Value::str(verdict));
    result.insert("runs", Value::Array(runs.iter().map(Run::value).collect()));
    for (key, value) in tab {
        result.insert(key, value);
    }
    Ok(Value::Object(result))
}

/// The task's lock, waited for in polls so an interrupt still ends the check.
fn interruptible_lock<'a>(ctx: &'a Ctx, task: &str) -> Result<crate::store::Lock<'a>, Failure> {
    loop {
        match ctx.store.lock(task, false) {
            Ok(lock) => return Ok(lock),
            Err(crate::store::LockError::Busy(_)) if !Interrupts::fired() => {
                std::thread::sleep(CHECK_POLL)
            }
            Err(crate::store::LockError::Busy(_)) => return Err(interrupted()),
            Err(err) => return Err(err.into()),
        }
    }
}

fn set_check(
    record: &mut Object,
    role: &str,
    candidate: &str,
    verdict: &str,
    ctx: &Ctx,
) -> Result<(), Failure> {
    let worker = record
        .get_mut("workers")
        .and_then(Value::as_object_mut)
        .and_then(|w| w.get_mut(role))
        .and_then(Value::as_object_mut);
    let Some(worker) = worker else {
        let task = record
            .get("task")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        return Err(Failure::team(
            "no_worker",
            format!("task {task} has no {role} worker — `team spawn --role {role}` first"),
        ));
    };
    worker.insert(
        "check",
        object! { "candidate" => candidate, "verdict" => verdict, "checked_at" => ctx.now().isoformat() },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// test_team.py CheckTest.test_a_signal_without_a_name_is_reported_by_number
    #[test]
    fn test_a_signal_without_a_name_is_reported_by_number() {
        assert_eq!(signal_name(15), "SIGTERM");
        assert_eq!(signal_name(200), "200");
    }

    /// test_team.py CheckTest.test_bash_that_cannot_start_is_invalid
    #[test]
    fn test_bash_that_cannot_start_is_invalid() {
        let cwd = std::env::temp_dir();
        let run = run_check(
            OsStr::new("/nonexistent/rexlead-no-bash"),
            OsStr::new("true"),
            &cwd,
            5,
        )
        .expect("classified");
        assert_eq!((run.exit, run.verdict), (None, "invalid"));
        assert!(
            run.reason.starts_with("bash could not start"),
            "{}",
            run.reason
        );
        let run = run_check(OsStr::new("bash"), OsStr::new("true"), &cwd, 5).expect("classified");
        assert_eq!((run.exit, run.verdict), (Some(0), "pass"));
    }

    /// Whether `ps` positively shows `pid` as a zombie awaiting its reaper; a failed `ps` shows nothing.
    fn zombie(pid: i32) -> bool {
        let done = Command::new("ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
            .expect("ps");
        done.status.success()
            && String::from_utf8_lossy(&done.stdout)
                .trim()
                .starts_with('Z')
    }

    /// test_team.py CheckTest.test_a_group_kill_still_refused_after_the_settle_time_is_reported
    #[test]
    fn test_a_group_kill_still_refused_after_the_settle_time_is_reported() {
        // A group whose only member is its unreaped, exited leader: macOS
        // refuses the kill with EPERM until it is reaped, Linux signals it.
        let mut spawn = Command::new("bash");
        spawn.args(["-c", "true"]).stdin(Stdio::null());
        // SAFETY: setsid is async-signal-safe.
        unsafe {
            spawn.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        let mut child = spawn.spawn().expect("bash");
        let pid = i32::try_from(child.id()).expect("pid");
        let deadline = Instant::now() + Duration::from_secs(5);
        while !zombie(pid) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(zombie(pid), "the exited leader is not an unreaped zombie");
        assert_eq!(kill_group(pid), !cfg!(target_os = "macos"));
        assert!(child.wait().expect("reap").success());
        assert!(kill_group(pid));
    }

    #[test]
    fn a_group_id_that_is_not_a_check_group_is_never_signalled() {
        assert!(kill_group(0));
        assert!(kill_group(1));
        assert!(kill_group(-5));
    }
}
