---
bump: minor
---
### Added

- **`rex-team-stop` Stop hook for the Rex lead**. `team up` binds a round to the lead's terminal (`lead_session`, the task record is `schema_version` 7, additive and owner-migrated), and `hooks/rex-team-stop.sh` blocks that lead's stop once per handoff chain while a worker's latest assignment has no delivered report or an obligation is open; a stowed handoff note newer than all of them releases it. It reads task records only and allows the stop on any failure. Wired for Claude Code and Codex. See [ADR 0027](docs/adr/0027-rex-supervision-stop-gate.md), slice 8 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).
