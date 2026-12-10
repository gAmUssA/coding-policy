---
bump: patch
---
### Fixed

- **A lead terminal that exports no `REX_SESSION` is still found** (issue #175). Rex 1.0.2-preview.1 stopped exporting it to a resumed terminal, so `team up` bound no lead and the Stop gate stayed silently off. `skills/rex-teamlead/rex-session.sh` resolves the session from `rex whoami --json` (`session_id`) when only `REX_BLOCK` is set; `rex-team.sh` and `hooks/rex-team-stop.sh` call it and warn when it cannot answer. Step 1 of `skills/rex-teamlead/SKILL.md` names the fallback. Tests: `skills/rex-teamlead/tests/test_rex_session.sh`, the launcher suite and the Stop hook suite.
