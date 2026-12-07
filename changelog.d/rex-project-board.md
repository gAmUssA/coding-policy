---
bump: minor
---
### Added

- **`rex-team.sh board`: a read-only, per-project board of every Rex team task** (issue #164, slice 1, ADR 0046). It reads every `$REX_TEAM_HOME/*.json` record without locking, migrating or writing, groups tasks by the main checkout of their `repo` so linked worktrees share a project, and derives each stage (`develop`, `check`, `review`, `test`, `gate`, `needs-human` or `unknown`) from recorded activity alone. A closed round, an adviser-only assignment, a tie, or a corrupt, older or newer record stays `unknown` with its reason, and never fails the board. The JSON carries a plain-text `markdown` view no wider than `--width`, with every dynamic value's control, escape and bidi characters shown escaped; `references/board.md` documents running it live in a Rex tab through `watch` and `jq`.
- **Per-project board columns in `.rex-team/board.json`**, operator-authored, versioned and display-only, read from the main checkout's working copy. Version 1 renames, reorders and combines the six stages; a missing file selects the defaults and an invalid one falls back to them with a visible diagnostic (`skills/rex-teamlead/references/board-settings.md`).
