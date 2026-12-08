//! Git as the team commands run it: `team.py` `git`, `git_bytes`,
//! `worktree_entry`, `detached_at` and `classify_stall`, and Python's
//! non-strict `Path.resolve()` they compare checkouts with.
//!
//! Git runs as `git -C <repo> <args>`, with stdin closed. Its stderr is
//! never kept or echoed: it can carry tokens from a remote URL or a config
//! value. A non-zero exit is `git_failed` naming the first two arguments.
//! During a `check`, every git call can be interrupted ([`run`]).

use crate::error::Failure;
use crate::interrupt::{Interrupts, interrupted, kill_group};
use crate::json::Value;
use crate::object;
use crate::pytext;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The marker files an interrupted merge, cherry-pick, revert or rebase leaves.
const ONGOING: [&str; 5] = [
    "MERGE_HEAD",
    "CHERRY_PICK_HEAD",
    "REVERT_HEAD",
    "rebase-merge",
    "rebase-apply",
];

/// `" ".join(args[:2])` of a git argument list, for a message.
pub fn first_two<S: AsRef<OsStr>>(args: &[S]) -> String {
    args.iter()
        .take(2)
        .map(|a| a.as_ref().to_string_lossy().into_owned())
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

fn failed<S: AsRef<OsStr>>(repo: &Path, args: &[S]) -> Failure {
    Failure::team(
        "git_failed",
        format!(
            "`git {}` failed in {} — check the repository path, permissions and Git configuration, then retry",
            first_two(args),
            repo.display()
        ),
    )
}

/// How often a git child is polled while a `check` can be interrupted.
const POLL: std::time::Duration = std::time::Duration::from_millis(10);

/// Runs a git `command` to its end: stdout captured, stdin closed, stderr
/// discarded. While a `check` holds [`Interrupts`], git runs in its own
/// process group, polled: an interrupt kills that group and answers
/// `check_interrupted`.
pub fn run(command: &mut Command) -> Result<Output, Failure> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if !Interrupts::active() {
        return Ok(command.output()?);
    }
    let mut child = command.process_group(0).spawn()?;
    let group = i32::try_from(child.id()).unwrap_or(0);
    let out = crate::process::reader(child.stdout.take());
    let mut status = None;
    loop {
        if status.is_none() {
            status = match child.try_wait() {
                Ok(status) => status,
                Err(err) => {
                    kill_group(group);
                    reap(&mut child);
                    return Err(err.into());
                }
            };
        }
        if let Some(status) = status
            && out.is_finished()
        {
            // A read error or a panicked reader is a git failure, never short output.
            return Ok(Output {
                status,
                stdout: crate::process::collect(out)?,
                stderr: Vec::new(),
            });
        }
        if Interrupts::fired() {
            kill_group(group);
            if status.is_none() {
                reap(&mut child);
            }
            return Err(interrupted());
        }
        std::thread::sleep(POLL);
    }
}

fn reap(child: &mut std::process::Child) {
    if let Err(err) = child.wait() {
        eprintln!("rexlead: could not reap a git child ({err})");
    }
}

/// `git -C <repo> <args>`: its exit status and stdout.
pub fn output<S: AsRef<OsStr>>(repo: &Path, args: &[S]) -> Result<Output, Failure> {
    run(Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args.iter().map(AsRef::as_ref)))
}

