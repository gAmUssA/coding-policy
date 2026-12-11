---
# cp-3crg
title: 'cleanup: deferred review advisories (#199)'
status: in-progress
type: task
priority: low
tags:
    - gh-199
created_at: 2026-12-08T23:52:25Z
updated_at: 2026-12-11T05:53:58Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/199 — the issue holds the detail and discussion.

- [x] Re-check each item against the Rust code
- [x] Fix the advisories that still apply and are small: the `code-comments` rule's two wording points, the "ported from" clauses, the `.gitattributes` note
- [ ] Replace the remaining `team.py` provenance comments (about 450 sites in `rexlead/src` and `tests`) with the behavior each comment states
- [ ] #177: upgrade notes for `tessl update --yes` skipping breaking updates, ADR 0015 and 0045 status lines, the `review-severity` carve-out wording, the stale `prune-worktrees.sh` comment in `hooks/tests/test_stop_handoff_hygiene.sh`, eval scenario 9 wording, README hook-list grammar
- [x] #183: duplicate keys in the owner record reader (the board view comments went with the retired `rex-board` skill, ADR 0058)
- [ ] #192: the four-line note in `skills/rex-teamlead/build-rexlead.sh`
- [ ] #195: the module-wide `#![allow(dead_code)]` in `tests/support`, `tests/fake_rex` and `tests/gate_support`, as per-item allows with a reason
