//! `team authority`: does the operator own the namespace of the repository
//! the round pushes to? Write permission never decides. `gh` answers are
//! read for their exit codes and JSON only; neither `gh`'s nor git's stderr
//! ever reaches a message, which keeps tokens in a URL or an error out.

use super::review::repo;
use crate::cli::Invocation;
use crate::commands::records::task;
use crate::context::Ctx;
use crate::error::{Failure, os_error_class};
use crate::git;
use crate::json::{self, Object, Value};
use crate::object;
use crate::process::{self, Timed};
use crate::records::record_saved;
use std::process::Command;
use std::time::Duration;

/// `team.py` `GH_TIMEOUT_SEC`: how long one `gh` call may take.
pub const GH_TIMEOUT_SEC: u64 = 60;

const OWNER_PART: fn(u8) -> bool = |b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-');

/// `team.py` `github_slug`: `owner/repo` of a github.com remote URL, or None.
pub fn github_slug(url: &str) -> Option<String> {
    let url = crate::pytext::strip(url);
    let rests = remainders(url);
    rests.into_iter().find_map(slug)
}

/// Every way the URL's host part can match `GITHUB_REMOTE`: what follows it.
fn remainders(url: &str) -> Vec<&str> {
    let mut out = Vec::new();
    if let Some(rest) = url.strip_prefix("https://") {
        out.extend(after_user(rest, |r| r.strip_prefix("github.com/")));
    }
    if let Some(rest) = url.strip_prefix("git@github.com:") {
        out.push(rest);
    }
    if let Some(rest) = url.strip_prefix("ssh://") {
        out.extend(after_user(rest, |r| {
            let r = r.strip_prefix("github.com")?;
            let r = match r.strip_prefix(':') {
                Some(port) => {
                    let digits = port.bytes().take_while(u8::is_ascii_digit).count();
                    if digits == 0 {
                        return None;
                    }
                    &port[digits..]
                }
                None => r,
            };
            r.strip_prefix('/')
        }));
    }
    out
}

/// `(?:[^/@\s]+@)?<host>`: the host matched with and without a user part.
fn after_user<'a>(rest: &'a str, host: impl Fn(&'a str) -> Option<&'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = host(rest).into_iter().collect();
    if let Some(at) = rest.find('@') {
        let user = &rest[..at];
        let plain = !user.is_empty()
            && user
                .chars()
                .all(|c| c != '/' && c != '@' && !crate::pytext::is_space(u32::from(c)));
        if plain && let Some(after) = host(&rest[at + 1..]) {
            out.push(after);
        }
    }
    out
}

/// `([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+?)(?:\.git)?/?` fully matching `rest`, shortest repo first.
fn slug(rest: &str) -> Option<String> {
    let (owner, tail) = rest.split_once('/')?;
    if owner.is_empty() || !owner.bytes().all(OWNER_PART) {
        return None;
    }
    (1..=tail.len()).find_map(|n| {
        let (name, suffix) = (tail.get(..n)?, tail.get(n..)?);
        (name.bytes().all(OWNER_PART) && matches!(suffix, "" | "/" | ".git" | ".git/"))
            .then(|| format!("{owner}/{name}"))
    })
}

/// `team.py` `LOGIN`: a GitHub login as the API reports it.
pub fn login_ok(login: &str) -> bool {
    let mut bytes = login.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphanumeric())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'[' | b']' | b'-'))
}

fn failed(message: String) -> Failure {
    Failure::team("authority_failed", message)
}

struct Gh<'a> {
    ctx: &'a Ctx,
    binary: String,
    timeout: Duration,
}

