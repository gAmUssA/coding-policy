---
bump: minor
---
### Added

- **`rex-teamlead` judge seat and specialist roles**. `team diagnose` records a judge's ruling on an exhausted fix loop: `continue` or `restructure` adds a bounded number of fix rounds, `stop` ends implementation (`fix_stopped`). The ruling cites the investigator's assessment, descends a ladder that never runs backwards, repeats a rung once with `progress:`, and a task takes five diagnoses. Roles `judge`, `spec-investigator` and `spec-<topic>` are read-only workers; the skill gains Step 20, `references/exhaustion.md` and briefs for the judge and specialists. The task record is `schema_version` 4 (additive, owner-migrated). See [ADR 0023](docs/adr/0023-rex-judge-seat.md), slice 4 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Changed

- **`fix_exhausted` is no longer final**. Step 6 routes it to Step 20; every later step moves by one.
