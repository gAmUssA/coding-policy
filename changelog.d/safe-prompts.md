---
bump: patch
---
### Fixed

- **`spawn --safe` states each agent's ask-first mode** (issue #203). Omitting the allow-all flag left a bypass setting in the operator's own config in force. claude and grok now get `--permission-mode default`, codex `--ask-for-approval on-request` with `--sandbox workspace-write`, and copilot keeps asking by leaving its allow-all flags unset. agy and pi document no ask-first flag (`agy --help`, `pi --help`), so `--safe` is a usage error that names the kind. `launch` carries the flags. A live check that a bypass config loses still needs a real agent session and is the manual procedure in `skills/rex-teamlead/SKILL.md` Step 4.
