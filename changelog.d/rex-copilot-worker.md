---
bump: minor
---

### Added

- `rex-team.sh spawn --agent copilot` seats the GitHub Copilot CLI as a developer or an independent reviewer; `--model` and `--effort` (as `--reasoning-effort`) are optional. Allow-all sets `COPILOT_ALLOW_ALL=true` (which also trusts the worktree) with `--allow-all-tools --allow-all-paths --no-ask-user`; `--safe` drops them (#101, ADR 0039)
- `assign` to a copilot worker presses Enter again until its status moves, because copilot can drop the first Enter while it loads startup state; a worker that never reacts is `delivery_unconfirmed`
- The task record moves to `schema_version` 11, which admits the worker agent `copilot`; older records migrate unchanged
