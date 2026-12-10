# The Stop Hook Runs Rust Diagnostics on the Changed Set

## Status

accepted

## Date

2026-12-10

## Context

`rules/language-diagnostics.md` names `cargo clippy --all-targets --locked -- -D warnings` as the Rust engine, but `hooks/stop-handoff-hygiene.sh` linted only changed shell and Python files, so a Rust change reached handoff unchecked until CI (#187). [ADR 0047](0047-rexlead-in-rust.md) required that the Stop path never build `rexlead`.

Options considered:

- Leave Rust to CI. A finding surfaces only after the push.
- Run the repository's own `scripts/run-diagnostics.sh`. The Tessl packer does not ship it, so a consumer has none.
- Run `cargo fmt --check` and `cargo clippy` on the crate of each changed `.rs` file. Clippy compiles the crate, so it executes the repository's build scripts and proc-macros, outside the agent's sandbox, on every Stop.

## Decision

- With `STOP_HYGIENE_RUST=1`, the operator's statement that the repository is trusted, a changed or new `.rs` file puts the crate of its nearest `Cargo.toml` through `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, run from the crate's directory so its `rust-toolchain.toml` applies and with `RUSTUP_AUTO_INSTALL=0`. A finding blocks the handoff once; a missing `cargo` blocks with the install guidance.
- Without the opt-in the hook runs nothing and lists each unchecked `.rs` path on stderr; the agent's own run of the gate before handoff is unchanged. Cargo aliases, build scripts and toolchain paths are repository-controlled code, and a Stop hook runs outside the agent's sandbox.
- Each cargo call runs under `hooks/bounded-run.sh` for at most `RUST_CALL_BUDGET_SEC`, and all of them share `RUST_TOTAL_BUDGET_SEC`, so the hook stays well inside its host's 60 s, with a few seconds of kill grace, and still emits its other findings. A deadline or a spent budget is a stderr note, never a block.
- A `.rs` file with no `Cargo.toml` above it warns and is skipped.

## Consequences

- On a trusted repository a Rust finding reaches the author before CI; otherwise CI is the gate.
- A cold `target/` can exceed the deadline; the check is skipped and the note says so; CI backstops it.
- The tests fake `cargo` at the process boundary and replay the output recorded from the real tools, so CI needs no Rust toolchain.
