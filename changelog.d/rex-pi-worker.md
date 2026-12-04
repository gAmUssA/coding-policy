---
bump: minor
---

### Added

- `rex-team.sh spawn --agent pi --model <provider>/<id>` seats a pi developer; `--effort` is its thinking level. Pi is developer-only: a read-only role is exit 2. Pi without `--model` is exit 2 (#93, ADR 0038); a malformed `--model` is exit 2
- `spawn` for pi captures the tab's footer and exits 1 `model_mismatch` unless it names the requested model, so a fallback to pi's default model is refused; it then closes the tab and removes the worker and the worktree it created, so a retry is a fresh spawn; the first `assign` to a pi worker repeats the check
- The task record moves to `schema_version` 10, which admits the worker agent `pi`; older records migrate unchanged
