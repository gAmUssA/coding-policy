# Codex Lane Owed Only Where Enrolled

## Status

accepted

## Date

2026-12-11

## Context

[ADR 0014](0014-retire-copilot-lane.md) kept the `codex-policy` lane always expected. `skills/release/watch-pr-reviews.sh` waited for a current-head Codex verdict on every PR. In an owned repository that never onboarded the reviewer, a small fix with passing CI therefore waited out the 900-second budget and ended `pending_at_budget`. A repository with neither CI nor a reviewer could not reach `ready` at all.

The same flow also trusted two weak signals:

- Every exit-8 or "no check" reply from `gh pr checks` read as "no checks", and any JSON array read as a result, so `[{}]` read green. In gh 2.106.1, `--json` returns before the status handling that exits 8, so exit 8 with pending JSON is defensive coverage, not a demonstrated live failure.
- `ci.status` `none` beside a posted Codex verdict read as `ready`. An empty checks read proves neither that CI passed nor that no gate exists.

Options considered:

- **A per-repository opt-out file.** Every owned repository would need new configuration, and a missing file would silently waive the gate.
- **Read GitHub branch protection only.** Gate evidence alone cannot tell whether the Codex reviewer runs, and an onboarding PR adds the workflow before protection knows of it.
- **Derive enrollment from the workflow file at the PR's exact base and head commits.** No new configuration is needed. The onboarding PR enrolls from its head and a deletion PR stays enrolled from its base.

## Decision

This record supersedes 0014 and restates the decisions of it that still stand.

