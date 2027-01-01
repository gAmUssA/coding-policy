---
# cp-0a43
title: Validate OpenCode inputs and stop failed reader groups
status: completed
type: bug
priority: normal
created_at: 2027-01-01T22:03:17Z
updated_at: 2027-01-01T22:14:41Z
---

Harden the scoped patch driver from PR #285. Address the review findings and #286 without changing the CLI shape or who can apply a patch.

- [x] Reproduce tracked path confusion, overlapping edits and silent prompt truncation.
- [x] Fix input validation and add acceptance cases at the limits.
- [x] Stop active reader process groups on deadline or a sibling failure, and clarify Go and exit behavior.
- [x] Verify the CLI, repository checks and patch release fragment.

## Summary of Changes

Required an exact regular Git index entry, an unambiguous edit and a complete task. A failed reader now cancels its sibling without hiding the failure. Covered a running child process at deadline and the macOS exit race. Clarified reader consent on Go and the CLI exit codes. This resolves #286.

The original driver failed all three input regressions and the sibling failure test. The fixed driver passed 15 tests on Python 3.11 and 3.13, all three CLI checks, ten repeated provider refusal trials and all 63 repository suites. Diagnostics, Ruff, fragment, plugin and ACR checks passed. A local Inkling pair and lead proposed patches passing 8 dispatch and 14 booking tests on disposable fixtures. Go tests used a simulated provider.
