---
# cp-8imf
title: Improve evidence handling for local Rex reviews
status: completed
type: task
priority: low
created_at: 2026-12-17T17:46:23Z
updated_at: 2026-12-17T21:03:55Z
---

Follow-up to Coding Policy PR #268 (cp-pff4). Current releases work on UTF-8 changes. The review fails closed on legacy text encodings and the diagnostic could identify the cause.

- [x] Add a non-UTF-8 diff and filename fixture. Preserve path identity and report encoding failures accurately.
- [x] Evaluate preferring verified installed policy over consumer-edited headings. Keep the committed-policy case covered.
- [x] Name Rex BLOCK explicitly in Step 5. Keep the existing CI discovery coverage for both Rex test suites.

- [x] Check installed self-review evidence after ACR rewrites the literal path guard for skills/release/references/rex-review.md. Use the in-tree watcher for this repository. The consumer path reads the installed reference directly.

## Summary of Changes

Covered raw path bytes, legacy text, competing policy sources and the self-review reference. Git quotes paths independently of user settings. Non-UTF-8 text now stops before dispatch with a specific encoding diagnostic. The managed policy takes precedence and the reference path survives ACR rewriting. All 21 review integration cases passed.
