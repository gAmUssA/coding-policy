---
# cp-rnba
title: Run independent checks in parallel on the same commit
status: completed
type: task
priority: normal
created_at: 2027-01-01T04:36:26Z
updated_at: 2027-01-01T04:59:07Z
---

Implement the release and Linux timing experiments from cp-49hy. Preserve diagnostics, the complete suite inventory, the real macOS builds, both push workflows, exact-source gating and dispatch rehearsals.

- [x] Pin once inside the release queue. Check Rust, bootstrap and Linux independently and join before assembly.
- [x] Test the workflow and guarded failures, including a stale pin, a missing check and the clean dispatch path.
- [x] Run two Linux groups from one inventory. Keep serial as the default and verify failure handling and suite parity.
- [x] Record the delivery decision and compare the tested workflow against the baseline.

## Review follow-up from #280

- [x] Mention the Pyright discovery check in the development CI release note and clarify that the full Rust suite runs separately from the small guard fixture.

## Local evidence

The wiring suite rejected the old serial workflow and six broken variants, including a missing bootstrap dependency and a checkout using a different SHA. The gated-tip and release-tip fixtures passed. The runner suite passed 40 cases covering a two-group handshake, missing summaries, duplicates, empty groups, interpreter faults and failures from both groups.

The integration trial ran the same 59 suites exactly once per path in serial and parallel. On one Mac, serial took 434.7s and parallel took 265.1s. Both runs passed all 760 in-place Rust tests. Hosted timing still needs its own measurement.

A clean local dispatch rehearsal assembled the fragment and validated the package without writing a tag or publishing. The expanded wiring test rejected ten broken variants. The final serial check took 400.2s, with the same suite inventory and pass count as the parallel trial. The hosted dispatch and timing comparison belong to the PR before merge.

## Summary of Changes

[ADR 0080](../docs/adr/0080-parallel-release-checks.md) records the release queue, pinned commit, three validation jobs and single write job. Both Linux workflows opt into two groups after diagnostics. The runner verifies complete results while preserving serial mode and the existing JSON format. The release note and fixture comment also address both suggestions from PR #280.
