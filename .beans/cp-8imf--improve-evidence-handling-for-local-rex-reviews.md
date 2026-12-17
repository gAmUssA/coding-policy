---
# cp-8imf
title: Improve evidence handling for local Rex reviews
status: todo
type: task
priority: low
created_at: 2026-12-17T17:46:23Z
updated_at: 2026-12-17T17:59:43Z
---

Follow-up to Coding Policy PR #268 (cp-pff4). Current releases work on UTF-8 changes. The review fails closed on legacy text encodings and the diagnostic could identify the cause.

- [ ] Add a non-UTF-8 diff and filename fixture. Preserve path identity and report encoding failures accurately.
- [ ] Evaluate preferring verified installed policy over consumer-edited headings. Keep the committed-policy case covered.
- [ ] Name Rex BLOCK explicitly in Step 5. Keep the existing CI discovery coverage for both Rex test suites.

- [ ] Check installed self-review evidence after ACR rewrites the literal path guard for skills/release/references/rex-review.md. Use the in-tree watcher for this repository. The consumer path reads the installed reference directly.
