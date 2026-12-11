---
bump: patch
---
### Fixed

- **`rexlead` refuses a task record that repeats a key**. A repeated key let its last value decide the read silently, while the board view already refused it. The task-record read (`team` commands) now fails `state_corrupt` naming the key and telling the operator to restore or remove the file and run `team up`; the lead's Stop gate (`hook.rs`) and the lead-marker release (`markers.rs`), which decide on `lead_session`, `schema_version` and `task` from the same files, read such a record as unreadable. Tests feed a record with a repeated key to each reader and expect the refusal, and the same record without the repeat to read; each was shown failing before the change (#199).

### Changed

- **`rexlead` test support modules drop their module-wide `#![allow(dead_code)]`**. `tests/support`, `tests/fake_rex` and `tests/gate_support` now carry `#[allow(dead_code)]` with its reason only on the items some suite mounting the module leaves unused, per `rules/language-diagnostics.md`; the `Launched.block` field, which no suite read, is removed. `cargo clippy --all-targets --locked -- -D warnings` stays clean (#199).
- **`rules/review-severity.md`** ends the Judge-Accepted Defect carve-out lead line with its period (#199).
