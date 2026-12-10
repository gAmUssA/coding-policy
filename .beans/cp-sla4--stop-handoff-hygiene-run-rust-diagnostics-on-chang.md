---
# cp-sla4
title: 'stop-handoff-hygiene: run Rust diagnostics on changed .rs files (#187)'
status: completed
type: task
priority: normal
tags:
    - gh-187
created_at: 2026-12-08T23:52:24Z
updated_at: 2026-12-09T01:08:13Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/187 — the issue holds the detail and discussion.

- [x] Run rustfmt and clippy on changed `.rs` files without building rexlead
- [x] Test the hook both ways

## Summary of Changes

`hooks/stop-handoff-hygiene.sh` puts the crate of each changed `.rs` file through `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings` under `hooks/bounded-run.sh`. Findings block, a missing cargo blocks with install guidance, a deadline is a note. ADR 0056 records it; tests fake cargo at the process boundary.
