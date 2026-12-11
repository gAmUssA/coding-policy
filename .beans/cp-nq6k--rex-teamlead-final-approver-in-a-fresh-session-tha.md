---
# cp-nq6k
title: 'rex-teamlead: final approver in a fresh session that writes the PR body (#161)'
status: scrapped
type: feature
priority: low
tags:
    - gh-161
created_at: 2026-12-08T23:52:27Z
updated_at: 2026-12-09T01:08:14Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/161 — the issue holds the detail and discussion.

- [ ] Decide whether the extra agent per round is worth it
- [ ] Add a read-only approver role that drafts the PR body

## Reasons for Scrapping

The lead already ends a round on the independent reviewer's verdict and the operator's own release approval; a third read-only session that re-reads the same ledger to write a PR body adds a round and a seat for text the lead can assemble from the ledger. The risky-path guard (#158) is the part that changes behavior, and it stands alone.
