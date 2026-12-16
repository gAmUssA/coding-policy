---
# cp-tgoj
title: 'rexlead: test_bash_that_cannot_start_is_invalid fails under load'
status: completed
type: bug
priority: normal
created_at: 2026-12-10T17:51:35Z
updated_at: 2026-12-16T06:44:46Z
---

commands::gate::check::tests::test_bash_that_cannot_start_is_invalid failed once on 2026-12-10 during scripts/run-tests.sh while a second heavy process ran beside it (100 passed, 1 failed in that binary), and passed in every run alone, before and after. Seen on branch fix/rexlead-source-bundle, which does not touch the crate. Find what the test races on (process start or a timing bound) and make it deterministic.

- [x] Inspect the archived failing assertion and exercise the test under concurrent load.
- [x] Force the startup error before fork, retain a real Bash success case and repeat the concurrent runs.

## Summary of Changes

An invalid shell name with an embedded NUL deterministically exercises the startup error before fork. Keep the real Bash success control. All 24 runs across three parallel processes passed both before and after. The archived failure reached the reason assertion after an invalid result with no exit code. The exact historical signal or timeout is unknown.