impl Gh<'_> {
    /// One `gh` call: its exit code, stdout and stripped stderr.
    fn call(&self, args: &[&str]) -> Result<(i64, String, String), Failure> {
        let first_two = args.iter().take(2).copied().collect::<Vec<_>>().join(" ");
        let timed = process::run(Command::new(&self.ctx.gh_bin).args(args), self.timeout);
        match timed {
            Ok(Timed::Done {
                status,
                stdout,
                stderr,
            }) => {
                let stdout = git::text(stdout)?;
                let stderr = git::text(stderr)?;
                Ok((
                    process::returncode(&status),
                    stdout,
                    crate::pytext::strip(&stderr).to_string(),
                ))
            }
            Ok(Timed::TimedOut) => Err(failed(format!(
                "`{} {first_two}` did not answer within {}s — no verdict; check the network and `gh auth status --hostname github.com`, then run again",
                self.binary,
                crate::pytext::float_repr(self.timeout.as_secs_f64()).trim_end_matches(".0")
            ))),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Err(failed(format!(
                "`{}` not found — install the GitHub CLI (`brew install gh` on macOS) and run `gh auth login --hostname github.com`",
                self.binary
            ))),
            Err(err) => Err(failed(format!(
                "`{}` could not be started ({}) — check that it is the GitHub CLI and executable (`ls -l $(command -v gh)`), then run again",
                self.binary,
                os_error_class(&err)
            ))),
        }
    }

    fn api(&self, path: &str) -> Result<Value, Failure> {
        let (code, out, _) = self.call(&["api", "--hostname", "github.com", path])?;
        if code != 0 {
            return Err(failed(format!(
                "`gh api {path}` failed (exit {code}) — no verdict; run it by hand to read its message, check `gh auth status --hostname github.com` and the network, then run again"
            )));
        }
        parse(&out).map_err(|class| match class {
            Some(class) => Failure::internal(class),
            None => failed(format!(
                "`gh api {path}` did not return JSON — no verdict; run it by hand and inspect the output"
            )),
        })
    }
}

/// Python `json.loads`: the value, `Err(None)` for a JSONDecodeError, or the other exception's class.
fn parse(text: &str) -> Result<Value, Option<&'static str>> {
    json::loads(text, json::Options::default()).map_err(|err| {
        if err.class() == "JSONDecodeError" {
            None
        } else {
            Some(err.class())
        }
    })
}

fn login_of(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|l| login_ok(l))
}

