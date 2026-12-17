---
# cp-0qpk
title: 'rex-teamlead: detect a restarted Rex server and keep pane text before closing (#163)'
status: scrapped
type: feature
priority: low
tags:
    - gh-163
created_at: 2026-12-08T23:52:28Z
updated_at: 2026-12-17T21:08:42Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/163 — the issue holds the detail and discussion.

- [ ] Store the Rex server instance id per worker
- [ ] Report `lost` on a mismatch
- [ ] Save pane text before `down` closes a tab

## Reasons for Scrapping

Keep restart recovery through the retained worktree and nonce-bound report. The restart tests cover recovery and a missing report cannot count as delivery. A dedicated lost status is still a possible diagnostic, but no incident here calls for new per-worker state. Avoid saving unredacted pane transcripts, which can contain private output. No instance-ID migration or capture was added.
