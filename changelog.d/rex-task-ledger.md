---
bump: minor
---
### Added

- **`rex-teamlead` task ledger**. `authority`, `check`, `package` and `verdict` record what they answered in the task record's `ledger`, once per distinct fact and never on a refusal; `team ledger` prints the entries with each diagnosis, and the release step puts them in the pull request body. The task record is `schema_version` 5 (additive, owner-migrated). See [ADR 0024](docs/adr/0024-rex-task-ledger.md), slice 5 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).
