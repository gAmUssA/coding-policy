---
bump: minor
---
### Added

- **`rex-teamlead` retrospectives and standup**. `team retro` saves an immutable retrospective (a digest computed from the task record, then the lead's conclusions) with its hash and what it counted; `team retros` lists them and shows one after checking its hash; `team standup` prints each worker's live state, assignments, fix rounds, check and open obligations as a fixed-width table. The skill gains Step 21 (before the workers close, so the digest still counts them) and every later step moves by one. The task record is `schema_version` 8 (additive, owner-migrated). See [ADR 0028](docs/adr/0028-rex-retrospectives-and-standup.md), slice 9 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Fixed

- **The Rex Stop gate reads every record version from 7 to the current one**. It accepted only version 7, which a schema bump would have silenced.
