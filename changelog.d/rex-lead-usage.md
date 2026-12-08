---
bump: minor
---
### Added

- **The Rust team lead reads agent usage from the optional `openusage` CLI** (issue #185, [ADR 0050](docs/adr/0050-rex-agent-usage-from-openusage.md)). `suggest` excludes a kind at 90% or more of a counted account-wide window, naming the window and its reset, and orders eligible kinds by seats, then known usage with the most room, then unknown usage, then the existing rotation; a seated role keeps its kind with a note. `status` adds `usage` to each worker, and `board` adds a `usage` object and one usage line per kind to `markdown`. grok reads the `cursor` (Grok Build) entry, agy reads `antigravity`, and pi is not applicable. openusage is resolved on `PATH` or `REX_TEAM_OPENUSAGE_BIN`, run once per command with a timeout and an output cap, and never installed; a missing, failing, stale or unknown-schema reading is unknown usage, ranked last and never counted as free. No account id, display name or plan is output, logged or stored, and the record schema is unchanged. Proven by unit tests of the reader against fake `openusage` programs and integration tests of `suggest`, `status` and `board`; none runs the real CLI.
