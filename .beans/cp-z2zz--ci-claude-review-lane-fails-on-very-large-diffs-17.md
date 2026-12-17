---
# cp-z2zz
title: 'ci: Claude review lane fails on very large diffs (#179)'
status: completed
type: bug
priority: normal
tags:
    - gh-179
created_at: 2026-12-08T23:52:23Z
updated_at: 2026-12-16T14:07:40Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/179 — the issue holds the detail and discussion.

- [x] Send deleted files by name only and bound the prompt
- [x] Give an over-long prompt its own message

## Summary of Changes

Use irreversible deletion headers and limit the UTF-8 prompt to 160,000 bytes. Include a bounded path summary on overflow, label partial reviews and classify provider length errors. All 19 reviewer tests passed.
