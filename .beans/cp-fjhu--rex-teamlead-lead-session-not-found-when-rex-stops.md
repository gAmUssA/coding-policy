---
# cp-fjhu
title: 'rex-teamlead: lead session not found when Rex stops exporting REX_SESSION (#175)'
status: completed
type: bug
priority: high
tags:
    - gh-175
created_at: 2026-12-08T23:52:23Z
updated_at: 2026-12-09T01:08:13Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/175 — the issue holds the detail and discussion.

- [x] Fall back to `rex whoami` when `REX_SESSION` is unset
- [x] Test the fallback and update Step 1

## Summary of Changes

`rex-session.sh` resolves the lead session from `rex whoami --json` when only `REX_BLOCK` is exported. `rex-team.sh` and `hooks/rex-team-stop.sh` call it before they read `REX_SESSION`. Tests cover the resolver, the launcher and the Stop hook; Step 1 names the fallback.
