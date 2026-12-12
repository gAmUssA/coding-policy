---
# cp-hsja
title: 'release: merge the reviewed head and verify its own CI'
status: completed
type: bug
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:27:07Z
updated_at: 2026-12-12T06:48:02Z
---

A green decision must apply to the commit that lands, even if another agent pushes or another PR merges while feedback is being read.

## Evidence

- rule: ship-on-green, Green Gate Is the Approval. `skills/release/poll-pr-reviews.sh:384-394,437` returns the reviewed head. Neither merge command in `skills/release/SKILL.md:141,150` passes it to gh. A push between the verdict and merge can change the candidate.
- rule: ci-safety, Always Watch CI. Step 7 at `skills/release/SKILL.md:142-158` assumes main and selects from five recent runs. A repo with a different default, PR-only tests or a newer unrelated push has no reliable completion signal here. `rules/agent-worktree-isolation.md:26` also hardcodes main.
- This is a static workflow finding. No live merge was attempted.

## Acceptance

- [x] Pass the watched head via `--match-head-commit` in both merge paths. If it moved, repeat verification and review for the new head.
- [x] Use the actual PR base and resulting merge SHA. Verify the expected runs for that commit and their conclusions, reusing the matching logic in `skills/release/resolve-publish-run.sh:12-28` where applicable.
- [x] Distinguish no post-merge workflow from an owed run that has not started. Test a newer unrelated run, a non-main default, a failed run and PR-only CI. Keep teardown after successful merge confirmation.

From the solo workflow review cp-lfkf at 23349d9.

## Summary of Changes

Unified both merge paths under the watched head guard. The verifier requires the PR, reviewed head and base to match and resolves each expected push using the resulting SHA. Eight mock transport checks passed, including an unrelated newer run, failed and missing runs, PR-only CI and a changed head or base.

ADR 0069 records automatic discovery from the merged revision. Verified the live workflow pair on PR #248 without supplying a workflow list.
