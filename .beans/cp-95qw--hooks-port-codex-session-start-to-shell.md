---
# cp-95qw
title: 'hooks: port codex-session-start to shell'
status: completed
type: task
created_at: 2026-12-11T16:45:41Z
updated_at: 2026-12-11T16:45:41Z
---

Item 7 of the Trellis goal. Replace hooks/codex-session-start.py with a Bash script on hooks/bounded-run.sh, keep the contract, port the tests.

- [x] `hooks/codex-session-start.sh` on `hooks/bounded-run.sh`, same stdin/argv/stdout/exit contract
- [x] `hooks/tests/test_codex_session_start.sh` (62 checks; the Python suite's 3 process-group timeout tests are now `hooks/tests/test_bounded_run.sh` plus check 13)
- [x] `hooks/hooks.json`, README hook row, README direct-Python paragraph removed, `docs/codex-setup.md`

## Summary of Changes

The Codex SessionStart adapter is a Bash script needing `jq`, not Python 3.11. Item 7 of the Trellis goal.
