---
# cp-4kvd
title: Distinguish finished Rex sessions from another lead between assignments
status: completed
type: task
priority: normal
created_at: 2026-12-16T05:35:30Z
updated_at: 2026-12-16T06:23:44Z
---

[PR #261](https://github.com/gAmUssA/coding-policy/pull/261) quality feedback on e65bd08. After another lead opens a task and before it launches the first worker, the session can be a live idle shell with no workers or obligations. A quiet interval can look identical to a finished task. The current command is read-only. Killing still requires explicit consent and a recheck, which cannot by itself establish that the other lead has finished.

- [x] Verify the behavior with two isolated lead fixtures, including an already completed round whose lead terminal still exists.
- [x] Distinguish a live handoff if reliable evidence exists. Otherwise make the ambiguity explicit when offering to close it. Preserve opt-in and full-ID matching.

## Summary of Changes

Used the real launcher and record store with two isolated lead identities and a fake Rex. For lead B, a full down of an empty round and a fresh up before spawn had identical worker, obligation, lead and ledger evidence. Lead A saw both as idle. The skill now explicitly warns of that ambiguity, requires confirmation the round finished, and rechecks the task and full ID before closing. No automatic kill.