/// `team.py` `git_bytes`: raw stdout less trailing newlines.
pub fn git_bytes<S: AsRef<OsStr>>(repo: &Path, args: &[S]) -> Result<Vec<u8>, Failure> {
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

/// `team.py` `git`: stdout decoded as UTF-8 text, newlines translated, whitespace stripped.
pub fn git<S: AsRef<OsStr>>(repo: &Path, args: &[S]) -> Result<String, Failure> {
    let done = output(repo, args)?;
    if !done.status.success() {
        return Err(failed(repo, args));
    }
    Ok(pytext::strip(&text(done.stdout)?).to_string())
}

/// Python 3.13 `Path(path).resolve()` (`os.path.realpath`, non-strict):
/// symlinks resolved as far as the path exists, a missing or unreadable
/// part kept as written, `..` applied to the resolved prefix, a symlink
/// loop left unresolved. Relative paths start at the working directory.
pub fn resolve(path: &Path) -> PathBuf {
    let bytes = path.as_os_str().as_bytes();
    let mut rest: Vec<Option<Vec<u8>>> = bytes
        .split(|&b| b == b'/')
        .rev()
        .map(|p| Some(p.to_vec()))
        .collect();
    let mut part_count = rest.len();
    let mut resolved: Vec<u8> = if bytes.starts_with(b"/") {
        b"/".to_vec()
    } else {
        std::env::current_dir()
            .map(|d| d.into_os_string().into_vec())
            .unwrap_or_else(|_| b"/".to_vec())
    };
    // Symlink path -> its fully resolved target; None while it is being resolved.
    let mut seen: std::collections::HashMap<Vec<u8>, Option<Vec<u8>>> =
        std::collections::HashMap::new();
    while part_count > 0 {
        let Some(name) = rest.pop() else { break };
        let Some(name) = name else {
            // A symlink's target is resolved: the symlink's own path follows.
            if let Some(Some(link)) = rest.pop() {
                seen.insert(link, Some(resolved.clone()));
            }
            continue;
        };
        part_count -= 1;
        if name.is_empty() || name == b"." {
            continue;
        }
        if name == b".." {
            let cut = resolved.iter().rposition(|&b| b == b'/').unwrap_or(0);
            resolved.truncate(cut);
            if resolved.is_empty() {
                resolved.push(b'/');
            }
            continue;
        }
        let mut next = resolved.clone();
        if next != b"/" {
            next.push(b'/');
        }
        next.extend_from_slice(&name);
        let next_path = PathBuf::from(OsString::from_vec(next.clone()));
        let is_link = match std::fs::symlink_metadata(&next_path) {
            Ok(meta) => meta.file_type().is_symlink(),
            Err(_) => false,
        };
        if !is_link {
            resolved = next;
            continue;
        }
        if let Some(known) = seen.get(&next) {
            // Resolved before, or a loop: a loop keeps the symlink's own path.
            resolved = known.clone().unwrap_or(next);
            continue;
        }
        let Ok(target) = std::fs::read_link(&next_path) else {
            resolved = next;
            continue;
        };
        let target = target.into_os_string().into_vec();
        if target.starts_with(b"/") {
            resolved = b"/".to_vec();
        }
        seen.insert(next.clone(), None);
        rest.push(Some(next));
        rest.push(None);
        let parts: Vec<Option<Vec<u8>>> = target
            .split(|&b| b == b'/')
            .rev()
            .map(|p| Some(p.to_vec()))
            .collect();
        part_count += parts.len();
        rest.extend(parts);
    }
    PathBuf::from(OsString::from_vec(resolved))
}

/// `team.py` `worktree_entry`: `path`'s block in `git worktree list --porcelain`
/// output, compared resolved (git reports `/private/var/…` for `/var/…`).
pub fn worktree_entry<'a>(listing: &'a str, path: &Path) -> Option<&'a str> {
    let target = resolve(path);
    listing.split("\n\n").find(|block| {
        block.strip_prefix("worktree ").is_some_and(|rest| {
            let first = rest.split('\n').next().unwrap_or_default();
            resolve(&crate::store::python_path(OsStr::new(first))) == target
        })
    })
}

/// `team.py` `detached_at`: whether live git lists `path` as a detached
/// checkout at `commit`; whole porcelain lines are compared.
pub fn detached_at(repo: &Path, path: &Path, commit: &str) -> Result<bool, Failure> {
    let listing = git(repo, &["worktree", "list", "--porcelain"])?;
    let lines: Vec<&str> = worktree_entry(&listing, path)
        .map(pytext::splitlines)
        .unwrap_or_default();
    let head = format!("HEAD {commit}");
    Ok(lines.contains(&"detached") && lines.contains(&head.as_str()))
}

/// `team.py` `classify_stall`: what a worker that stopped without a report
/// left in its checkout (state-schema.md Stalls). Without `head`, or where
/// git cannot compare, nothing is established (`unknown_base`).
pub fn classify_stall(worktree: &Path, head: Option<&str>) -> Result<Value, Failure> {
    let Some(head) = head else {
        return Ok(
            object! { "kind" => "unknown_base", "ahead" => Value::Null, "dirty" => Vec::<Value>::new() },
        );
    };
    match stall(worktree, head) {
        Err(Failure::Team { message, .. }) => Ok(object! {
            "kind" => "unknown_base",
            "ahead" => Value::Null,
            "dirty" => Vec::<Value>::new(),
            "reason" => message,
        }),
        other => other,
    }
}

/// Python `int(text)` of `git rev-list --count`.
fn count(text: &str) -> Result<i64, Failure> {
    crate::cli::python_int(OsStr::new(text))
        .map(crate::cli::Int::saturating)
        .ok_or_else(|| Failure::internal("ValueError"))
}

