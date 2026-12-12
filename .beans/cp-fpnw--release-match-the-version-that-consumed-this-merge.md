---
# cp-fpnw
title: 'release: match the version that consumed this merge’s fragments'
status: completed
type: bug
priority: normal
created_at: 2026-12-12T07:26:17Z
updated_at: 2026-12-12T07:27:40Z
---

During cp-hsja verification the #250 merge b19d659 was followed by the release of #249 before its own release. The lookup returned 3.14.0 instead of 3.15.0.

- [x] Reproduce overlapping releases and an unconsumed fragment.
- [x] Match release commits to changed fragments and preserve legacy histories.
- [x] Check the live merge pair and update release guidance.

## Summary of Changes

Reproduced the older assignment masking a pending or released fragment. The helper now matches first-parent release deletions to the fragments introduced by the merge. Verified 11 checks and the four live PR merges #247 through #250, returning 3.12.0 through 3.15.0 respectively.
