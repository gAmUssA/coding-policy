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
- Narrow exception for dismissing a gating bot's superseded `CHANGES_REQUESTED`.
- Applies when a gating bot that cannot `APPROVE` (`github-actions[bot]` — GitHub returns HTTP 422) re-reviews clean but its earlier `CHANGES_REQUESTED` keeps the merge `BLOCKED` until dismissed
- Preconditions (all required):
  1. The dismissed review is a `CHANGES_REQUESTED` from a bot on the `GATING_BOTS` allowlist in `skills/release/dismiss-stale-reviews.sh`, never a human reviewer
  2. The same review lane (`skills/release/review-lanes.sh`) posted a later all-clear on the PR; `DISMISSED` or `PENDING` is not an all-clear
- Deterministic form is `skills/release/dismiss-stale-reviews.sh`; a hand dismissal meeting both preconditions is equally sanctioned
- Every other dismissal still gates: a bot `CHANGES_REQUESTED` no all-clear superseded, or any human's change request, blocks the merge until resolved through review

## Branch Naming

- Use `<type>/<description>`, lowercase with hyphens
- `<type>-<issue-number>` is accepted where the repo's existing branches already use it
- Flag naming before a PR exists; merged branches are precedent, not violations

## Always Watch CI

- Watch every push to a terminal result; a task is not done until CI is green
- Fix a red run from its logs and push again
- Bind a watch to the signal it awaits; never to an elapsed time or an invented `timeout`
- Run the pre-merge review watch only through `skills/release/watch-pr-reviews.sh`
- Read a PR's gate evidence without merging with `skills/release/poll-pr-reviews.sh`
- A push-triggered review is owed by the push; a request-triggered one only once requested
- Never wait on a review request the waiting role cannot make; diagnose a request-triggered lane with no review and no pending request
- A bot review is complete when its verdict posts, zero inline comments included
- Gate on a reviewer's posted verdict, never on its workflow `conclusion`
- Re-run a failed check no event re-triggers with `gh run rerun <run-id> --failed --repo github.com/<owner>/<repo>`
- Confirm a release once per publication channel, never "latest on main": resolve the run by workflow, exact commit, `push` event and ref (`skills/release/resolve-publish-run.sh`), watch it to a terminal state, require `success`, verify the published artifact
- Two runs matching all four binding facts are an ambiguity to resolve, never a winner to pick
- Tessl: baseline before merge, then registry advance and cleared moderation; GitHub release: a published non-draft release at the exact tag with every asset (`skills/release/verify-github-release.sh`)
- Never derive an expected version from the merge SHA's manifest or invent a moderation state
- Mechanics: `skills/release/references/ci-safety-details.md`

## Protected Branches

- Don't push to `main` or `master`; all changes go through pull requests
- Narrow exception for a publish workflow's release commit.
- Preconditions (all required):
  1. The commit is made and pushed by the publish workflow with its own `GITHUB_TOKEN`, never by an agent or a person
  2. It changes only the manifests' `version` fields, `CHANGELOG.md`, and the consumed `changelog.d/` fragments
  3. A tested script assembles it deterministically from fragments merged through reviewed pull requests (`scripts/assemble-release.sh` in this repo)
- Every other change to `main` still goes through a pull request
