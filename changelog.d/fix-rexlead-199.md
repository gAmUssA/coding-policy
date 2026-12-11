---
bump: patch
---
### Fixed

- **`rexlead` refuses a task record that repeats a key**. A repeated key let its last value decide the read silently, while the board view already refused it. The task-record read (`team` commands) now fails `state_corrupt` naming the key and telling the operator to restore or remove the file and run `team up`; the lead's Stop gate (`hook.rs`) and the lead-marker release (`markers.rs`), which decide on `lead_session`, `schema_version` and `task` from the same files, read such a record as unreadable. Tests feed a record with a repeated key to each reader and expect the refusal, and the same record without the repeat to read; each was shown failing before the change (#199).
- **The session-start team status and the handoff-hygiene Stop hook refuse the same records**. `rexlead --session-start-status` read task records leniently, and `hooks/stop-handoff-hygiene.sh` read them with `jq`, which keeps a repeated key's last value: a record whose repeated `workers` ended in `{}` hid a live worker, and the hook offered its worktree for removal. The status now skips a record that repeats a key or holds `NaN`/`Infinity` with a `could not read <file> (ValueError)` warning. The hook streams the record through `jq --stream`, counts each value's path once, and treats a repeated path or a non-finite number as an unparseable record: it warns and offers no worktree for removal. It also refuses a number literal past the float range (`1e1000`), which `jq` reads as `Infinity` and the owner accepts. `state-schema.md` names every reader that applies the rule. Reject and accept cases run through `hooks/rex-team-status.sh` and the Stop hook as the agent invokes it; each reject case was shown failing before the change (#199).

### Changed

- **`rexlead` test support modules drop their module-wide `#![allow(dead_code)]`**. `tests/support`, `tests/fake_rex` and `tests/gate_support` now carry `#[allow(dead_code)]` with its reason only on the items some suite mounting the module leaves unused, per `rules/language-diagnostics.md`; the `Launched.block` field, which no suite read, is removed. `cargo clippy --all-targets --locked -- -D warnings` stays clean (#199).
- **`rules/review-severity.md`** ends the Judge-Accepted Defect carve-out lead line with its period (#199).
