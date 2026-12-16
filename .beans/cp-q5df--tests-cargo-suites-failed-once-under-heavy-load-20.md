---
# cp-q5df
title: 'tests: cargo suites failed once under heavy load (#204)'
status: completed
type: bug
priority: normal
tags:
    - gh-204
created_at: 2026-12-09T00:52:14Z
updated_at: 2026-12-16T06:44:46Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/204 — the issue holds the detail and discussion.

- [x] Identify the reproducible failure and distinguish it from the unnamed failures in issue 204.
- [x] Remove the fixture dependency on an optional Git index write and verify under suppressed optional locks.

## Summary of Changes

Reproduced test_an_fsmonitor_that_reports_nothing_changed_is_not_trusted with GIT_OPTIONAL_LOCKS=0. A status refresh may omit the optional index write. Explicitly set the monitor-valid bit on the fixture before rewriting it. The same command passes and still checks both the hidden status and the actual dirty-file refusal. See cp-tgoj for the separate startup case. Issue 204 recorded no names, so this cannot identify the original run conclusively.
