---
name: release
description: >
  Structured workflow for shipping code via GitHub pull requests: version + CHANGELOG entry (a changelog fragment where the publish
  workflow assigns the version, a hand bump elsewhere) for publishing repos, readiness checks,
  PR creation, dual-lens automated review
  (the Codex policy reviewer for rule compliance + an advisory Claude quality lane where
  the repo runs it), watching
  the PR to a terminal verdict, addressing feedback, merging on green without asking,
  and post-merge cleanup and publish verification. Use for authorized fixes in owned repos within user limits or when the user wants to open a
  pull request, ship code, release, merge a branch, or handle post-merge cleanup.
---

# Release Skill

Process steps in order. Do not skip ahead.

Runs end-to-end from `git push` through merge + cleanup verification in one agent session. Within authorized scope, proceed without asking whether to open the PR or merge — the green gates are the approval (`rules/ship-on-green.md`).

## Step 1 — Prepare the Release Entry

- For a lookup, investigation-only or review-only request, skip delivery. Finish here.
- Honor the requested stopping point throughout.
- Set `RELEASE_DIR` to the absolute directory containing this installed SKILL.md for each shell call.
- Keep git and gh in the consumer checkout.
- Read both binding CI references before shipping.

```text
skills/release/references/rules/ci-safety.md
skills/release/references/ci-safety-details.md
```

- Identify the intended PR base (`base`, defaulting to the remote default branch). Confirm you are on a separate feature branch.

Read the publish workflow and compare the branch with its base. If exactly one of `changelog.d/` and an assembling workflow exists, report the mismatch. Finish here.

Identify all active publication channels.

- **Tessl** — a publish path calling `tessl plugin publish`, directly or through a reusable workflow that does
- A `.tessl-plugin/plugin.json` manifest alone is NOT a channel
- **GitHub tag/asset** — a workflow triggered on a tag push (`on: push: tags:`) that creates a release carrying the package's assets, or an assigning workflow that tags the release commit and publishes in its own run
- **No channel** — an assign-on-merge repo still records its entry below and confirms the assigning run after merge (Step 7); an ordinary app without publication or assignment needs no entry. Proceed immediately to Step 2 for that app

Decide the level per semver: patch for fixes and rule tightening, minor for a new rule/skill/hook or a process change, major for a removed or contract-breaking one. Reuse a valid pending entry for this change. Update an incomplete one in place.

- **Assign-on-merge** — the repo carries `changelog.d/` and a publish workflow that assembles it (`scripts/assemble-release.sh`)
  - Only shipped changes need a fragment. Skip it for internal-only changes such as Beans updates.
  - If required and missing, add `changelog.d/<name>.md` with `bump: <level>` front matter and the `### <Section>` entries (format: `changelog.d/README.md`; `rules/context-artifacts.md` Versioning and CHANGELOG)
  - Never edit a manifest `version` or add a `## <version>` CHANGELOG heading; the publish workflow writes both on merge
- **Hand bump** — the repo carries no `changelog.d/` and its publish workflow publishes the manifest version as-is (`rules/context-artifacts.md` Versioning and CHANGELOG exception); nothing assigns the version for it
  - Bump every channel's manifest once from the base version and write a `## <version> — <YYYY-MM-DD>` heading above this release's CHANGELOG entries
  - GitHub tag/asset: the manifest version is the tag Step 7 cuts (`v<version>`)

If the publishing mode is unclear, report the configuration. Finish here.
Commit any entry changes on this branch before verification, within the requested limits. Keep the branch local.

Proceed immediately to Step 2.

## Step 2 — Verify Readiness

