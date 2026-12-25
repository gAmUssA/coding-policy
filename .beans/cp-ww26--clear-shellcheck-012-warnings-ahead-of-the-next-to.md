---
# cp-ww26
title: Clear ShellCheck 0.12 warnings ahead of the next toolchain update
status: completed
type: task
priority: low
created_at: 2026-12-25T00:00:24Z
updated_at: 2026-12-25T01:04:28Z
---

On ab8004a and the cp-vzjq branch, local ShellCheck 0.12.0 reports the same 34 warnings. The configured 0.11.0 gate passes. Reproduce with ShellCheck 0.12.0 on PATH and bash scripts/run-diagnostics.sh.

- [x] Avoid early grep exits in pipelines under pipefail (32 SC2337 warnings in check-changelog-fragment.sh and the post_review, resolve_publish_run, watch_pr_reviews and build_rexlead suites).
- [x] Quote two literal timeout values in test_decision_advice.sh (SC2209).
- [x] Verify both ShellCheck versions and run the affected suites. Keep CI configuration unchanged.

## Summary of Changes

Read stored values directly and consume full pipelines so early matches no longer cause SIGPIPE under pipefail. Quoted literal timeout values. A large valid ACR manifest failed against the old script and passed after the fix. All six affected suites passed. Both the pinned 0.11.0 and local 0.12.0 diagnostics passed across 104 scripts with no suppressions or CI changes.
