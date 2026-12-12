---
alwaysApply: true
---

# CI Safety

## Hands Off CI Config

- Never put CI configuration changes in a PR whose stated scope is something else
- A PR scoped as a CI change in its title and body is its own approval
- Stop and ask before an unplanned CI edit

## Never Skip Tests

- Never add `[skip ci]`
- Never disable or skip a failing test to unblock a merge
- Fix the test or the code
- Install the tool a test needs in CI
- Narrow exception for dismissing a gating bot's superseded `CHANGES_REQUESTED`
- Every precondition in the section "Dismissing a gating bot's superseded `CHANGES_REQUESTED`" of `skills/release/references/ci-safety-details.md` must hold; the deterministic form is `skills/release/dismiss-stale-reviews.sh`
- Every other dismissal still gates, and a human's change request always gates

## Branch Naming

- Use `<type>/<description>`, lowercase with hyphens
- The accepted `<type>-<issue-number>` alternative and the merged-branches clause: `skills/release/references/ci-safety-details.md`

## Always Watch CI

- Watch every push to a terminal result
- A task is not done until CI is green
- Bind a watch to the signal it awaits; never to an elapsed time or an invented `timeout`
- Poll interval and give-up budget are script-owned, never numbers an agent picks per run
- Run the pre-merge review watch only through `skills/release/watch-pr-reviews.sh`
- A stage that does not merge reads `skills/release/poll-pr-reviews.sh` once, never the blocking watch
- A PR with no hosted check and no enrolled reviewer is green only on local checks run on its exact head (`skills/release/watch-pr-reviews.sh` `local_checks_required`)
- Gate on a reviewer's posted verdict, never on its workflow `conclusion`
- Never make a fail-open reviewer workflow a required branch-protection check
- Confirm a release once per publication channel, in this order:
  1. Resolve the run by workflow, exact commit, `push` event and ref (`skills/release/resolve-publish-run.sh`)
  2. Watch it to a terminal state
  3. Require `success`
  4. Verify the published artifact
- Never read "latest on main" as a release, derive an expected version from the merge SHA's manifest, or invent a moderation state
- Publication forms, review-trigger rules and the queued-checks diagnosis: `skills/release/references/ci-safety-details.md`

## Protected Branches

- Don't push to `main` or `master`; all changes go through pull requests
- Narrow exception for a publish workflow's release commit
- Every precondition in the section "The publish workflow's release commit" of `skills/release/references/ci-safety-details.md` must hold
- Every other change to `main` still goes through a pull request
