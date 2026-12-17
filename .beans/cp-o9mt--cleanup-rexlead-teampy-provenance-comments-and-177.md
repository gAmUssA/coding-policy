---
# cp-o9mt
title: 'cleanup: rexlead team.py provenance comments and #177 residuals (#222)'
status: completed
type: task
priority: low
created_at: 2026-12-11T06:21:20Z
updated_at: 2026-12-17T21:07:50Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/222 — the issue holds the detail.

- [x] Replace the remaining `team.py` provenance comments in `rexlead/src` and `tests` with the behavior each states (about 300 lines, 34 files)
- [x] #177 residuals: the `team_role` comment in `hooks/check-git-sync.sh`, eval scenario 9 criteria wording, README hook-list grammar, a test for the `team_role` rev-parse failure branch, the `review-severity` carve-out naming which task holds the `stop` diagnosis

## Summary of Changes

Removed 300 provenance references from Rust comments. Compared every affected source and test file with its pre-cleanup revision after excluding comment lines. No executable lines changed. Clarified the hook list, portable role detection, the original task holding the diagnosis and stale verdict scoring in scenario 9. Added a failed role lookup test with a stale tracking ref. All 36 Git sync checks passed.
