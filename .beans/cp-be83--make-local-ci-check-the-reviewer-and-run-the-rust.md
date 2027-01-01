---
# cp-be83
title: Make local CI check the reviewer and run the Rust suite once
status: completed
type: task
priority: normal
created_at: 2027-01-01T04:31:07Z
updated_at: 2027-01-01T04:42:33Z
---

Implement the local checks from cp-49hy. Preserve all existing verdicts and the full Rex run.

- [x] Detect the four hidden reviewer modules in local and pinned Pyright. Test real file discovery.
- [x] Exercise the zero-test guard on a small real Cargo project with equivalent positive and negative cases.
- [x] Verify the full runner still executes every suite and compare timings.

## Evidence

The new discovery test caught all four missing reviewer paths before the move. Both Pyright 1.1.413 and 1.1.414 now analyze all 11 files and pass ten index tests. The new Cargo guard fixture passed 13 checks and took 1.8s in the full run, down from 106.2s. The full runner kept the same 59 suites after mapping the reviewer directory. All 760 real Rust tests passed. One serial run took 434.7s versus the historical 586.0s. Only the guard comparison isolates its change.

## Summary of Changes

Moved the Claude reviewer, its resources and tests to ci/claude-review and updated the workflow and Pyright scope. Check real discovery and use the CI Pyright pin in the unit job. Test Cargo summary handling with an offline two-target crate and run it in macOS CI.
