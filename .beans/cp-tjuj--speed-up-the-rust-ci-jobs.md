---
# cp-tjuj
title: speed up the Rust CI jobs
status: completed
type: task
priority: normal
created_at: 2026-12-12T03:05:46Z
updated_at: 2026-12-16T05:31:39Z
---

Operator: do the four CI speed-ups (2026-12-11). Skip rust-macos on PRs with no Rust input, cache cargo on the PR job, split the bootstrap tests onto a second runner, keep the runner (macOS arm64 is the only supported one).

- [x] skip the macOS jobs when no Rust input changed (scripts/rust-relevant-changes.sh)
- [x] cache cargo on the crate job
- [x] split the bootstrap tests onto a second runner
- [x] runner unchanged (macOS arm64 is the only supported one)
- [x] review, merge

## Summary of Changes

[PR #242](https://github.com/gAmUssA/coding-policy/pull/242) passed checks and merged as 1a653d3. The macOS jobs now skip unrelated PRs, cache crate builds and run bootstrap checks separately.
