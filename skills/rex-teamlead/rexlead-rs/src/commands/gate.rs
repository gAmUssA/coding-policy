//! Gate commands: `candidate`, `check`, `verdict`, `package`, `authority`,
//! `diagnose`, `resolve`, `stow` and `retro`, ported from `team.py`.
//!
//! The submodules are this slice's own: [`git`] holds the `git` calls the
//! gates make and [`label`] the one Rex call they need (a worker's tab label),
//! so the parallel session port's modules are never edited here.

use super::Entry;

pub mod authority;
pub mod check;
pub mod diagnose;
pub mod git;
pub mod label;
pub mod notes;
pub mod paths;
pub mod process;
pub mod review;

pub const COMMANDS: &[Entry] = &[
    Entry {
        name: "candidate",
        run: review::candidate_command,
    },
    Entry {
        name: "check",
        run: check::command,
    },
    Entry {
        name: "verdict",
        run: review::verdict,
    },
    Entry {
        name: "package",
        run: review::package,
    },
    Entry {
        name: "authority",
        run: authority::command,
    },
    Entry {
        name: "diagnose",
        run: diagnose::command,
    },
    Entry {
        name: "resolve",
        run: notes::resolve,
    },
    Entry {
        name: "stow",
        run: notes::stow,
    },
    Entry {
        name: "retro",
        run: notes::retro,
    },
];
