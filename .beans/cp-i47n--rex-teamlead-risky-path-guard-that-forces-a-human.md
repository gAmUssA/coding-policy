---
# cp-i47n
title: 'rex-teamlead: risky-path guard that forces a human decision (#158)'
status: scrapped
type: feature
priority: low
tags:
    - gh-158
created_at: 2026-12-08T23:52:26Z
updated_at: 2026-12-17T21:08:42Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/158 — the issue holds the detail and discussion.

- [ ] Decide the default risky-path list and per-repo override
- [ ] Add the check with reject and accept tests
- [ ] Make a hit need the operator, and document it

## Reasons for Scrapping

A blanket path gate would interrupt ordinary solo releases for documentation, agent guidance and dependency edits even after review. Retain explicit scope and CI-change authorization, the risk-based team suggestion and the existing merge checks. No new path gate or automatic override.
