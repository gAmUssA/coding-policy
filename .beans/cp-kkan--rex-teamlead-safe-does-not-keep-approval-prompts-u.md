---
# cp-kkan
title: 'rex-teamlead: --safe does not keep approval prompts under a bypass default (#203)'
status: in-progress
type: bug
priority: high
tags:
    - gh-203
created_at: 2026-12-09T00:52:13Z
updated_at: 2026-12-10T03:08:49Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/203 — the issue holds the detail and discussion.

- [x] Pass claude, grok and codex ask-first flags with `--safe`
- [x] Test that `launch` carries those flags
- [x] Refuse `--safe` for agy, pi and copilot on a fresh spawn and on a held worker
- [x] Record ADR 0054; supersede the `--safe` sentences of ADR 0037, 0039 and 0040
- [x] Bump the task record to schema_version 13 and record launch_mode
- [x] Reject a missing, unknown, or inconsistent launch_mode at schema 13
- [ ] Check live that a bypass default does not win for claude, grok or codex

The live check stays open. This round did not start an agent session. The procedure is a fresh spawn in `skills/rex-teamlead/references/safe-spawn.md`.