fn stall(root: &Path, head: &str) -> Result<Value, Failure> {
    // Raw bytes: the porcelain's first column is a space for an unstaged change.
    let porcelain = git_bytes(root, &["status", "--porcelain", "--untracked-files=all"])?;
    let porcelain = String::from_utf8_lossy(&porcelain).into_owned();
    let dirty: Vec<&str> = pytext::splitlines(&porcelain);
    let mut args = vec!["rev-parse"];
    for name in ONGOING {
        args.push("--git-path");
        args.push(name);
    }
    let paths = git(root, &args)?;
    let ongoing: Vec<&str> = ONGOING
        .iter()
        .zip(pytext::splitlines(&paths))
        .filter(|(_, p)| root.join(p).exists())
        .map(|(name, _)| *name)
        .collect();
    let range = format!("{head}..HEAD");
    if !dirty.is_empty() || !ongoing.is_empty() {
        // Established by the checkout alone: history git cannot compare never discards it.
        let ahead = match git(root, &["rev-list", "--count", &range]) {
            Ok(text) => Value::int(count(&text)?),
            Err(Failure::Team { .. }) => Value::Null,
            Err(other) => return Err(other),
        };
        let shown: Vec<Value> = dirty
            .iter()
            .take(5)
            .chain(ongoing.iter())
            .map(|line| Value::str(*line))
            .collect();
        return Ok(object! { "kind" => "partial_work", "ahead" => ahead, "dirty" => shown });
    }
    let ahead = count(&git(root, &["rev-list", "--count", &range])?)?;
    // A branch the worker moved off the dispatch's head (reset, rebase) is changed work, whatever `ahead` says.
    let ancestry = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["merge-base", "--is-ancestor", head, "HEAD"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    let descends = match ancestry.code() {
        Some(0) => true,
        Some(1) => false,
        code => {
            return Err(Failure::team(
                "git_failed",
                format!(
                    "`git merge-base` failed in {} (exit {}) — check the worktree and its object store",
                    root.display(),
                    exit_text(code, &ancestry)
                ),
            ));
        }
    };
    let kind = if ahead != 0 && descends {
        "committed"
    } else if !descends {
        "diverged"
    } else {
        "no_work"
    };
    Ok(object! { "kind" => kind, "ahead" => ahead, "dirty" => Vec::<Value>::new() })
}

/// Python's `returncode`: the exit code, or minus the signal that ended the process.
pub fn exit_text(code: Option<i32>, status: &std::process::ExitStatus) -> String {
    use std::os::unix::process::ExitStatusExt;
    match (code, status.signal()) {
        (Some(code), _) => code.to_string(),
        (None, Some(signal)) => format!("-{signal}"),
        (None, None) => "None".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_keeps_a_missing_tail_and_applies_dotdot_to_the_resolved_prefix() {
        let base = std::env::temp_dir().join(format!("rexlead-resolve-{}", std::process::id()));
        let real = base.join("real");
        std::fs::create_dir_all(&real).expect("real dir");
        let link = base.join("link");
        if link.symlink_metadata().is_err() {
            std::os::unix::fs::symlink(&real, &link).expect("symlink");
        }
        let base = std::fs::canonicalize(&base).expect("canonical base");
        assert_eq!(
            resolve(&base.join("link").join("missing").join("x")),
            base.join("real").join("missing").join("x")
        );
        assert_eq!(
            resolve(&base.join("link").join("..").join("other")),
            base.join("other")
        );
        let looped = base.join("loop");
        if looped.symlink_metadata().is_err() {
            std::os::unix::fs::symlink(&looped, &looped).expect("loop");
        }
        assert_eq!(resolve(&looped.join("x")), looped.join("x"));
        assert_eq!(resolve(Path::new("/")), PathBuf::from("/"));
        assert_eq!(resolve(Path::new("/..")), PathBuf::from("/"));
        std::fs::remove_dir_all(&base).expect("cleanup");
    }

    #[test]
    fn a_porcelain_block_is_found_by_its_resolved_path_only() {
        let listing =
            "worktree /a/b\nHEAD 1\nbranch refs/heads/x\n\nworktree /a/bc\nHEAD 2\ndetached";
        assert_eq!(
            worktree_entry(listing, Path::new("/a/bc")),
            Some("worktree /a/bc\nHEAD 2\ndetached")
        );
        assert_eq!(worktree_entry(listing, Path::new("/a")), None);
    }
}
