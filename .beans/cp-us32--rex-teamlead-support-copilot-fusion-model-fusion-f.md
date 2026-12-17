---
# cp-us32
title: 'rex-teamlead: support Copilot Fusion (--model fusion --fusion-tier) (#165)'
status: completed
type: feature
priority: low
tags:
    - gh-165
created_at: 2026-12-08T23:52:29Z
updated_at: 2026-12-17T21:06:05Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/165 — the issue holds the detail and discussion.

- [x] Map `--effort` to `--fusion-tier` for `--model fusion`
- [x] Test the launch arguments
- [x] Try a Fusion reviewer live

## Summary of Changes

Copilot Fusion maps standard, high and max tiers on launch and reconnect. High is the minimum for judges and architects. All 106 session_spawn tests passed. Copilot CLI 1.0.127 in a background Rex tab accepted --model fusion --fusion-tier standard, reviewed a synthetic change without project access and returned PASS. See ADR 0078.