/// `team authority`.
pub fn command(ctx: &Ctx, invocation: &Invocation) -> Result<Value, Failure> {
    let task = task(invocation);
    let record = ctx.store.load(&task, true)?;
    let repo = repo(&record)?;
    let remote = git::output(
        &repo,
        &git::args(["remote", "get-url", "--push", "--all", "origin"]),
    )?;
    let code = remote.status.code().map_or(-1, i64::from);
    // Git exits 2 for a remote that does not exist; its message is localized, so only the code is read.
    if code != 0 && code != 2 {
        return Err(Failure::team(
            "git_failed",
            format!(
                "`git remote get-url` failed in {} (exit {}) — run it by hand to read its message, check the repository path, permissions and Git configuration, then retry",
                repo.display(),
                process::returncode(&remote.status)
            ),
        ));
    }
    let urls = if code == 0 {
        git::text(remote.stdout)?
    } else {
        String::new()
    };
    let mut slugs: Vec<Option<String>> = Vec::new();
    for url in urls.split(|c: char| crate::pytext::is_space(u32::from(c))) {
        if url.is_empty() {
            continue;
        }
        let slug = github_slug(url);
        if !slugs.contains(&slug) {
            slugs.push(slug);
        }
    }
    if slugs.len() > 1 {
        return Err(failed(format!(
            "`origin` pushes to {} different locations in {} — a push writes to all of them, so no single verdict covers it; keep one push URL (`git remote set-url --delete --push origin <url>`), then run again",
            slugs.len(),
            repo.display()
        )));
    }
    let Some(Some(slug)) = slugs.into_iter().next() else {
        return Err(Failure::team(
            "no_remote",
            format!(
                "{} has no github.com `origin` push URL in a shape this check reads (https, ssh, optional user and port), so ownership cannot be checked — set `origin` to the repository's github.com URL (`git remote add origin <url>`), then run again",
                repo.display()
            ),
        ));
    };
    let gh = Gh {
        ctx,
        binary: ctx.gh_bin.to_string_lossy().into_owned(),
        timeout: Duration::from_secs(GH_TIMEOUT_SEC),
    };
    let (code, _, _) = gh.call(&["auth", "status", "--hostname", "github.com"])?;
    if code != 0 {
        return Err(failed(format!(
            "`gh auth status` failed (exit {code}) — run `gh auth login --hostname github.com`, then run again"
        )));
    }
    let viewer = gh.api("user")?;
    let info = gh.api(&format!("repos/{slug}"))?;
    let viewer_login = login_of(viewer.as_object().and_then(|v| v.get("login")));
    let owner = info
        .as_object()
        .and_then(|i| i.get("owner"))
        .and_then(Value::as_object);
    let no_owner = Object::new();
    let owner = owner.unwrap_or(&no_owner);
    let owner_login = login_of(owner.get("login"));
    let (Some(viewer_login), Some(owner_login)) = (viewer_login, owner_login) else {
        return Err(failed(format!(
            "`gh api` payloads lack a valid login — no verdict; run `gh api user` and `gh api repos/{slug}` by hand and inspect them"
        )));
    };
    let owner_type = match owner.get("type").and_then(Value::as_str) {
        Some(kind @ ("User" | "Organization")) => kind,
        _ => {
            return Err(failed(format!(
                "`gh api repos/{slug}` reports an owner type this check does not know — no verdict; run it by hand and inspect `owner.type`"
            )));
        }
    };
    let perms = info
        .as_object()
        .and_then(|i| i.get("permissions"))
        .and_then(Value::as_object)
        .unwrap_or(&no_owner);
    let permission = [
        ("admin", "admin"),
        ("maintain", "maintain"),
        ("write", "push"),
        ("triage", "triage"),
        ("read", "pull"),
    ]
    .iter()
    .find(|(_, key)| perms.get(key).is_some_and(Value::truthy))
    .map_or("none", |(name, _)| name);
    let mut owns = viewer_login.eq_ignore_ascii_case(owner_login);
    if !owns && owner_type == "Organization" {
        owns = org_admin(&gh, owner_login, viewer_login)?;
    }
    record_saved(
        &ctx.store,
        &task,
        "authority",
        &[
            ("repo", Value::str(slug.as_str())),
            ("viewer_login", Value::str(viewer_login)),
            ("owner_login", Value::str(owner_login)),
            ("authorized", Value::Bool(owns)),
        ],
        ctx.now(),
    )?;
    Ok(object! {
        "task" => task,
        "repo" => slug,
        "viewer_login" => viewer_login,
        "owner_login" => owner_login,
        "owner_type" => owner_type,
        "viewer_permission" => permission,
        "namespace_owner" => owns,
        "authorized" => owns,
    })
}

