---
bump: minor
---
### Added

- **The Stop hook can check Rust on the changed set** (issue #187, ADR 0056). With `STOP_HYGIENE_RUST=1`, a changed `.rs` file puts its crate through `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, run from the crate's directory under `hooks/bounded-run.sh`; a finding blocks the handoff once, a missing `cargo` blocks with install guidance, a missed deadline is a note, and a `.rs` file with no `Cargo.toml` above it warns. Without the opt-in the hook runs no cargo and names the unchecked files, because cargo can run the repository's own code outside the agent's sandbox. `rules/language-diagnostics.md` and the README name the opt-in.
