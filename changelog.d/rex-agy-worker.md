---
bump: minor
---

### Added

- `rex-team.sh spawn --agent agy` seats the Antigravity CLI as a developer or an independent reviewer; `--model` and `--effort` are optional. Allow-all is `--dangerously-skip-permissions`; `--safe` drops it. Its folder-trust dialog surfaces as `not_ready` and is answered once in the worker's tab (#100, ADR 0040)
- The task record moves to `schema_version` 12, which admits the worker agent `agy`; older records migrate unchanged
