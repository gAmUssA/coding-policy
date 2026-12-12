---
# cp-tjuj
title: speed up the Rust CI jobs
status: in-progress
type: task
priority: normal
created_at: 2026-12-12T03:05:46Z
updated_at: 2026-12-12T03:05:46Z
---

Operator: do the four CI speed-ups (2026-12-11). Skip rust-macos on PRs with no Rust input, cache cargo on the PR job, split the bootstrap tests onto a second runner, keep the runner (macOS arm64 is the only supported one).
