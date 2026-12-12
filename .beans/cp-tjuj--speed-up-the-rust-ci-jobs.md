---
# cp-tjuj
title: speed up the Rust CI jobs
status: in-progress
type: task
priority: normal
created_at: 2026-12-12T03:05:46Z
updated_at: 2026-12-12T03:47:22Z
---

Operator: do the four CI speed-ups (2026-12-11). Skip rust-macos on PRs with no Rust input, cache cargo on the PR job, split the bootstrap tests onto a second runner, keep the runner (macOS arm64 is the only supported one).

- [x] skip the macOS jobs when no Rust input changed (scripts/rust-relevant-changes.sh)
- [x] cache cargo on the crate job
- [x] split the bootstrap tests onto a second runner
- [x] runner unchanged (macOS arm64 is the only supported one)
- [ ] review, merge
