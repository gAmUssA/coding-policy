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

`publish.yml` gains a macOS `rust` job that pins the tip of `main`, runs `.github/actions/rust-checks` and hands the SHA to `publish`, which checks out exactly it. `scripts/check-gated-tip.sh` fails the job when a release commit already sits after the pinned SHA (a re-run of only the failed jobs). `scripts/push-release.sh` no longer rebases the runner checkout: a rejected push cherry-picks the release commit onto the new tip in a throwaway worktree and pushes from there, failing only on a conflict or a second rejection. ADR 0057 records it, superseding the rebase clause of ADR 0003; the tests cover a mid-run merge with and without a conflict and the failed-jobs re-run.
