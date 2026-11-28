---
bump: minor
---
### Added

- **`rex-teamlead` stall classification and fix allowance**. `wait` reports a `stall` (`partial_work`, `committed`, `diverged`, `no_work` or `unknown_base`) from the stopped worker's checkout against the dispatch's recorded `head`; `assign --fix` refuses a writer's fix round past `FIX_ALLOWANCE` with `fix_exhausted`; `status` shows `fix_rounds`. The task record is `schema_version` 3 (additive, migrated by the owner). See [ADR 0021](docs/adr/0021-rex-stall-classification-and-fix-allowance.md), slice 2 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Changed

- **The fix-loop cap is five rounds, enforced by `assign`**. The skill said three in prose; Step 13 now stops on `fix_exhausted`.
