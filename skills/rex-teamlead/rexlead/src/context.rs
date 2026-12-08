//! What one command runs with: `team.py` `main()`'s environment reading,
//! the store, and the clock, nonce and warning channel it injects.
//!
//! Production builds a [`Ctx`] from the process environment with the real
//! clock and OS randomness ([`Ctx::from_process`]); tests pass their own
//! [`Env`], clock and nonce source to [`Ctx::new`]. No flag or environment
//! variable selects a clock.

use crate::isotime::Stamp;
use crate::json::Text;
use crate::store::{Store, python_path, token_hex};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

/// The environment variables a command reads.
#[derive(Clone, Debug, Default)]
pub struct Env(HashMap<OsString, OsString>);

impl Env {
    /// The process environment.
    pub fn from_process() -> Env {
        Env(std::env::vars_os().collect())
    }

    /// An environment of exactly `pairs`.
    pub fn of<K: Into<OsString>, V: Into<OsString>>(
        pairs: impl IntoIterator<Item = (K, V)>,
    ) -> Env {
        Env(pairs
            .into_iter()
            .map(|(k, v)| (k.into(), v.into()))
            .collect())
    }

    /// Python `env.get(name)`.
    pub fn get(&self, name: &str) -> Option<&OsStr> {
        self.0.get(OsStr::new(name)).map(OsString::as_os_str)
    }

    /// Python `env.get(name) or None`: an empty value counts as unset.
    pub fn non_empty(&self, name: &str) -> Option<&OsStr> {
        self.get(name).filter(|v| !v.is_empty())
    }

    /// Python `Path.home()`: `$HOME` less trailing slashes (`/` when that
    /// leaves nothing), else the account's home directory.
    pub fn home_dir(&self) -> PathBuf {
        let raw: Vec<u8> = match self.get("HOME") {
            Some(home) => home.as_bytes().to_vec(),
            None => account_home(),
        };
        let mut end = raw.len();
        while end > 0 && raw[end - 1] == b'/' {
            end -= 1;
        }
        let trimmed = if end == 0 {
            b"/".to_vec()
        } else {
            raw[..end].to_vec()
        };
        python_path(&OsString::from_vec(trimmed))
    }
}

fn account_home() -> Vec<u8> {
    // SAFETY: getpwuid returns a pointer to static storage or null; pw_dir is NUL-terminated.
    unsafe {
        let entry = libc::getpwuid(libc::getuid());
        if entry.is_null() || (*entry).pw_dir.is_null() {
            return b"/".to_vec();
        }
        std::ffi::CStr::from_ptr((*entry).pw_dir)
            .to_bytes()
            .to_vec()
    }
}

/// One command's world.
pub struct Ctx {
    pub store: Store,
    /// `REX_TEAM_HOME` as `main()` passes it to the board: unnormalised.
    pub board_home: OsString,
    /// `$HOME/.worktrees`, where worker checkouts live.
    pub worktrees: PathBuf,
    /// `$REX_SESSION`, this terminal's Rex session, when set and not empty.
    pub lead_session: Option<Text>,
    /// `$REX_TEAM_GH_BIN` or `gh`.
    pub gh_bin: OsString,
    /// `--rex`: the Rex executable.
    pub rex_bin: OsString,
    /// The `openusage` executable: `$REX_TEAM_OPENUSAGE_BIN`, else `openusage`,
    /// resolved on this environment's `PATH`; `None` when neither resolves.
    pub openusage_bin: Option<PathBuf>,
    /// How the session commands reach Rex, `PATH` and their waits; `None`
    /// is the production world ([`crate::commands::session::Seams::production`]).
    pub session: Option<crate::commands::session::Seams>,
    clock: Box<dyn Fn() -> Stamp>,
    nonce: RefCell<Box<dyn FnMut() -> String>>,
    warnings: RefCell<Vec<String>>,
}

impl Ctx {
    /// A command's world from `env`, with an injected clock and nonce source.
    pub fn new(
        env: &Env,
        rex_bin: OsString,
        clock: Box<dyn Fn() -> Stamp>,
        nonce: Box<dyn FnMut() -> String>,
    ) -> Ctx {
        let board_home = match env.non_empty("REX_TEAM_HOME") {
            Some(home) => home.to_os_string(),
            None => env.home_dir().join(".rex-team").into_os_string(),
        };
        let home_for_worktrees = match env.non_empty("HOME") {
            Some(home) => python_path(home),
            None => env.home_dir(),
        };
        Ctx {
            store: Store::new(&board_home),
            board_home,
            worktrees: home_for_worktrees.join(".worktrees"),
            lead_session: env
                .non_empty("REX_SESSION")
                .map(|s| Text::from_os_bytes(s.as_bytes())),
            gh_bin: env
                .non_empty("REX_TEAM_GH_BIN")
                .map_or_else(|| OsString::from("gh"), OsStr::to_os_string),
            rex_bin,
            openusage_bin: crate::commands::session::which_path(
                env.non_empty("REX_TEAM_OPENUSAGE_BIN")
                    .unwrap_or(OsStr::new("openusage")),
                env.get("PATH"),
            ),
            session: None,
            clock,
            nonce: RefCell::new(nonce),
            warnings: RefCell::new(Vec::new()),
        }
    }

    /// The production world: the process environment, the wall clock and OS randomness.
    pub fn from_process(env: &Env, rex_bin: OsString) -> Ctx {
        Ctx::new(
            env,
            rex_bin,
            Box::new(Stamp::now),
            Box::new(|| token_hex(8)),
        )
    }

    /// `team.py` `self.now()`.
    pub fn now(&self) -> Stamp {
        (self.clock)()
    }

    /// `team.py` `self.nonce()`: sixteen hex digits.
    pub fn nonce(&self) -> String {
        (self.nonce.borrow_mut())()
    }

    /// Record a warning: it goes to stderr and rides in a successful result.
    pub fn warn(&self, message: impl Into<String>) {
        self.warnings.borrow_mut().push(message.into());
    }

    /// The warnings so far, in order.
    pub fn warnings(&self) -> Vec<String> {
        self.warnings.borrow().clone()
    }
}
