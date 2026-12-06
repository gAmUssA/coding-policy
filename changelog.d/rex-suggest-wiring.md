---
bump: patch
---

### Changed
- rex-teamlead: the developer, reviewer and tester spawn steps run `suggest` first and pass `--model` and `--effort`; the adviser and judge sequences take their `--agent` from it.

### Fixed
- rex-teamlead: `suggest` counts the queried role's own seat, so a rerun after the role is seated no longer reports its kind as unused.
