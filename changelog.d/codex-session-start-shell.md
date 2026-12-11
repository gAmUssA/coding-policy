---
bump: minor
---
### Changed

- **The Codex SessionStart adapter is a Bash script**. `hooks/codex-session-start.sh` replaces `hooks/codex-session-start.py` with the same stdin, argv, stdout and exit contract, and runs each child hook under `hooks/bounded-run.sh` instead of its own process-group code. Codex now needs Bash and `jq`, not Python 3.11 (ADR 0061); a host without `jq` gets an error naming it. `hooks/hooks.json` registers the new script; the README names it and drops the direct-Python exception paragraph for it. The suite is `hooks/tests/test_codex_session_start.sh`, 64 checks including a child past its deadline whose process group is stopped, a hook outside `hooks/session-start-hooks.txt` that never runs, and the manifest and Stop-handler parity checks. A guard check shown failing: with the allowed-list test disabled, four checks go red.
