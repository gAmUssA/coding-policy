---
bump: minor
---
### Fixed

- **`spawn --safe` states each accepting kind's ask-first mode** (issue #203, ADR 0054). Omitting the allow-all flag left a bypass setting in the operator's own config in force. claude and grok now get `--permission-mode default`. Codex gets `--ask-for-approval on-request` with `--sandbox workspace-write`. agy, pi and copilot document no ask-first flag, and copilot's `defaultPermissionMode` allow-all or an inherited `COPILOT_ALLOW_ALL` bypasses prompts, so `--safe` on those kinds is a usage error that names the kind. `launch` carries the flags. A reconnected worker's `launch` is rebuilt from the recorded `allow_all`. The live check that a bypass config loses still needs a real agent session and is the manual procedure in `skills/rex-teamlead/references/safe-spawn.md`.
