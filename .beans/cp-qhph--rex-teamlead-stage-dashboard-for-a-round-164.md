---
# cp-qhph
title: 'rex-teamlead: stage dashboard for a round (#164)'
status: completed
type: feature
priority: normal
tags:
    - gh-164
created_at: 2026-12-08T23:52:25Z
updated_at: 2026-12-16T14:36:32Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/164 — the issue holds the detail and discussion.

- [ ] Show checks per command
- [x] Record release evidence
- [ ] Show backlog items
- [x] Present the round inside Trellis instead of a second dashboard

## Summary of Changes

Added optional round detail to the existing Rex board, including bounded check results and candidate-specific observations. Trellis bean trellis-x4i3 shows the backlog, Needs You, the selected bean and the read-only R view for independently named rounds. Tested at 40 and 120 columns. ADR 0076 records the choice of Trellis.
