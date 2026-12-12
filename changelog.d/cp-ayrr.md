---
bump: minor
---
### Changed

- **The release watch waits for the Codex verdict only where the repository enrolls the policy reviewer** (`docs/adr/0065-codex-lane-owed-where-enrolled.md`, supersedes ADR 0014). An owned repo with CI but without `.github/workflows/review-codex.yml` waited out the 900-second budget on every PR and ended `pending_at_budget`. `poll-pr-reviews.sh` now enrolls the Codex lane when that file exists at the PR's base or head commit, or its check runs on head. It reads that in one GraphQL query at the exact OIDs, with every value passed as a variable. Any failed or malformed read exits non-zero and never reads unenrolled. The onboarding PR waits for the verdict it introduces, and a PR deleting the workflow still owes one. `watch-pr-reviews.sh` separates owed from blocking: it waits only for lanes the poll marks `expected`. A Codex `CHANGES_REQUESTED` still blocks when the lane is not owed, and missing `expected` metadata reads as owed. Current-head binding, `other_reviews` bodies and human or Copilot blocks are unchanged.
- **A PR with no hosted check and no enrolled reviewer merges on local checks bound to its head.** The poll reports `no_hosted_gate` with named blockers. Ownership, a same-repo PR, no protection-required checks, reviews or deployments, no gating ruleset rule, no workflow file that could still register CI, no pending request or block, and `CLEAN`/`MERGEABLE` all have to hold. On such a PR the watch returns the new `local_checks_required` until `--local-checks-head <sha>` names the live head. `skills/release/SKILL.md` Step 5 runs the checks on a clean checkout first. The scripts never run a supplied command. `rules/ci-safety.md` Always Watch CI names this path.
- **`ci.status` `none` beside a posted verdict is no longer `ready`.** An empty checks read proves nothing on its own; only the no-hosted-gate path ends such a watch.

### Fixed

- **gh's pending exit 8 no longer reads as "no checks".** Every exit 8, and every output mentioning "no check", used to map to an empty list, so a pending check could read `none` and `ready`. Exit 0 or 8 now has to carry a JSON array, and exit 8 never reads `success` or `none`. Only gh 2.106.1's exact `no checks reported on the '<branch>' branch` message, on exit 1, reads as no checks. Anything else fails the poll.