1. `skills/release/review-lanes.sh` owns the classifier. Each review is classified into `codex-policy` or `claude-quality` by login plus a marker at the very start of its body. A marker anywhere else never reclassifies a review, and a marker from a login no lane lists claims no lane. An unmarked review from the Codex login classifies as `codex-policy` by login fallback.
2. The Codex reviewer opens its body with `<!-- coding-policy:codex-policy-review:v1 -->` and the Claude reviewer with `<!-- coding-policy:claude-quality-review:v1 -->`.
3. Poll, watch and dismiss read verdicts per lane. `reviews.codex` is the `codex-policy` lane only. Dismissal requires a later all-clear from the same lane. Counting and dismissing superseded requests use the same order by submission time and review ID. A tie without distinct positive integer IDs stops both operations. Each review's state binds to the head commit it reviewed. A verdict on an older commit reads `none` with `stale: true`.
4. Gating is a named constant per lane: `CODEX_POLICY_GATES=true`, `CLAUDE_QUALITY_GATES=false`. Promotion of the Claude lane still follows 0010: its own GitHub App identity first, then flip the constant and the `rules/review-severity.md` advisory bullet in one PR.
5. A review outside every lane, Copilot included, is reported under `other_reviews` with every body. It is resolved as GitHub resolves it, so a later `COMMENTED` never clears a `CHANGES_REQUESTED`. Any `CHANGES_REQUESTED` there gates until resolved through review. The Copilot lane, its fields and `request-copilot-review.sh` stay removed.
6. **Owed is separate from blocking.** A lane's verdict is owed when `lanes.<lane>.expected` is true, and the watcher waits for every owed lane. A gating lane's `CHANGES_REQUESTED` blocks whether or not it is owed. A gating lane without a boolean `expected`, or a snapshot with no Codex lane, reads as owed. Head binding reads a block on an older commit as `none`, which an owed lane waits out. A gating lane that is no longer owed never posts again. So the poll lists it in `unowed_lane_blocks` when its latest verdict is still `CHANGES_REQUESTED` on any commit. Only `CHANGES_REQUESTED`, `APPROVED` and `COMMENTED` count as verdicts; a separate PENDING or DISMISSED review is not an all-clear. Verdicts order by `[submitted_at, id]`; one that cannot be ordered fails the poll. That blocks both ready paths and local eligibility until the block is dismissed or a later same-lane all-clear supersedes it.
7. **Codex enrollment.** `poll-pr-reviews.sh` enrolls the Codex lane when `CODEX_POLICY_WORKFLOW_PATH` (`.github/workflows/review-codex.yml`) exists at the PR's base commit or its head commit, or a `CODEX_POLICY_WORKFLOW` check is pass, fail or pending on head. One GraphQL read takes owner, repository, PR number, both OIDs and every object expression as variables. It runs after the checks read and re-validates the PR's head and base OIDs, so checks and enrollment bind to one head. It enrolls only from a Blob. Absence needs both commits resolved as `Commit` at their exact OIDs and both lookups present and null. Each lookup must agree with the `.github/workflows` listing of its commit, whose every entry carries a name and a `blob`, `tree` or `commit` type. A GraphQL error, an omitted key (even a nullable one), a non-Blob object or a head or base that moved mid-snapshot exits non-zero. The watcher then exits 2 and never reads `ready`. The Claude lane keeps its check-based expectation.
8. **Hosted ready reads GitHub's gates.** A required check that has not registered is absent from `ci.checks`. So hosted `ready` also needs the merge state `CLEAN`, `HAS_HOOKS` or `UNSTABLE` and a `review_decision` of null or `APPROVED`. When the only block is a same-lane `CHANGES_REQUESTED` a later all-clear superseded (`stale_lane_blocks`), the watch returns `stale_review_block`. The release flow dismisses it and watches again. Step 7 merges with `--match-head-commit` set to the ready snapshot's head.
9. **Hosted checks.** `gh pr checks --json` is accepted on exit 0 or 8 only when stdout is one JSON array of records. Each record must carry a non-empty string `name`, a string `workflow`, and a `bucket` gh defines (`pass`, `fail`, `pending`, `skipping`, `cancel`). Exit 8 never reads `success` or `none`. Exit 1 with empty stdout and the exact `no checks reported on the '<branch>' branch` message as one whole stderr line reads an empty, unreported list. Anything else fails the poll. Hosted `ready` needs `ci.status` `success`.
10. **No hosted gate.** The poll reports `no_hosted_gate.eligible` with a named blocker for each failed precondition. It is eligible only when all of these hold:
   - no check is listed and gh did not exit 8
   - no workflow file sits in `.github/workflows` at base or head
   - no lane is expected
   - the viewer owns the user namespace or administers the organization
   - the PR is same-repository
   - the base branch protection requires no status checks, approving or code-owner reviews, or deployments
   - every ruleset rule is `CREATION`, `DELETION` or `NON_FAST_FORWARD`, and the rule list is complete
   - `reviewDecision` is null or `APPROVED`
   - no review request (resolvable or not) and no `CHANGES_REQUESTED` is pending
   - the merge state is `CLEAN` and `MERGEABLE`
11. **Local proof.** On an eligible PR the watcher returns `local_checks_required` until the caller passes `--local-checks-head <sha>` and that SHA equals the live head. Then it returns `ready`. The scripts take the SHA as data and run no command. `skills/release/SKILL.md` Step 5 owns the clean-checkout procedure that produces it.

## Consequences

- An owned repository with CI and no Codex workflow reaches `ready` once CI passes. One with neither reaches it after the release flow runs its checks on the exact head. Neither needs new configuration.
- The onboarding PR waits for the Codex verdict it introduces. A PR deleting the workflow still owes one. A discovery failure stops the watch instead of waiving the gate.
- `ci.status` `none` beside a posted verdict no longer reads `ready`; such a watch ends `pending_at_budget`.
- A gating lane that is not expected no longer holds `ready`, which 0014's "waits for every gating lane" did.
- A repository whose only workflows never run on PRs, a publish-only repository for example, never takes the local path. Its no-check PRs end `pending_at_budget`. Third-party CI that reports no check on head and is not a required gate is invisible to the decision.
- The snapshot gains `base_sha`, `review_decision`, `ci.reported`, `enrollment` and `no_hosted_gate`. The change is additive, and `lanes.codex-policy.expected` is now a boolean that can be false. The snapshot is an ephemeral API object, not a persisted state file.
- Every poll costs one more GraphQL read. It needs read access to the base branch protection; without admin authority the PR is ineligible through `not_owner`.
