---
bump: patch
---
### Fixed

- **The Stop hook no longer offers a live Rex worker's worktree for removal** (issue #176, ADR 0055). `hooks/stop-handoff-hygiene.sh` reads the Rex team records and asks the live Rex server whether each worker's block still exists; a live worker's worktree stays off the orphaned-worktree report, and a stale record protects nothing. A record that is malformed or not the current `schema_version`, a symlinked record, an unlistable records directory, or a Rex that does not answer within its deadline (`hooks/bounded-run.sh`) offers no worktree for removal and warns (`skills/rex-teamlead/state-schema.md` Worktree Reader). Tests cover live, stale, forgotten, symlinked, malformed and unavailable cases.
