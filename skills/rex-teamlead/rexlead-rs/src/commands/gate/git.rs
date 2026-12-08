//! The `git` calls the gate commands make: `team.py` `git`, `git_bytes`,
//! `worktree_entry` and `detached_at`. Git's stderr never reaches a message:
//! it can carry credentials from a remote URL or a filter's output.

use super::check::{Interrupts, interrupted, kill_group};
use super::process;
use crate::error::Failure;
use crate::pytext;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// `" ".join(args[:2])` of a git argument list, for a message.
pub fn first_two(args: &[OsString]) -> String {
    args.iter()
        .take(2)
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Owned arguments from anything string-like.
pub fn args<I, S>(items: I) -> Vec<OsString>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    items
        .into_iter()
        .map(|s| s.as_ref().to_os_string())
        .collect()
}

/// How often a git child is polled while `check` can be interrupted.
const POLL: std::time::Duration = std::time::Duration::from_millis(10);

/// Runs a git `command` to its end, its output captured and no stdin.
/// While `check` holds its interrupt handlers, git runs in its own process
/// group, polled: an interrupt kills that group and answers `check_interrupted`.
pub fn run(command: &mut Command) -> Result<Output, Failure> {
    command.stdin(Stdio::null());
    if !Interrupts::active() {
        return Ok(command.output()?);
    }
    use std::os::unix::process::CommandExt;
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()?;
    let out = process::reader(child.stdout.take());
    let err = process::reader(child.stderr.take());
    let mut status = None;
    loop {
        if status.is_none() {
            status = child.try_wait()?;
        }
        if let Some(status) = status
            && out.is_finished()
            && err.is_finished()
        {
            return Ok(Output {
                status,
                stdout: out.join().unwrap_or_default(),
                stderr: err.join().unwrap_or_default(),
            });
        }
        if Interrupts::fired() {
            kill_group(i32::try_from(child.id()).unwrap_or(0));
            let _reaped = child.wait();
            return Err(interrupted());
        }
        std::thread::sleep(POLL);
    }
}

/// `git -C <repo> <args>`, its output captured.
pub fn output(repo: &Path, args: &[OsString]) -> Result<Output, Failure> {
    run(Command::new("git").arg("-C").arg(repo).args(args))
}

fn failed(repo: &Path, args: &[OsString]) -> Failure {
    Failure::team(
        "git_failed",
        format!(
            "`git {}` failed in {} — check the repository path, permissions and Git configuration, then retry",
            first_two(args),
            repo.display()
        ),
    )
}

/// `team.py` `git_bytes`: raw stdout less trailing newlines.
pub fn git_bytes(repo: &Path, args: &[OsString]) -> Result<Vec<u8>, Failure> {
    let done = output(repo, args)?;
    if !done.status.success() {
        return Err(failed(repo, args));
    }
    let mut out = done.stdout;
    while out.last() == Some(&b'\n') {
        out.pop();
    }
    Ok(out)
}

/// Bytes decoded as Python's `text=True` does: strict UTF-8, `\r\n` and `\r` as `\n`.
pub fn text(bytes: Vec<u8>) -> Result<String, Failure> {
    let text = String::from_utf8(bytes).map_err(|_| Failure::internal("UnicodeDecodeError"))?;
    Ok(pytext::universal_newlines(&text))
}

/// `team.py` `git`: stdout as text, stripped.
pub fn git(repo: &Path, args: &[OsString]) -> Result<String, Failure> {
    let done = output(repo, args)?;
    if !done.status.success() {
        return Err(failed(repo, args));
    }
    Ok(pytext::strip(&text(done.stdout)?).to_string())
}

/// Python's non-strict `Path.resolve()` for an absolute path: symlinks
/// resolved as far as the path exists, the rest kept as written.
pub fn resolve(path: &Path) -> PathBuf {
    if let Ok(real) = std::fs::canonicalize(path) {
        return real;
    }
    match (path.parent(), path.file_name()) {
        (Some(parent), Some(name)) if parent != path => resolve(parent).join(name),
        _ => path.to_path_buf(),
    }
}

/// `team.py` `worktree_entry`: `path`'s block in `git worktree list --porcelain` output, compared resolved.
pub fn worktree_entry<'a>(listing: &'a str, path: &Path) -> Option<&'a str> {
    let target = resolve(path);
    listing.split("\n\n").find(|block| {
        block.strip_prefix("worktree ").is_some_and(|rest| {
            let first = rest.split('\n').next().unwrap_or_default();
            resolve(Path::new(OsStr::from_bytes(first.as_bytes()))) == target
        })
    })
}

/// `team.py` `detached_at`: whether live git lists `path` as a detached checkout at `commit`.
pub fn detached_at(repo: &Path, path: &Path, commit: &str) -> Result<bool, Failure> {
    let listing = git(repo, &args(["worktree", "list", "--porcelain"]))?;
    let head = format!("HEAD {commit}");
    Ok(worktree_entry(&listing, path).is_some_and(|entry| {
        let lines = pytext::splitlines(entry);
        lines.contains(&"detached") && lines.contains(&head.as_str())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_branch_named_detached_is_not_a_detached_checkout() {
        let listing = "worktree /nonexistent/a\nHEAD c0ffee\nbranch refs/heads/detached-fix\n\nworktree /nonexistent/b\nHEAD c0ffee\ndetached";
        let a = worktree_entry(listing, Path::new("/nonexistent/a")).expect("a");
        assert!(!pytext::splitlines(a).contains(&"detached"));
        let b = worktree_entry(listing, Path::new("/nonexistent/b")).expect("b");
        assert!(pytext::splitlines(b).contains(&"detached"));
        assert_eq!(worktree_entry(listing, Path::new("/nonexistent/c")), None);
    }

    #[test]
    fn resolve_keeps_a_missing_tail_after_the_resolved_head() {
        let tmp = std::fs::canonicalize(std::env::temp_dir()).expect("tmp");
        assert_eq!(
            resolve(&std::env::temp_dir().join("rexlead-no-such/x")),
            tmp.join("rexlead-no-such/x")
        );
    }
}
