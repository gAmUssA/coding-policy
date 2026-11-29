---
bump: minor
---
### Added

- **`rex-teamlead` judge effort floor and launch proof**. A `judge` role spawns only with an `--effort` at or above `high` on its agent's scale (a missing, lower or unknown level exits 2 before anything starts), and every spawn returns `launch`, the agent's argv with the model and effort flags it was started with (a reconnect to a worker at another tier answers `tier_mismatch`). Rex measures no usage window and ranks no seat by headroom. No schema change. See [ADR 0026](docs/adr/0026-rex-round-tiers.md), slice 7 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).
