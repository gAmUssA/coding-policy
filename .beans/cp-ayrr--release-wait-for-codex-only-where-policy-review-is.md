---
# cp-ayrr
title: 'release: wait for Codex only where policy review is enabled'
status: completed
type: feature
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:26:17Z
updated_at: 2026-12-12T05:02:19Z
---

A small fix in an owned repo with ordinary CI should merge when its checks pass. A configured policy reviewer still owes a verdict on the current head.

## Evidence

- rule: ship-on-green, Green Gate Is the Approval. `skills/release/poll-pr-reviews.sh:441` always sets Codex expected. `skills/release/review-lanes.sh:56-59` treats it as a gate. `skills/release/watch-pr-reviews.sh:140,167-173` separately requires a nonempty Codex state. Changing only one flag leaves the wait intact.
- In a stubbed gh run, a clean mergeable PR with a passing test and no reviewer ended at `pending_at_budget`. The same head with a marked Codex COMMENTED returned `ready`. The production budget is 900 seconds at line 66. The existing test at `skills/release/tests/test_watch_pr_reviews.sh:175-186` assumes universal enrollment.
- rule: ci-safety, Always Watch CI. `skills/release/SKILL.md:77,103` assumes installation and suggests repairing credentials even in repos that never enrolled.

## Acceptance

- [x] Determine enrollment from trusted repo settings or workflow configuration. Honor the onboarding PR adding the reviewer. A missing check, a PR deleting the workflow, or failed discovery cannot silently disable an existing gate.
- [x] Make poll and watch use the same decision. Test a passing CI-only PR with no bot, an enrolled PR missing its verdict, a stale verdict and an active change request. Keep reading feedback from every reviewer.
- [x] For a small fix in an owned repo with no CI or reviewer, accept relevant passing local checks for this head only after confirming no required gates. An empty or failed checks query alone proves nothing. Treat pending checks as pending.
- [x] Update the release instructions and review lane contract together. No new per-repo config should be needed for the usual case.

From the solo workflow review cp-lfkf at 23349d9.

Defensive test only. A simulated gh pr checks returning pending JSON with exit 8 produced ci.status none and ready when Codex had posted (poll-pr-reviews.sh:345-356). Pending JSON with exit 0 correctly stayed pending. The [gh 2.106.1 JSON exporter](https://github.com/cli/cli/blob/v2.106.1/pkg/cmd/pr/checks/checks.go#L171-L178) returns before the normal status handling. The simulation does not establish a live failure. Do not interpret an unexpected nonzero exit as proof of no required checks.

## Summary of Changes

- `skills/release/review-lanes.sh` gains `CODEX_POLICY_WORKFLOW` and `CODEX_POLICY_WORKFLOW_PATH`. The lane config carries `workflow` and `workflow_path` per lane.
- `skills/release/poll-pr-reviews.sh` enrolls the Codex lane from `.github/workflows/review-codex.yml` at the exact base or head OID, or from its check running on head. It reads both in one variable-only GraphQL query that fails closed on any error, missing field, non-Blob object, unresolved commit or moved head. It reads `gh pr checks` with stdout and stderr apart: exit 8 never reads success or none, and only gh's exact no-checks message reads empty. New snapshot fields: `base_sha`, `review_decision`, `ci.reported`, `enrollment`, and `no_hosted_gate` with named blockers and the `--local-checks-head` match.
- `skills/release/watch-pr-reviews.sh` waits only for owed lanes; missing metadata reads as owed. A Codex block gates whether owed or not. Hosted ready needs `ci.status` success. The new `local_checks_required` result covers eligible no-hosted-gate PRs without matching local proof.
- `skills/release/SKILL.md` Steps 4-6 and `REVIEW_DETAILS.md` describe enrollment and the clean-checkout local-proof procedure. `rules/ci-safety.md` names the local path, and `rules/review-severity.md` points at ADR 0067.
- `docs/adr/0067-codex-lane-owed-where-enrolled.md` supersedes 0014 and restates its standing decisions. Changelog fragment `changelog.d/cp-ayrr.md` (minor).
- Tests: review-lanes 9, poll 96, watch 53 (fake-gh end-to-end included), all passing. Fail-first is shown against the base scripts and by eleven guard mutations.

## Correction after pre-review

- The gate read now requires every nullable GraphQL key to be present (`has()`) before null reads as absent. An omitted `baseWorkflow` beside a passing check used to read ready; it now fails the poll.
- Check records must be one JSON array of objects with a non-empty string `name`, a string `workflow` and a bucket gh defines. `[{}]` used to read green; it now fails the poll. Any bucket other than pass or skipping is never success.
- PR identity is read before the checks. The gate read after them re-validates head and base OIDs.
- ADR 0067 and the changelog say exit 8 with pending JSON is defensive coverage: gh 2.106.1 `--json` returns before its status handling.

## Correction after review-1

- The gate read validates every `.github/workflows` entry's name and type, and rejects a workflow lookup that disagrees with its own commit's listing.
- An omitted or unrecognized `reviewDecision`, or an omitted `reviewRequests` list, fails the poll. A pending request whose reviewer cannot be resolved still blocks the local path.
- Hosted `ready` needs merge state `CLEAN`, `HAS_HOOKS` or `UNSTABLE` and `review_decision` null or `APPROVED`. A superseded same-lane block (`stale_lane_blocks`) returns `stale_review_block`; Step 5 dismisses it and watches again.
- Step 7 merges with `--match-head-commit` set to the ready snapshot's head.

## Correction after review-2

- A `.github/workflows` tree entry's type must be `blob`, `tree` or `commit`; an empty or unknown type fails the poll.

## Correction after test-1

- A gating lane that is no longer owed keeps its unresolved `CHANGES_REQUESTED` from an older commit in the new snapshot field `unowed_lane_blocks`. Its latest verdict decides it, counting only `CHANGES_REQUESTED`, `APPROVED` and `COMMENTED`. A separate PENDING or DISMISSED review is not an all-clear, while a dismissed original request leaves no block. The watch returns `changes_requested` before either ready path, and local eligibility gets the `changes_requested` blocker. An owed lane's stale block still waits for a fresh verdict, and a stale positive review leaves an unenrolled PR free.

## Correction after architect-5

- `unresolved_lane_blocks` orders a lane's verdicts by `[submitted_at, id]`, so equal timestamps resolve the same way in either API order. A lane with several verdicts where one lacks `submitted_at`, or tied latest verdicts lacking an `id`, fails the poll.

- [x] Recover a superseded bot review on an otherwise eligible no-check PR and recheck all gates (#245).

The no-check path returns stale_review_block only if the remaining blockers are effects of the superseded review. Step 5 rechecks eligibility and local proof after dismissal. The watcher regression failed before the fix and all 73 cases passed afterward.

- [x] Use the same ordering for stale review counts and dismissal, and clean up the test comments (#245).

The poller and dismissal script now share the same lane ordering. All 232 focused cases passed. ADR 0067 avoids an ID collision with the ACR decision on main.
