---
# cp-mbm4
title: Measure Rex round time and limit repeated waits
status: todo
type: task
created_at: 2026-12-16T05:02:29Z
updated_at: 2026-12-16T05:02:29Z
---

The cp-ofgv convergence pilot spent 487 and 479 seconds running the local suite on the first two candidates, including one with a missing diagnostic tool. A single independent review took nearly ten minutes. A cap on writer repairs does not bound time spent waiting or repeating verification. The reviewer found two reproducible defects. Preserve independent verification.

- [ ] Use the round ledger to separate time spent waiting, checking and repairing.
- [ ] Evaluate a focused check before full verification and a visible review deadline. Preserve all required checks on the final commit and never treat a timeout as approval.
