//! Gate commands: `candidate`, `check`, `verdict`, `package`, `authority`,
//! `diagnose`, `resolve`, `stow` and `retro`.
//! Git calls go through [`crate::git`] and the tab label through the session
//! commands' [`crate::commands::session::Team::label`].

use super::Entry;

pub mod authority;
pub mod check;
pub mod diagnose;
pub mod notes;
pub mod paths;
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
        name: "evidence",
        run: crate::round_view::evidence,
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
