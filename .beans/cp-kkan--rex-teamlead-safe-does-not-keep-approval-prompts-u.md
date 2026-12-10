---
# cp-kkan
title: 'rex-teamlead: --safe does not keep approval prompts under a bypass default (#203)'
status: completed
type: bug
priority: high
tags:
    - gh-203
created_at: 2026-12-09T00:52:13Z
updated_at: 2026-12-10T05:00:32Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/203 — the issue holds the detail and discussion.

- [x] Pass claude ask-first flags with `--safe`
- [x] Test that `launch` carries claude's flags and that grok and codex refuse
- [x] Refuse `--safe` for grok, codex, agy, pi and copilot on a fresh spawn and on a held worker
- [x] Record ADR 0054; supersede the `--safe` sentences of ADR 0037, 0039 and 0040
- [x] Bump the task record to schema_version 13 and record launch_mode
- [x] Reject a missing, unknown, or inconsistent launch_mode at schema 13, including the allow_all pair
- [x] Live check: claude `--permission-mode default` beats a bypass default
- [x] Gate ask-first kinds with `ASK_FIRST_SINCE` at the record's version

## Summary of Changes

- `--safe` passes claude's `--permission-mode default` and is a usage error for grok, codex, agy, pi and copilot
- ADR 0054 records that decision and supersedes the `--safe` sentences of ADR 0037, 0039 and 0040
- Schema 13 records `launch_mode`. `ask-first` is admitted by `ASK_FIRST_SINCE` (`claude` at 13)
- A live check showed claude `--permission-mode default` beats a user-level bypass default
- grok and codex stay deferred to cp-55v9
