---
# cp-m80r
title: 'rex-teamlead: parallel review lenses with wait-for-all (#162)'
status: scrapped
type: feature
priority: low
tags:
    - gh-162
created_at: 2026-12-08T23:52:28Z
updated_at: 2026-12-09T01:08:14Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/162 — the issue holds the detail and discussion.

- [ ] Allow several read-only reviewers on one candidate
- [ ] Wait for every verdict before the gate

## Reasons for Scrapping

Several reviewers on one candidate multiply seats and usage for the same evidence: the independent reviewer plus the optional designer and architect already cover distinct concerns, and a lens is a brief sentence, not a role. If a lens proves worth a seat, it can be a named adviser, which the skill already supports.