/// Whether the viewer is an active admin of the owning organization; a 404 is a non-member.
fn org_admin(gh: &Gh<'_>, owner: &str, viewer: &str) -> Result<bool, Failure> {
    let path = format!("orgs/{owner}/memberships/{viewer}");
    let (code, out, err) = gh.call(&["api", "--hostname", "github.com", &path])?;
    if code != 0 {
        if err.contains("HTTP 404") {
            return Ok(false);
        }
        return Err(failed(format!(
            "could not read org membership of {viewer} in {owner} (exit {code}) — no verdict; run `gh api {path}` by hand to read its message, then run again"
        )));
    }
    let membership = parse(&out).map_err(|class| match class {
        Some(class) => Failure::internal(class),
        None => failed(format!(
            "the org membership answer was not JSON — no verdict; run `gh api {path}` by hand"
        )),
    })?;
    let field = |name: &str| {
        membership
            .as_object()
            .and_then(|m| m.get(name))
            .and_then(Value::as_str)
    };
    let (state, role) = (field("state"), field("role"));
    let known = membership.as_object().is_some()
        && matches!(state, Some("active" | "pending"))
        && matches!(role, Some("admin" | "member" | "billing_manager"));
    if !known {
        return Err(failed(format!(
            "the org membership answer has no known state and role — no verdict; run `gh api {path}` by hand and inspect it"
        )));
    }
    // A pending invitation also answers, with the invited role: only an active admin owns.
    Ok(state == Some("active") && role == Some("admin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `gh` budget under test, shortened from GH_TIMEOUT_SEC to keep the suite fast, and the upper
    /// bound on the call: four times the budget plus fixed slack.
    const GH_BUDGET: Duration = Duration::from_millis(300);
    const ELAPSED_BOUND: Duration = Duration::from_millis(4 * 300 + 2000);
    /// test_team.py SENT: the fixed clock this test's context reads.
    const SENT: &str = "2026-11-07T12:00:00+00:00";

    /// test_team.py AuthorityTest.test_a_gh_that_never_answers_is_authority_failed_not_a_hang
    #[test]
    fn test_a_gh_that_never_answers_is_authority_failed_not_a_hang() {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("rexlead-gh-{}-never-answers", std::process::id()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).expect("clear a stale scratch directory");
        }
        std::fs::create_dir_all(&dir).expect("scratch");
        let slow = dir.join("slow-gh");
        std::fs::write(&slow, "#!/bin/sh\nexec sleep 30\n").expect("script");
        std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let env = crate::context::Env::of([
            ("REX_TEAM_GH_BIN", slow.as_os_str()),
            ("REX_TEAM_HOME", dir.as_os_str()),
        ]);
        let ctx = Ctx::new(
            &env,
            "rex".into(),
            Box::new(|| crate::isotime::Stamp::parse(SENT).expect("a fixed stamp")),
            Box::new(|| "0".repeat(16)),
        );
        // The same call `command` makes, at GH_BUDGET.
        let gh = Gh {
            ctx: &ctx,
            binary: ctx.gh_bin.to_string_lossy().into_owned(),
            timeout: GH_BUDGET,
        };
        let started = std::time::Instant::now();
        let refused = gh
            .call(&["auth", "status", "--hostname", "github.com"])
            .expect_err("no answer");
        assert_eq!(refused.code(), "authority_failed");
        assert!(
            refused.message().contains("did not answer within 0.3s"),
            "{}",
            refused.message()
        );
        assert!(started.elapsed() < ELAPSED_BOUND);
        std::fs::remove_dir_all(&dir).expect("clean");
    }

    /// test_team.py AuthorityTest.test_ssh_and_https_origins_name_the_same_repo
    #[test]
    fn test_ssh_and_https_origins_name_the_same_repo() {
        for url in [
            "git@github.com:gAmUssA/coding-policy.git",
            "https://github.com/gAmUssA/coding-policy",
            "ssh://git@github.com/gAmUssA/coding-policy.git",
            "https://user@github.com/gAmUssA/coding-policy",
            "https://x-access-token:tok@github.com/gAmUssA/coding-policy.git",
            "ssh://github.com/gAmUssA/coding-policy.git",
            "ssh://git@github.com:22/gAmUssA/coding-policy.git",
        ] {
            assert_eq!(
                github_slug(url).as_deref(),
                Some("gAmUssA/coding-policy"),
                "{url}"
            );
        }
        assert_eq!(
            github_slug("https://example.com/gAmUssA/coding-policy.git"),
            None
        );
    }

    #[test]
    fn the_slug_matcher_agrees_with_pythons_regex_on_edge_shapes() {
        // team.github_slug(url) for each url, Python 3.13.
        for (url, slug) in [
            ("https://github.com/o/r.git/", Some("o/r")),
            ("https://github.com/o/.git", Some("o/.git")),
            ("https://github.com/o/r.git.git", Some("o/r.git")),
            ("https://github.com/o/r/", Some("o/r")),
            ("https://github.com/o/r//", None),
            ("https://github.com/o/r/x", None),
            ("https://github.com/o", None),
            ("https://@github.com/o/r", None),
            ("https://a b@github.com/o/r", None),
            ("https://github.com@github.com/o/r", Some("o/r")),
            ("ssh://git@github.com:/o/r", None),
            ("ssh://git@github.com:22o/r", None),
            ("git@github.com:o/r.git", Some("o/r")),
            ("  https://github.com/o/r  ", Some("o/r")),
            ("https://github.com/ö/r", None),
        ] {
            assert_eq!(github_slug(url).as_deref(), slug, "{url}");
        }
    }

    #[test]
    fn logins_match_as_python_fullmatch_does() {
        for (login, ok) in [
            ("gAmUssA", true),
            ("dependabot[bot]", true),
            ("a.b-c_d", true),
            ("", false),
            (" ", false),
            ("a/b", false),
            ("-a", false),
            ("é", false),
        ] {
            assert_eq!(login_ok(login), ok, "{login:?}");
        }
    }
}
