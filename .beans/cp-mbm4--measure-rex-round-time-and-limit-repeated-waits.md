---
# cp-mbm4
title: Measure Rex round time and limit repeated waits
status: completed
type: task
priority: normal
created_at: 2026-12-16T05:02:29Z
updated_at: 2026-12-16T06:34:44Z
---

The cp-ofgv convergence pilot spent 487 and 479 seconds running the local suite on the first two candidates, including one with a missing diagnostic tool. A single independent review took nearly ten minutes. A cap on writer repairs does not bound time spent waiting or repeating verification. The reviewer found two reproducible defects. Preserve independent verification.

- [x] Use the round ledger to separate time spent waiting, checking and repairing.
- [x] Evaluate a focused check before full verification and a visible review deadline. Preserve all required checks on the final commit and never treat a timeout as approval.

## Pilot evidence from cp-ofgv, PR #261

Authority to final tester verdict took 54m41s, from 04:18:24 to 05:13:05 UTC. The three check runs spent 487.01, 479.45 and 490.58 seconds on the full suite, 24m17s in total. Package to last verdict took 9m52s on the first review and 2m38s on the recheck. Remaining time includes development, diagnostics and handoffs. Two repairs used. GitHub review required a separate release correction followed by 61 passing suites, outside those timings.

## Summary of Changes

Added opt-in fail-fast execution, quick checks first, and a visible limit of two default waits per review or test assignment. A timeout never counts as approval. The new CLI test failed on the old parser, then all 65 check integration tests passed. The ordinary command still runs every check.

Clarified that Steps 17 and 19 only borrow non-timeout recovery from the developer wait, so its repeat instruction cannot override the review limit.
