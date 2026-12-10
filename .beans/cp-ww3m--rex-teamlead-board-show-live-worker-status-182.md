---
# cp-ww3m
title: 'rex-teamlead board: show live worker status (#182)'
status: scrapped
type: feature
priority: normal
tags:
    - gh-182
created_at: 2026-12-08T23:52:26Z
updated_at: 2026-12-09T01:08:13Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/182 — the issue holds the detail and discussion.

- [ ] Read each seated worker's live status
- [ ] Show it on the board, `unknown` when unreachable

## Reasons for Scrapping

Trellis 0.1.1 (gAmUssA/trellis) already follows each worker's live Rex program status per bean (`◐` working, `⚑` waiting, `✗` failed, `✓` done) and pins waiting or failed work under NEEDS YOU. Adding the same live query to `rex-team.sh board` would duplicate it and change ADR 0046 (records only, no live query) for a second consumer. `board` stays the records-and-usage JSON Trellis reads (`--team`).
