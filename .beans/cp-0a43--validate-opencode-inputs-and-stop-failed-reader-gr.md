---
# cp-0a43
title: Validate OpenCode inputs and stop failed reader groups
status: in-progress
type: bug
priority: normal
created_at: 2027-01-01T22:03:17Z
updated_at: 2027-01-01T22:09:13Z
---

Harden the scoped patch driver from PR #285. Address the review findings and #286 without changing the CLI shape or who can apply a patch.

- [x] Reproduce tracked path confusion, overlapping edits and silent prompt truncation.
- [x] Fix input validation and add acceptance cases at the limits.
- [x] Stop active reader process groups on deadline or a sibling failure, and clarify Go and exit behavior.
- [ ] Verify the CLI, repository checks and patch release fragment.
