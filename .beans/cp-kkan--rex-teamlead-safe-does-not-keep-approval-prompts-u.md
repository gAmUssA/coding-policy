---
# cp-kkan
title: 'rex-teamlead: --safe does not keep approval prompts under a bypass default (#203)'
status: in-progress
type: bug
priority: high
tags:
    - gh-203
created_at: 2026-12-09T00:52:13Z
updated_at: 2026-12-10T04:36:32Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/203 — the issue holds the detail and discussion.

- [x] Pass claude ask-first flags with `--safe`
- [x] Test that `launch` carries claude's flags and that grok and codex refuse
- [x] Refuse `--safe` for grok, codex, agy, pi and copilot on a fresh spawn and on a held worker
- [x] Record ADR 0054; supersede the `--safe` sentences of ADR 0037, 0039 and 0040
- [x] Bump the task record to schema_version 13 and record launch_mode
- [x] Reject a missing, unknown, or inconsistent launch_mode at schema 13, including the allow_all pair
- [x] Live check: claude `--permission-mode default` beats a bypass default
- [ ] live-verify grok and codex ask-first, then add them to safe_flags
