---
# cp-ww26
title: Clear ShellCheck 0.12 warnings ahead of the next toolchain update
status: todo
type: task
priority: low
created_at: 2026-12-25T00:00:24Z
updated_at: 2026-12-25T00:00:24Z
---

On ab8004a and the cp-vzjq branch, local ShellCheck 0.12.0 reports the same 34 warnings. The configured 0.11.0 gate passes. Reproduce with ShellCheck 0.12.0 on PATH and bash scripts/run-diagnostics.sh.

- [ ] Avoid early grep exits in pipelines under pipefail (32 SC2337 warnings in check-changelog-fragment.sh and the post_review, resolve_publish_run, watch_pr_reviews and build_rexlead suites).
- [ ] Quote two literal timeout values in test_decision_advice.sh (SC2209).
- [ ] Verify both ShellCheck versions and run the affected suites. Keep CI configuration unchanged.
