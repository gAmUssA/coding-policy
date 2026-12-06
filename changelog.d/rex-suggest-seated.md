---
bump: minor
---

### Changed
- rex-teamlead: `suggest` keeps a seated role on its held kind whatever `--avoid` says, adds a `note` naming `down` as the way to change it, and keeps `candidates` least used first (ADR 0044, which supersedes ADR 0043).
- rex-teamlead: the judge spawn passes `--model`, and `no_agent` tells the lead to report the missing kinds and their install commands to the operator, never to install one.

### Fixed
- rex-teamlead: step numbering in the exhaustion and adviser sequences, and repo-relative `SKILL.md` paths in them.
