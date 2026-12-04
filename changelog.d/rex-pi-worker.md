---
bump: minor
---

### Added

- `rex-team.sh spawn --agent pi --model <provider>/<id>` seats a pi developer; `--effort` is its thinking level. Pi is developer-only: a read-only role is exit 2. Pi without `--model` is exit 2 (#93, ADR 0038)
- `spawn` for pi captures the tab's footer and exits 1 `model_mismatch` unless it names the requested model, so a fallback to pi's default model is refused
