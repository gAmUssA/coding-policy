---
bump: patch
---
### Fixed

- **Claude Code Stop hooks run again**. The `nativeHooks.claude-code.Stop` entries declared `"command": "bash"` with the script in `args`. Tessl copies native hooks into `.claude/settings.json` unchanged, and Claude Code runs only a hook's `command` string, so each Stop hook ran bare `bash`, which read the hook's JSON payload on stdin as a script and exited 127 ("Stop hook failed, exit 127" on every stop). `stop-handoff-hygiene.sh` and `rex-team-stop.sh` never ran. Both are now single command strings, matching the native SessionStart hook and the Codex Stop hooks. `hooks/tests/test_stop_handoff_hygiene.sh` pins the shape: no claude-code native hook may use `args`, and Stop runs the two scripts in order (red on the previous manifest, green now). Consumers pick the fix up on the next `tessl install`.
