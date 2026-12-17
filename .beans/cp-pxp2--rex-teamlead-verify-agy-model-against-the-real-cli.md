---
# cp-pxp2
title: 'rex-teamlead: verify agy --model against the real CLI (#141)'
status: completed
type: task
priority: low
tags:
    - gh-141
created_at: 2026-12-08T23:52:25Z
updated_at: 2026-12-17T21:08:16Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/141 — the issue holds the detail and discussion.

- [x] Verify the agy model selection in a real Rex tab and check the team launcher arguments separately
- [x] Record the result in a test or recorded contract
- [x] Try agy as a reviewer

## Summary of Changes

The real CLI startup event in Rex matched the exact model from agy models. Recorded the selection in references/safe-spawn.md and the launcher fixture. The synthetic reviewer attempt returned quota exhaustion, so it produced no verdict. This checks the model contract without starting a team round.
