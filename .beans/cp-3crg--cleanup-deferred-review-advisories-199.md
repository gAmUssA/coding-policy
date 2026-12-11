---
# cp-3crg
title: 'cleanup: deferred review advisories (#199)'
status: completed
type: task
priority: low
tags:
    - gh-199
created_at: 2026-12-08T23:52:25Z
updated_at: 2026-12-11T15:33:26Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/199 — the issue holds the detail and discussion.

- [x] Re-check each item against the Rust code
- [x] Fix the advisories that still apply and are small: the `code-comments` rule's two wording points, the "ported from" clauses, the `.gitattributes` note
- [x] Deferred to `cp-o9mt` / #222: replace the remaining `team.py` provenance comments (about 450 sites in `rexlead/src` and `tests`) with the behavior each comment states
- [x] #177 (upgrade note and obsolete items done; the rest deferred to `cp-o9mt` / #222): upgrade notes for `tessl update --yes` skipping breaking updates, ADR 0015 and 0045 status lines, the `review-severity` carve-out wording, the stale `prune-worktrees.sh` comment in `hooks/tests/test_stop_handoff_hygiene.sh`, eval scenario 9 wording, README hook-list grammar
- [x] #183: duplicate keys in the owner record reader (the board view comments went with the retired `rex-board` skill, ADR 0058)
- [x] #192: the four-line note in `skills/rex-teamlead/build-rexlead.sh`
- [x] #195: the module-wide `#![allow(dead_code)]` in `tests/support`, `tests/fake_rex` and `tests/gate_support`, as per-item allows with a reason

## Summary of Changes

- Task-record readers (`store.rs`, `hook.rs`, `markers.rs`) refuse a duplicate JSON key; tests fail without the change; `state-schema.md` and the `json.rs` header agree.
- Test support modules carry per-item `dead_code` allows with a reason; the unused `Launched.block` is removed.
- `docs/consumer-setup.md` notes that `tessl update --yes` skips breaking updates; `rules/review-severity.md` carve-out lead line gets its period.
- Obsolete: the `board.py`/`test_board.py` items (rex-board retired, ADR 0058), `test_supervision_hook.py`, the `prune-worktrees.sh` comment (script gone), the `build-rexlead.sh` note (now one line), ADR 0015/0045 status lines (consistent).
- Remaining `team.py` comments and #177 residuals not re-verified: moved to #222.
- The strict-record rule reaches every reader: `rexlead --session-start-status` and `hooks/stop-handoff-hygiene.sh` refuse a record that repeats a key or holds NaN/Infinity, with reject and accept tests through their entry points.
