//! The dispatch table: each `team` subcommand's handler, by name.
//!
//! Handlers by area, one file each:
//! - [`records`]: `attention`, `ledger`, `retros`, `resume`, and `board` (in `crate::board`).
//! - [`session`]: `up`, `spawn`, `assign`, `wait`, `down`, `suggest`, `standup`, `status`.
//! - [`gate`]: `candidate`, `check`, `verdict`, `package`, `authority`, `diagnose`, `resolve`, `stow`, `retro`.
//!
//! A slice adds an [`Entry`] to its own `COMMANDS`; every command the
//! parser accepts has an entry.

use crate::cli::Invocation;
use crate::context::Ctx;
use crate::error::Failure;
use crate::json::Value;

pub mod gate;
pub mod records;
pub mod session;

/// A ported command: its result object, or how it failed.
pub type Handler = fn(&Ctx, &Invocation) -> Result<Value, Failure>;

/// One ported command.
pub struct Entry {
    pub name: &'static str,
    pub run: Handler,
}

/// Every slice's table.
const TABLES: [&[Entry]; 4] = [
    records::COMMANDS,
    crate::board::COMMANDS,
    session::COMMANDS,
    gate::COMMANDS,
];

/// The handler of `name`, when it is ported.
pub fn find(name: &str) -> Option<Handler> {
    TABLES
        .iter()
        .flat_map(|t| t.iter())
        .find(|e| e.name == name)
        .map(|e| e.run)
}