- Run the test suite — all tests must pass (`uv run --no-project --no-python-downloads --python '>=3.11' bash scripts/run-tests.sh` in this plugin repo; the project's own runner elsewhere)
- Run the linter and the language-diagnostics gate — zero findings (`bash scripts/run-diagnostics.sh` here; the project's `tsc --noEmit` / `./gradlew check` / `swiftlint` / `ruff` + `pyright` elsewhere, per `rules/language-diagnostics.md`)
- Self-audit the diff against every rule whose domain covers the touched paths — the policy reviewer is a backstop, not the first read
- `bash -n <script>` must exit 0 on every changed shell script, and its own test suite must pass
- For assign-on-merge repos run `bash scripts/check-changelog-fragment.sh "origin/$base"` on the committed branch. Require exit 0 and JSON `ok: true`. On exit 1 correct the reported errors in Step 1 and repeat verification. On exit 2 resolve the setup error first.
- For local-only or no-push work, report the local verification results without pushing. Finish here.
- Before authorized merge delivery, verify Ruby 2.6+ with standard YAML and JSON using `ruby --disable-gems -ryaml -rjson -e 'puts RUBY_VERSION'`. If unavailable, report the exact platform-specific installation command without running it. Finish here.
- Confirm ownership or explicit external permission for the remaining actions. If absent, report the limit and finish here.
- Resolve origin's GitHub repository: `bash "${RELEASE_DIR:?}/origin-repo.sh"` prints `{"repo", "owner", "name", "host", "target"}`; a non-zero exit stops the release — fix `origin` first
- Every `<owner>`/`<repo>` below is that answer; every `gh` command carries `--repo github.com/<owner>/<repo>` (the `target` field), never `gh repo set-default` and never a hostless `--repo` that `GH_HOST` could redirect
- If anything fails, fix it before proceeding

Proceed immediately to Step 3.

## Step 3 — Open or Update the PR

- Push any unpublished commits to the branch: `git push -u origin <branch>`
- For push-only requests, watch any triggered CI to completion without opening a PR. Report the branch and check results within the write limit. Finish here.
- If the branch already has a PR for this base, reuse it. Otherwise create the PR with `gh pr create --repo github.com/<owner>/<repo> --base "$base"`:
  - **Title**: `<type>(<scope>): <imperative summary>`
  - **Body** (the repo's own `.github/pull_request_template.md` wins when one exists):
    ```
    ## Change
    <the concrete trigger, the behavior before, the behavior after — 1-3 bullet points>

    ## Verification
    <each exact command and its observed result; every check NOT run, named as not run>

    ## Policy and risks
    <rule names that governed the change, compatibility impact, remaining limits or follow-ups>
    ```
- No AI attribution trailers in the commit or PR body (`rules/commit-conventions.md`)

For requests to open a PR and stop, watch any triggered checks without further writes. Report the PR URL and results. Finish here.

Otherwise proceed immediately to Step 4.

## Step 4 — Reviews Fire

In a repo that carries the policy reviewer (`.github/workflows/review-codex.yml`), opening the PR or pushing further commits triggers it; it reviews the diff against the rules and posts a verdict as `github-actions[bot]`. A repo that runs the Claude quality reviewer (`.github/workflows/review-claude.yml`) gets an advisory correctness review on the same events. Neither needs a review request. Fork PRs are skipped (no secret access). A repo without either owes no verdict: the watcher reads enrollment from the PR's own base and head commits (`docs/adr/0067-codex-lane-owed-where-enrolled.md`). Mechanics and the APPROVE limitation:

```text
skills/release/REVIEW_DETAILS.md
```

Proceed immediately to Step 5.

## Step 5 — Watch PR State to a Terminal Verdict

**No-merge requests** use the following path instead of the blocking merge watch.

- Watch the pushed CI to completion.
- On failure, inspect the logs and proceed immediately to Step 6 for repairs, then repeat Step 5.
- If further writes are forbidden, report any unresolved failure without claiming success. Finish here.
- Read one snapshot with `bash "${RELEASE_DIR:?}/poll-pr-reviews.sh" <owner> <repo> <pr-number>`.
- The read-only command returns one JSON snapshot of CI, reviews and comment counts on stdout on exit 0. See its header for the schema.
- Exit 2 signals misuse. Any nonzero exit leaves evidence unknown. Report stderr and resolve the diagnostic before relying on a snapshot.
- Read all feedback as in Step 6. Route blocking findings or failed checks through Step 6 and repeat Step 5 within scope.
- Require green CI or confirmed absence of hosted checks with passing local evidence for the same head.
- Report the PR, feedback and outstanding review gates without merging. Finish here.

**Authorized merge**

Block until the PR reaches a merge-gate-relevant terminal state. The watcher polls at a script-owned interval up to a script-owned budget and watches exactly the fields Step 7 reads — each bot's latest review state resolved against the head SHA, CI status, merge state. Never hand-roll a poll loop or wrap the watch in an invented `timeout` (`rules/ci-safety.md` Always Watch CI):

```bash
bash "${RELEASE_DIR:?}/watch-pr-reviews.sh" [--local-checks-head <sha>] <owner> <repo> <pr-number>
```

It returns the full snapshot plus `"watch": {"result": ..., "attempts": N, "elapsed_seconds": N}`. Exit 2 is a validation or poll failure, failed enrollment discovery included: never a pass, re-run once the stderr cause is fixed. Branch on `.watch.result`:

- `ready` (exit 0) — the watcher's ready predicate held (see the `"${RELEASE_DIR:?}/watch-pr-reviews.sh"` header)
  - Verdicts are read per review lane (`"${RELEASE_DIR:?}/review-lanes.sh"`); only a lane with `gating: true` gates
  - A lane with `expected: true` has posted before `ready`, gating or not; the policy lane is expected where `enrollment["codex-policy"].enrolled` is true
  - Read every non-empty `lanes.*.body` and `other_reviews[].reviews[].body` — a `COMMENTED` verdict with zero inline comments still carries a body (`rules/reviewer-feedback-reading.md`)
  - Proceed to Step 6
- `local_checks_required` (exit 0) — no hosted check, no enrolled reviewer, and the poll proved no required gate (`no_hosted_gate.eligible`). The relevant local checks are owed on this exact head:
  1. Use a checkout of the PR branch where `git status --porcelain` prints nothing
  2. Confirm `git rev-parse HEAD` equals the snapshot's `.head_sha`
  3. Run the repository's relevant checks there: its documented test, lint and diagnostics commands (Step 2)
  4. Every check green: re-run the watcher with `--local-checks-head <head_sha>`
  - A failing or skipped check is fixed and pushed, never attested; a push needs a fresh run on the new head
- `stale_review_block` (exit 0) — a later all-clear from the same bot lane left an earlier `CHANGES_REQUESTED` active on GitHub. Hosted checks passed or the local path has no other blocker. Dismiss the superseded request with the command below, then return to Step 5. Local checks still need to pass on the exact head before merge.

  ```bash
  bash "${RELEASE_DIR:?}/dismiss-stale-reviews.sh" <owner> <repo> <pr-number>
  ```
- `changes_requested` (exit 0) — the policy reviewer, a gating lane, or a reviewer in `other_reviews` (human or bot) requested changes. Step 6, push, re-run the watcher. A lane in `unowed_lane_blocks` is no longer enrolled and never re-reviews, so its block stays until it is dismissed or that lane posts a later all-clear.
- `ci_failure` (exit 0) — a check failed. Fix it (Step 6), push, re-run the watcher.
- `dirty` (exit 0) — the branch conflicts with the base and GitHub skipped the `pull_request:` workflows. Rebase, resolve, force-push, re-run the watcher.
- `pending_at_budget` (exit 1) — a signal never arrived. Inspect which field is still `none`/`pending` in the snapshot, and `no_hosted_gate.blockers` when `ci.status` is `none`. If an expected Claude lane never posted, check `gh run list --repo github.com/<owner>/<repo> --workflow review-claude.yml` and its `CLAUDE_CODE_OAUTH_TOKEN` secret. If the policy lane is enrolled and never posted, check `gh run list --repo github.com/<owner>/<repo> --workflow review-codex.yml` — a missing or expired `CODEX_AUTH_JSON` secret is the usual cause. Have the authorized owner verify the secret in Actions settings. Never upload a credential during release. Re-run the watcher once the cause is understood.

## Step 6 — Address Feedback

- **Read every review in full first** — each `lanes.*.body`, each `other_reviews[].reviews[].body` (Copilot, humans), and every inline comment counted in `inline_comments`, before judging any item (`rules/reviewer-feedback-reading.md`)
- **Then act by severity** (`rules/review-severity.md`): blocking — fix now; advisory — acknowledge, fold in only when a blocking round is already happening, else defer to a follow-up. Never burn a dedicated re-review round on a lone advisory
- **CI failures**: fix every one
- **Reply on EVERY thread** with these exact opening literals:
  - Accepted: `Fixed in <sha>`
  - Declined: `Declining — <reason with cited evidence>`
  - Advisory deferred: `Acknowledged — deferred to <follow-up ref>`
- For fixes, repeat Steps 1–2 on the same branch. A push triggers any enrolled reviewers automatically.
- Repeat Step 5 until no gating lane carries a blocking finding and every thread has a reply

## Step 7 — Merge + Cleanup

If merging is outside the requested scope, report the PR without merging. Finish here.

Only proceed when Step 5 returned `ready`, every non-empty review body has been read, and every inline comment has a reply per Step 6. Then merge automatically per `rules/ship-on-green.md` — do not pause to ask.

Superseded review gates are cleared at Step 5 `stale_review_block`, before the watch that returned `ready`.

**Merge only the head that was proven.** `<head_sha>` below is `.head_sha` from the Step 5 snapshot that returned `ready`. `--match-head-commit` makes GitHub refuse the merge when the branch has moved since; on that refusal, repeat Steps 1–2 on the new head, then Steps 4–6. Before merging, confirm `baseRefName` still matches the intended base. A changed target requires fresh verification and review.

**Tessl publication: capture the registry baseline before merging** so the post-merge check has something to compare against. A GitHub tag/asset publication, or a repo with no channel, skips this:

```bash
baseline_json=$(bash "${RELEASE_DIR:?}/capture-registry-baseline.sh" <workspace> <plugin>) \
  || { echo "Baseline not captured — the release stops before merge" >&2; exit 1; }
PRE=$(jq -er '.version | strings' <<<"$baseline_json") \
  || { echo "Baseline output has no .version string — the release stops before merge" >&2; exit 1; }
```

`PRE` is a numeric version or `unpublished`. Pass it to `verify-publish-landed.sh` unchanged. Either guard firing stops the release before merge. The output contract is the `"${RELEASE_DIR:?}/capture-registry-baseline.sh"` header.

**Merge from either checkout.** Keep local branches and worktrees until confirmation succeeds. Use the pinned repo to leave local cleanup separate.

```bash
test "$(gh pr view <N> --repo github.com/<owner>/<repo> --json baseRefName --jq .baseRefName)" = "$base" &&
  gh pr merge <N> --repo github.com/<owner>/<repo> --merge --delete-branch --match-head-commit <head_sha>
gh pr view <N> --repo github.com/<owner>/<repo> --json state,baseRefName,headRefOid,mergeCommit
```

- If the target read fails or differs, stop before merging and repeat verification on the intended target.
- Require `MERGED`, the reviewed head and the intended base.
- Use the returned `baseRefName` as `base` and `mergeCommit.oid` as `merge_sha`.
- Fetch the actual base.
- Confirm `git merge-base --is-ancestor "$merge_sha" "origin/$base"`.
- Stop on any mismatch or fetch failure.
- Make the merged commit and its first parent available in the consumer checkout.
- Run the read-only verifier below. Its header defines the contract.
- Exit 0 emits one JSON object on stdout with `base`, `merge_sha` and `runs` (the verified run IDs).
- Require a matching base and merge SHA.
- An empty successful `runs` array means no matching GitHub Actions push workflow. Report that outcome.
- Exit 1 means failed or unknown evidence. Exit 2 means invalid arguments. Resolve the stderr diagnostic and repeat verification before cleanup.
- Verify other CI providers separately on the same commit.

```bash
bash "${RELEASE_DIR:?}/verify-merge-ci.sh" <owner> <repo> <N> <head_sha> "$base"
```

**Cleanup after confirmation.** Return to the base checkout. Preserve other work. Stop cleanup if switching or fast-forwarding would overwrite it. In a linked worktree installation, re-resolve `RELEASE_DIR` from the merged base before removing that worktree.

```bash
git fetch origin "refs/heads/$base:refs/remotes/origin/$base" &&
  git merge-base --is-ancestor "$merge_sha" "origin/$base" &&
  git switch "$base" && git merge --ff-only "origin/$base"
```

If any command fails, preserve the worktree and branch and resolve the failure before cleanup. After a successful fast-forward, run `git worktree remove <path-to-worktree>` only for a clean, merged additional task worktree. Only after that succeeds, or when working from the base checkout alone, run `git branch -d <branch>` and `git remote prune origin`.

**Ordinary repos** — report the PR URL, merge SHA and verified runs or the reason no push workflow applies. Finish here.

**After merge — assign-on-merge repos with no channel**

Use the read-only assignment lookup below with the confirmed merge SHA and refreshed base. Its header defines the contract. Exit 0 emits one JSON object with `version` as a string or null. Exit 1 indicates unreadable or conflicting history. Exit 2 indicates setup or usage failure. Resolve nonzero diagnostics before reporting a version.

```bash
bash "${RELEASE_DIR:?}/assigned-version.sh" "$merge_sha" "origin/$base"
```

If the PR carried a fragment, require a non-null version and confirm it against the verified workflow. A missing or mismatched version leaves assignment unconfirmed. With no fragment report no assignment. Report the merged PR URL. Finish here.

**After merge — publishing repos:** the confirmation is owed once per publication, each read from the channel that carried it (`rules/ci-safety.md` Always Watch CI). A green GitHub release confirms nothing about a pending Tessl moderation, and a cleared Tessl publish confirms nothing about an absent GitHub asset. Bind every run to its exact commit, never "latest on main".

**Tessl publication** — the publish workflow fires on the merge commit; in an assign-on-merge repo its `chore(release): <version>` commit lands on the PR base after the merge:

```bash
tessl_run_json=$(bash "${RELEASE_DIR:?}/resolve-publish-run.sh" <owner> <repo> "$merge_sha" "Publish Plugin" "$base") \
  || { echo "Publish run not resolved — see stderr" >&2; exit 1; }
tessl_run_id=$(jq -er '.database_id | numbers' <<<"$tessl_run_json") \
  || { echo "Resolver output has no numeric .database_id" >&2; exit 1; }
gh run watch "$tessl_run_id" --repo github.com/<owner>/<repo>
```

Assign-on-merge repos: classify the run before the two checks below (contract and exit codes in the `"${RELEASE_DIR:?}/publish-outcome.sh"` header):

```bash
outcome_rc=0
outcome_json=$(bash "${RELEASE_DIR:?}/publish-outcome.sh" <owner> <repo> "$tessl_run_id") || outcome_rc=$?
```

- Exit 2 (empty output) — the outcome is unknown; report the stderr diagnostic and resolve it before reporting anything
- Exit 1 — `failed` or `ambiguous` in `.outcome`; report it with the run URL, never a release
- Exit 0, `.outcome` `no_publication` — the merge published nothing; report "no publication" and skip the two checks below
- Exit 0, `.outcome` `published` — run the two checks below

```bash
landed=$(bash "${RELEASE_DIR:?}/verify-publish-landed.sh" <workspace> <plugin> "$PRE" "$tessl_run_id" <owner> <repo>) \
  || { echo "Publish not confirmed — $(jq -r '.reason // "see stderr"' <<<"$landed")" >&2; exit 1; }
CURRENT=$(jq -r '.current' <<<"$landed")
bash "${RELEASE_DIR:?}/verify-moderation-cleared.sh" <workspace> <plugin> "$CURRENT"
```

`verify-publish-landed.sh` exits 0 only when the run concluded `success` AND the registry advanced past `PRE`. From `unpublished`, advancing means the registry shows a published version. `verify-moderation-cleared.sh` exits 0 only when the published version is installable. Its exit 1 means blocked or still pending at budget: an unconfirmed release, never reported as success.

**GitHub tag/asset publication, workflow-tagged** — the assigning workflow tags the release commit and publishes in its own run. Resolve that run by the merge commit, watch it to a terminal state, read the tag from the `chore(release): <version>` subject it pushed, and verify the release:

```bash
run_json=$(bash "${RELEASE_DIR:?}/resolve-publish-run.sh" <owner> <repo> "$merge_sha" "<assigning-workflow>" "$base") \
  || { echo "Assigning run not resolved — see stderr" >&2; exit 1; }
run_id=$(jq -er '.database_id | numbers' <<<"$run_json") \
  || { echo "Resolver output has no numeric .database_id" >&2; exit 1; }
gh run watch "$run_id" --repo github.com/<owner>/<repo>
outcome_rc=0
outcome_json=$(bash "${RELEASE_DIR:?}/publish-outcome.sh" <owner> <repo> "$run_id") || outcome_rc=$?
git fetch origin "$base" || { echo "Cannot fetch $base — fix the remote and re-run" >&2; exit 1; }
assigned_json=$(bash "${RELEASE_DIR:?}/assigned-version.sh" "$merge_sha" "origin/$base") \
  || { echo "assigned-version.sh failed — see stderr" >&2; exit 1; }
version=$(jq -r '.version // empty' <<<"$assigned_json") \
  || { echo "assigned-version.sh output is not JSON" >&2; exit 1; }
```

Branch on the classifier as for a Tessl publication: exit 2, `failed` or `ambiguous` is no release; `no_publication` ends the check, reporting the version only when `assigned-version.sh` found one; `published` continues:

```bash
bash "${RELEASE_DIR:?}/verify-github-release.sh" <owner> <repo> "v${version:?no assigned version}" "$run_id"
```

`$version` is the one `assigned-version.sh` printed. A failed lookup stops here with its stderr. An empty `$version` after a successful lookup means no assignment was confirmed: report that as unconfirmed, never as a release, and stop.

A skipped `Publish` step is `no_publication` (`"${RELEASE_DIR:?}/publish-outcome.sh"`), never a release.

**GitHub tag/asset publication, agent-tagged** — tag the confirmed merge commit; its workflow fires on the tag, whose run carries the tag name as `headBranch`, so the resolver takes the tag as its fifth argument:

```bash
git tag v<version> "$merge_sha" && git push origin v<version>
tag_sha=$(git rev-list -n 1 "v<version>")
tag_run_json=$(bash "${RELEASE_DIR:?}/resolve-publish-run.sh" <owner> <repo> "$tag_sha" "<tag-publish-workflow>" "v<version>") \
  || { echo "Tag publish run not resolved — see stderr" >&2; exit 1; }
tag_run_id=$(jq -er '.database_id | numbers' <<<"$tag_run_json") \
  || { echo "Resolver output has no numeric .database_id" >&2; exit 1; }
gh run watch "$tag_run_id" --repo github.com/<owner>/<repo>
bash "${RELEASE_DIR:?}/verify-github-release.sh" <owner> <repo> "v<version>" "$tag_run_id"
```

`verify-github-release.sh` exits 0 only when the run concluded `success` AND a published, non-draft release exists at that exact tag with every asset retrievable; exit 1 is a definitive no, exit 2 is indeterminate (run in flight, gh unreachable), and neither is a landing. Which conjuncts each helper reads is its header's contract, not restated here (`rules/script-delegation.md` Black Box). Omit `--exit-status` from every watch so the helper, not the watch, reports the failed conjunct.

Report the merged PR URL, the version published, and each publication's own confirmation. Finish here — the skill is complete.
