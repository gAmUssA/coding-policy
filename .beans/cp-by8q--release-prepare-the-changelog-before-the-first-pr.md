---
# cp-by8q
title: 'release: prepare the changelog before the first PR push'
status: todo
type: bug
priority: normal
tags:
    - daily-driver
created_at: 2026-12-12T02:27:07Z
updated_at: 2026-12-12T02:27:20Z
---

A plugin change should trigger one initial review with a complete diff.

## Evidence

- rule: skill-authoring, Step Structure. `skills/release/SKILL.md:16,27-35` requires passing the committed fragment check before proceeding. Lines 52-73 tell the agent to create, commit and push that entry after opening the PR. With a missing fragment, following Step 1 requires jumping ahead. With a valid one, Step 3 can trigger duplicate work.
- rule: context-artifacts, Versioning and CHANGELOG. `rules/context-artifacts.md:59-75` requires a single pending entry for the change. A Beans-only or internal change may need none. The publishing worktree retains this ordering.

## Acceptance

- [ ] Prepare any required entry before the readiness gate and first push. Reuse a valid entry and keep the existing release mode decision.
- [ ] Walk through a shipped change with and without an existing fragment, an internal change with none required and an ordinary app. Each opens the PR once with its complete verified diff.
- [ ] Preserve the hand-bump exception and update any cross-references affected by moving the instructions.

From the solo workflow review cp-lfkf at 23349d9.
