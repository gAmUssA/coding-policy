---
bump: patch
---
### Fixed

- **Claude Code no longer reports a failed SessionStart hook after compaction**. `tessl hook run` (0.128.0) rejects `source: "compact"` for Claude Code and `fork` for Codex, and the portable hook declared no matcher. It now matches `startup|resume|clear`. Claude Code still gets every status on compaction from its native entry. Codex through Tessl, Gemini and Cursor accepted `compact`; where they apply the matcher, they no longer get statuses on that source.
