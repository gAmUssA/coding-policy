---
# cp-4g6j
title: 'publish: gate Rust on the exact source published (#191)'
status: completed
type: task
priority: normal
tags:
    - gh-191
created_at: 2026-12-08T23:52:24Z
updated_at: 2026-12-09T01:08:13Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/191 — the issue holds the detail and discussion.

- [x] Decide how publication binds to validated source
- [x] Test a mid-run merge carrying a changelog fragment

## Summary of Changes

`publish.yml` gains a macOS `rust` job that pins the tip of `main`, runs `.github/actions/rust-checks` and hands the SHA to `publish`, which checks out exactly it. `scripts/push-release.sh` no longer rebases: a rejected push fails with nothing published and the queued run assembles from the new tip. ADR 0057 records it; the push test covers a mid-run merge with and without a conflict.
