---
bump: minor
---
### Added

- **`rex-teamlead` transition coverage (blocking)**. `down` refuses with `retro_required`, closing nothing, when a named worker has an assignment and no intact retrospective was saved at or after its latest assignment. One retrospective covers a batch; a worker with no assignment is exempt; a missing, changed or foreign-format retrospective does not count. The skill runs Step 21 before every `down` of an assigned worker. No schema change. See [ADR 0033](docs/adr/0033-rex-transition-coverage.md), the blocking half of Herdr's retrospective contract that ADR 0032 left advisory.
