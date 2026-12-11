---
# cp-8sf0
title: 'status hook: a records directory hidden by a macOS ACL reads as absent (#205)'
status: completed
type: bug
priority: low
created_at: 2026-12-11T18:46:56Z
updated_at: 2026-12-11T18:46:56Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/205 — the issue holds the detail.

- [x] proven_absent requires the nearest ancestor to list no entry for the missing name, else the state is unknown
- [x] macOS test: a records directory with a deny-readattr ACL reads as state unknown (shown failing before the change)

## Summary of Changes

`hooks/rex-team-status.sh` `proven_absent` now lists the nearest existing ancestor with find and treats a listed but unstattable name, or a listing error, as unknown. The ACL case skips on non-macOS hosts.
