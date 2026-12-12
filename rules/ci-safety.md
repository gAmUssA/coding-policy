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
- Fix the test or the code; install the tool a test needs in CI
- Narrow exception for dismissing a gating bot's superseded `CHANGES_REQUESTED`.
- Preconditions (all required):
  1. A `CHANGES_REQUESTED` from a bot on `GATING_BOTS` in `skills/release/dismiss-stale-reviews.sh`, never a human
  2. The same review lane (`skills/release/review-lanes.sh`) posted a later all-clear
- Every other dismissal still gates

## Branch Naming

- Name branches `<type>/<description>`, lowercase with hyphens

## Always Watch CI

- Watch every push to a terminal result; a task is not done until CI is green
- Bind a watch to the signal it awaits; never to an elapsed time or an invented `timeout`
- Run the pre-merge review watch only through `skills/release/watch-pr-reviews.sh`
- Read a PR's gate evidence without merging with `skills/release/poll-pr-reviews.sh`
- Gate on a reviewer's posted verdict, never on its workflow `conclusion`
- Re-run a failed check no event re-triggers with `gh run rerun <run-id> --failed --repo github.com/<owner>/<repo>`
- Confirm a release once per publication channel: resolve the run, watch it, require `success`, verify the published artifact
- Never derive an expected version from the merge SHA's manifest or invent a moderation state
- Details: `skills/release/references/ci-safety-details.md`

## Protected Branches

- Don't push to `main` or `master`; all changes go through pull requests
- Narrow exception for a publish workflow's release commit.
- Preconditions (all required):
  1. Made and pushed by the publish workflow with its own `GITHUB_TOKEN`, never by an agent or a person
  2. Changes only the manifests' `version` fields, `CHANGELOG.md` and consumed `changelog.d/` fragments
  3. Assembled by a tested script from merged fragments (`scripts/assemble-release.sh`)
- Every other change to `main` goes through a pull request
