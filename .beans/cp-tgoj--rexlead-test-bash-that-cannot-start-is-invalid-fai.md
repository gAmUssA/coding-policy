---
# cp-tgoj
title: 'rexlead: test_bash_that_cannot_start_is_invalid fails under load'
status: todo
type: bug
created_at: 2026-12-10T17:51:35Z
updated_at: 2026-12-10T17:51:35Z
---

commands::gate::check::tests::test_bash_that_cannot_start_is_invalid failed once on 2026-12-10 during scripts/run-tests.sh while a second heavy process ran beside it (100 passed, 1 failed in that binary), and passed in every run alone, before and after. Seen on branch fix/rexlead-source-bundle, which does not touch the crate. Find what the test races on (process start or a timing bound) and make it deterministic.
