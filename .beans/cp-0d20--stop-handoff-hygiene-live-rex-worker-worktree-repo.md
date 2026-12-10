---
# cp-0d20
title: 'stop-handoff-hygiene: live Rex worker worktree reported as orphaned (#176)'
status: completed
type: bug
priority: high
tags:
    - gh-176
created_at: 2026-12-08T23:52:22Z
updated_at: 2026-12-10T05:50:19Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/176 — the issue holds the detail and discussion.

- [x] Skip worktrees a team record lists for an open worker
- [x] Test one orphaned and one live worktree

## Summary of Changes

The Stop hook collects worktree paths from the Rex team records and skips those held by a live worker. An unreadable record warns and reports nothing for removal. Tested live, forgotten and unreadable cases.
