---
# cp-ct9s
title: 'release: align evaluation and test diagnostics with merged workflow'
status: completed
type: task
priority: low
created_at: 2026-12-12T07:06:21Z
updated_at: 2026-12-12T15:17:06Z
---

Review follow-ups from #249 at 0b04481 and #248 at f454a1c. No additional runtime gates.

- [x] Update evals/scenario-5/criteria.json to score the reviewed head, verified merge, actual base refresh and cleanup order instead of a literal main checkout.
- [x] In skills/release/tests/test_verify_merge_ci.sh use a named cleanup returning zero and include expected, actual and captured diagnostics on assertion failures.
- [x] Clarify the missing-heading warning with retained help text in the hooks/beans-prime.sh header.

## Summary of Changes

PR #253 covered both diagnostics. Scenario 5 now starts at the stale review block, supplies a reviewed SHA and stable base, and scores merge and push verification before cleanup. Validated fixture JSON and the 100-point checklist.
