---
bump: minor
---

### Changed
- rex-teamlead: the developer, reviewer and tester spawn steps and the adviser and judge sequences run `suggest` before `spawn` and route `no_agent`; the reviewer and tester spawns pass `--model` and `--effort`.
- rex-teamlead: `suggest` returns a seated role's held kind as `pick` (`seated: true`), so the repeated spawn step after `not_ready` still reconnects (ADR 0043).

### Fixed
- rex-teamlead: `suggest` counts the queried role's own seat, so a rerun after the role is seated no longer reports its kind as unused (ADR 0043).
