---
# cp-uqto
title: Run local Liquid duplicate advice and require approved Jev image comparisons
status: completed
type: feature
priority: normal
created_at: 2026-12-16T14:15:04Z
updated_at: 2026-12-16T14:23:54Z
---

- [x] Exercise Liquid and Decider against the local protocol.
- [x] Add opt-in image comparison through the scoped launcher.
- [x] Verify no automatic escalation and preserve all repair gates.

## Summary of Changes

Verified the local modes against all 25 frozen pairs on two loopback servers. Both reproduced the previous outcomes. All 41 adapter checks passed. Dotfiles PR 26 added a separately approved pair preview. Kept automatic escalation disabled under ADR 0075.
