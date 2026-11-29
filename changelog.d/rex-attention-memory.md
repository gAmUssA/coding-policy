---
bump: minor
---
### Added

- **`rex-teamlead` attention and working memory**. `wait`, `assign` and `diagnose` open an obligation when a worker is blocked, errored or stalled, an allowance is spent, a delivery is unconfirmed or the judge rules `stop`; `team attention` lists the open ones and `team resolve` closes one with the lead's words. `team stow` keeps a handoff note with its hash and `team resume` returns it as a hint, refusing a changed note. Step 2 has a reused session read both first. The task record is `schema_version` 6 (additive, owner-migrated). See [ADR 0025](docs/adr/0025-rex-attention-and-working-memory.md), slice 6 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).
