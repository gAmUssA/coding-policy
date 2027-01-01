# Changelog

Every entry carries the motivation and worked examples stripped from the rule bodies
(`rules/context-artifacts.md` Writing Style). PRs add their entries as `changelog.d/`
fragments; the publish workflow writes each `## <version> — <date>` heading on merge
(`changelog.d/README.md`).

## 4.7.0 — 2027-01-01

### Added

- **OpenCode Team** pairs each reader claim with confidence and a concrete check. The lead supplies one verification case in its existing reply. See ADR 0084.

### Fixed

- **Reader cancellation** preserves the first failure when the operating system refuses a process group signal.

## 4.6.1 — 2027-01-01

### Fixed

- **OpenCode Team** checks exact tracked file names, rejects overlapping matches and refuses oversized tasks before they lose instructions. A failed reader stops its sibling. The guide clarifies Go reader use and the CLI distinguishes argument errors from refused requests.

## 4.6.0 — 2027-01-01

### Added

- **OpenCode patch proposals for selected files.** Check a local oMLX route, use two optional local readers or choose a Go subscription lead. The calling agent reviews and tests changes under the existing release policy. See ADR 0083.

## 4.5.0 — 2027-01-01

### Added

- **Request a code review in the current session.** The new `code-review` skill adapts [Eric Amodio's MIT-licensed workflow](https://github.com/eamodio/code-review-skill) for local changes, Git history, files, directories, PRs and MRs. It verifies candidate defects, checks trusted `REVIEW.md` instructions and reports locally unless the user explicitly requests action. Git fixtures and a read-only GitHub check exercised scope, filtering and comment anchors. See [ADR 0082](docs/adr/0082-portable-code-review.md).

## 4.4.0 — 2027-01-01

### Added

- **Ask for a CI audit to find where a workflow spends time.** The new `ci-audit` skill compares GitHub Actions runs for one workflow and event, estimates the time that shortening a job could save and flags risks to test coverage. The collector reads metadata without pulling logs or modifying CI. See [ADR 0081](docs/adr/0081-on-demand-ci-audit.md).

## 4.3.4 — 2027-01-01

### Changed

- **Independent CI checks now run in parallel.** Rust, bootstrap and Linux checks use one pinned release commit. Linux runs two groups from a single suite inventory. The serial command is unchanged. See [ADR 0080](docs/adr/0080-parallel-release-checks.md).
- **Local verification checks Pyright discovery.** Contributors need Pyright on PATH for the test suite. The Cargo guard now uses a small offline project while the full Rex suite still runs in place.

## 4.3.3 — 2026-12-27

### Fixed

- **New worktrees start from the fetched default branch in the manual example.** Running the old command from a feature checkout carried its commits into the new task. Tests with local remotes confirmed the new branch starts at the fetched tip and a failed fetch creates no worktree.

## 4.3.2 — 2026-12-27

### Fixed

- **New task worktrees use the same parent directory as Rex workers.** The general rule now points agents to `~/.worktrees/<repo>/<task>` even when an older worktree sits beside the repo. Both Git examples ran in a disposable repo and left the older worktree untouched.

## 4.3.1 — 2026-12-25

### Fixed

- **The live-code guide says what a kept rehearsal workspace holds**. Reset is attempted before the folder is kept, and generated files can be gone. Command output is not saved. The guide directs presenters to rerun the failing command off-screen. A failing offline rehearsal confirmed this.

## 4.3.0 — 2026-12-25

### Added

- **Present, rehearse and rescue live demos.** The opt-in `live-code` skill follows a presenter's cues one small change at a time and ends with a local summary. It rehearses a trusted demo twice from a clean checkout, times each step, checks its expected output and exercises reset. Verified steps become local checkpoints that open by name or number in a new folder without touching the original work. Includes an offline example. See ADR 0079.

## 4.2.2 — 2026-12-25

### Fixed

- Accept valid large ACR manifests when validating a release and avoid early pipe exits in shell tests.
- Remove references to checkout-only decision files from native Rex hooks.
- Clarify that short answers need no extra read of the response guidance.

## 4.2.1 — 2026-12-25

### Fixed

- Explain how Rex leads check for unfinished work when ACR omits the Stop hook.
- Keep installed guidance from looking up Coding Policy decisions in the consumer's repository.
- Skip extra reference reads for short answers and routine local lookups.

## 4.2.0 — 2026-12-17

### Added

- Use Copilot Fusion tiers in Rex and select high-effort frontier reviewers and testers for local Pi developers within the existing round ([ADR 0078](docs/adr/0078-rex-model-selection.md)).

### Fixed

- Preserve raw Git paths in local reviews, diagnose unsupported text encodings, prefer the installed policy in consumers and keep the self-review reference after ACR installation.
- Clarify which Rex task carries a stop diagnosis and verify that an unknown portable session role leaves Git tracking refs unchanged.

## 4.1.0 — 2026-12-17

### Added

- Enroll owned repositories in a local Rex policy review with Claude or Grok. The release watcher checks the verdict against the current PR base and head ([ADR 0077](docs/adr/0077-local-policy-review.md)).

## 4.0.0 — 2026-12-17

### Added

- Initialize Beans and propose an evidenced build record during first project onboarding. Keep guidance refreshes independent (ADR 0074).

### Changed

- Complete the ACR migration, retire Tessl hooks and registry helpers, and keep blocking hooks specific to native Claude Code and Codex installs (ADR 0073).

## 3.22.0 — 2026-12-16

### Added

- Offer opt-in duplicate checks in both report orders using local Liquid or Decider. Require scoped approval for hosted screenshot comparisons (ADR 0075).
- Show per-command checks, verdicts, repair counts and optional decision and release observations on the read-only Rex board for Trellis (ADR 0076).

### Fixed

- Resolve relative Rex state directories even when their parent name is a find operator.

## 3.21.0 — 2026-12-16

### Added

- Rex Team Lead can ask local Clef or Perplexity Decider for a second opinion on overlapping findings. Hosted TypeSafe Jev requires explicit permission for each pair. Advice is off by default and cannot clear a blocker or grant a repair.

### Changed

- Rex Team Lead runs quick checks before expensive suites with `check --fail-fast`. Existing callers still run all checks by default. A candidate needs a complete passing run. The lead reports review delays and saves a handoff after two timed-out waits for one reviewer or tester assignment.
- The packaged Rex launcher resolves a resumed terminal's lead session without the hooks directory. The launcher and idle-session scan share the same bounded reads.
- An earlier session can look idle between assignments. The lead now warns about concurrent rounds and requires confirmation that the named round has finished before closing it.

## 3.20.0 — 2026-12-16

### Changed

- **The Rex lead reports earlier team sessions that look idle or empty, and workers are told not to rename the shared session** (#180). Finished rounds leave their `team-<task>` sessions behind, and Rex's startup guidance asks every agent to name its session, so a worker could relabel the whole team's session. Step 2 now runs the read-only `earlier-sessions.sh`, which matches recorded and live sessions by full id and selects only those it can show have no workers, no open obligations and nothing but idle shells; unavailable evidence excludes a session and is named as an incomplete check. Closing stays opt-in per session id. The rename instruction is in the generated Delivery section, covered by a test through `assign` for the developer, reviewer and tester.

## 3.19.0 — 2026-12-16

### Changed

- **Rex combines review and testing into one repair decision.** The team shares acceptance criteria, verifies disputed findings once and reports progress to the operator. One repair is available by default and a second needs evidence. Further diagnosis requires an explicit request (ADR 0071).

### Fixed

- **Writer replacement preserves the repair budget.** Task records migrate to schema 16. Older tasks above the new limit remain exhausted and eligible for diagnosis. A stop blocks plain assignments too, and the board waits for current adviser approvals. Regression tests cover replacement, terminal stops, missing progress and adviser verdicts.

## 3.18.0 — 2026-12-15

### Added

- **Design dashboards on demand.** The `design-dashboards` skill helps build and review KPI overviews, analytical views and live monitoring screens. Its local guide includes a worked example of a rollout decision when data goes stale.

## 3.17.1 — 2026-12-12

### Fixed

- `skills/release/resolve-publish-run.sh` rejects an abbreviated `<head-sha>` with exit 2 and a hint to use the full 40-character SHA, instead of polling until the budget runs out.

## 3.17.0 — 2026-12-12

### Changed

- **Install guidance independently of hosted review.** ACR guidance and web-only checks need no Codex credential. Explicit reviewer enrollment verifies the destination and authority before seeding a missing secret. Refresh leaves credentials alone (ADR 0070).
- **Check setup tools before use.** Guidance requires the supported ACR release. The README badge now links to GitHub Releases.

### Fixed

- **Check dependency renewal in the consumer.** The reviewer now checks action tags and CLI pins separately, including the scope of any custom manager.

## 3.16.0 — 2026-12-12

### Changed

- **Prepare the release entry before verification.** The first push includes the checked entry. Reuse a pending entry and skip fragments for internal-only changes.

## 3.15.4 — 2026-12-12

### Fixed

- **ACR publish tags as the workflow bot**. The first live publish failed with "Committer identity unknown" when creating the annotated release tag; the Publish step now carries the github-actions[bot] identity, and the wiring test requires it.

## 3.15.3 — 2026-12-12

### Fixed

- **Clearer diagnostics**. `test_verify_merge_ci.sh` cleans up through a named function and reports the failing line with the script result and stderr; the `hooks/beans-prime.sh` header states what is emitted when the CLI Commands heading is missing (bean cp-ct9s).

## 3.15.2 — 2026-12-12

### Fixed

- **ACR publish path hardening**. A release with missing or failed assets no longer counts as released, a failed local tag read stops the publish instead of reading as "no tag", the newer-tip guard is a tested script, the workflow gating has a wiring test, and the release skill binds the version `assigned-version.sh` printed before verifying the release.

## 3.15.1 — 2026-12-12

### Fixed

- Report the version that consumed the merge’s own fragments when successive PRs land before the first release finishes.

## 3.15.0 — 2026-12-12

### Changed

- Suggest a Rex round once when a contract or security change warrants independent checks. Explain the work involved and keep going solo unless the operator requests a team.

## 3.14.0 — 2026-12-12

### Fixed

- Check the reviewed head, actual PR base and expected push runs for the merge commit before cleanup. Discover expected workflows from the merged YAML with Ruby’s standard library (ADR 0069). Distinguish PR-only workflows from a missing push run.

## 3.13.0 — 2026-12-12

### Changed

- Answer local questions directly, record substantial investigations in Beans (ADR 0068) and take authorized fixes in owned repositories through verification and release within the requested scope.

## 3.12.0 — 2026-12-12

### Changed

- Fit the daily rules into the shared instruction budget while keeping the full requirements in linked skill references (ADR 0066). Resolve release and Rex commands from installed skills in the consumer checkout.

## 3.11.0 — 2026-12-12

### Changed

- **`rules/ci-safety.md` points to a release reference for its exceptions and mechanics**. The preconditions of both exceptions, the publication forms, the review-trigger rules and the queued-checks diagnosis moved word for word into `skills/release/references/ci-safety-details.md`; the rule keeps every directive, names each exception and states the default. `rules/context-artifacts.md` now allows carve-out preconditions in a skill reference the rule links as binding. `agent-plugin.yaml` declares the three skills so references ship. The rule drops from 7,390 to 2,270 bytes. ADR 0066 records the approach, the first step of fitting the rules into ACR's 24 KB rendered limit.

## 3.10.0 — 2026-12-12

### Changed

- **The release watch waits for the Codex verdict only where the repository enrolls the policy reviewer** (`docs/adr/0067-codex-lane-owed-where-enrolled.md`, supersedes ADR 0014). An owned repo with CI but without `.github/workflows/review-codex.yml` waited out the 900-second budget on every PR and ended `pending_at_budget`. `poll-pr-reviews.sh` now enrolls the Codex lane when that file exists at the PR's base or head commit, or its check runs on head. It reads that in one GraphQL query at the exact OIDs, with every value passed as a variable. Any failed or malformed read exits non-zero and never reads unenrolled. The onboarding PR waits for the verdict it introduces, and a PR deleting the workflow still owes one. `watch-pr-reviews.sh` separates owed from blocking: it waits only for lanes the poll marks `expected`. A Codex `CHANGES_REQUESTED` still blocks when the lane is not owed, including one on an older commit: such a block stays listed in `unowed_lane_blocks` until it is dismissed or superseded. Missing `expected` metadata reads as owed. Current-head binding, `other_reviews` bodies and human or Copilot blocks are unchanged.
- **A PR with no hosted check and no enrolled reviewer merges on local checks bound to its head.** The poll reports `no_hosted_gate` with named blockers. Ownership, a same-repo PR, no protection-required checks, reviews or deployments, no gating ruleset rule, no workflow file that could still register CI, no pending request or block, and `CLEAN`/`MERGEABLE` all have to hold. On such a PR the watch returns the new `local_checks_required` until `--local-checks-head <sha>` names the live head. `skills/release/SKILL.md` Step 5 runs the checks on a clean checkout first. The scripts never run a supplied command. `rules/ci-safety.md` Always Watch CI names this path.
- **Hosted `ready` waits for GitHub's own gates.** A required check that has not registered, `REVIEW_REQUIRED`, or a `BLOCKED` merge state now holds `ready`. A superseded same-lane `CHANGES_REQUESTED` returns the new `stale_review_block`. Step 5 dismisses it and watches again, where Step 7 used to dismiss it right before merging. Step 7 merges with `--match-head-commit` set to the ready snapshot's head, so a push after the evidence cannot merge untested.
- **`ci.status` `none` beside a posted verdict is no longer `ready`.** An empty checks read proves nothing on its own; only the no-hosted-gate path ends such a watch.

### Fixed

- **Malformed or ambiguous `gh pr checks` output no longer reads green.** Every exit 8, and every output mentioning "no check", used to map to an empty list, and any JSON array, `[{}]` included, read as a result. Stdout now has to be one JSON array of records with a string `name` and `workflow` and a bucket gh defines. Exit 8 never reads `success` or `none`; gh 2.106.1's `--json` path never exits 8, so that case is defensive coverage. Only gh 2.106.1's exact `no checks reported on the '<branch>' branch` message, on exit 1, reads as no checks. Anything else fails the poll.

## 3.9.0 — 2026-12-12

### Added

- **ACR publish path, off by default**. The publish workflow can install a pinned `acr` and tag and publish the release commit, only while the repository variable `ACR_PUBLISH` is `true` (`scripts/install-acr.sh`, `scripts/publish-acr.sh`, `skills/release/github-release-version.sh`). The release skill and `rules/ci-safety.md` read a workflow-tagged GitHub release. ADR 0065 records it. ACR still refuses the 30 rules (24 KB Antigravity `AGENTS.md` limit), so the switch stays off.

## 3.8.0 — 2026-12-12

### Changed

- **Releases no longer publish to Tessl**. The publish workflow keeps its Rust gate, diagnostics, suites, version assignment and release commit, and drops the Tessl lint, publish and dry-run steps. `scripts/assemble-release.sh` stops reading the registry. `tests.yml` replaces the Tessl lint job with `scripts/check-plugin-structure.sh`, which checks the manifests, declared rules and skills, skill front matter and version agreement. The release skill names a Tessl channel only for a publish path that calls `tessl plugin publish`, so this repo reads as having no channel. `rules/context-artifacts.md` Versioning and CHANGELOG defines that mode: versions are assigned and nothing is published. ADR 0064 supersedes ADRs 0057, 0060 and 0063. README.md, changelog.d/README.md and the script headers that described registry-based versions and publication now match. Tessl consumers stay at 3.7.0 until the ACR publish path lands (ADR 0064).

### Removed

- **`scripts/publish-plugin.sh`** and its two test suites. `scripts/bundle-rexlead.sh` stays.

## 3.7.0 — 2026-12-12

### Added

- **Rules-only `agent-plugin.yaml`**. The 30 rules, with their activation, are declared for the ACR registry. `acr validate .` reports the package valid. Skills and hooks stay out until each stops assuming Tessl. ADR 0063 records the staged move from Tessl to ACR.

## 3.6.0 — 2026-12-11

### Changed

- **The release assembler and the changelog guard know the ACR manifest**. When a root `agent-plugin.yaml` exists, `scripts/assemble-release.sh` sets its single top-level `version:` line to the release version (exit 2 before any write when it has none or several), `scripts/push-release.sh` adds it to the release commit when present, and `scripts/check-changelog-fragment.sh` treats it as shipped content and refuses a PR that edits its `version:`. `rules/context-artifacts.md` applies to it. No manifest exists yet, so nothing changes until the ACR manifest lands (bean `cp-7dfu`, step 1). A new or edited manifest whose `version:` is not exactly one `version: X.Y.Z` line fails the guard, with the same predicate the assembler uses. Tests: four checks fail against the old scripts, all pass now.

## 3.5.0 — 2026-12-11

### Changed

- **`spawn --safe` seats grok and codex** (issue #203, bean `cp-55v9`, ADR 0062). grok gets `--permission-mode default`; codex gets `--ask-for-approval on-request --sandbox workspace-write`, after the model and effort flags. A 2026-12-11 headless live check on the operator's bypass configs showed each flag beat the config: grok did not run the command, codex refused it. codex `on-request` asks only for what the model escalates past the workspace sandbox, never per command, and is documented as weaker in `skills/rex-teamlead/references/safe-spawn.md`. Task records go to `schema_version` 15 with `grok` and `codex` in `ASK_FIRST_SINCE`; a record at 14 still reads and migrates, and one naming a grok or codex `ask-first` worker is `state_corrupt`. `--safe` on a held allow-all or `legacy` grok or codex worker is `tier_mismatch`. `hooks/stop-handoff-hygiene.sh` reads schema 15. agy, pi and copilot still refuse `--safe`. Tests: `test_grok_and_codex_safe_record_ask_first_and_reconnect_reports_the_flags`, `test_safe_flags_follow_the_model_and_effort_flags`, `test_no_ask_first_launch_carries_a_bypass_flag_and_the_other_kinds_refuse_safe`, `test_safe_cannot_reconnect_to_a_legacy_grok_or_codex_worker`, `a_version_14_record_migrates_to_15_keeping_launch_modes`, `grok_and_codex_ask_first_is_refused_below_15_and_reads_from_it`. The interactive `wait` probe runs on the candidate.

## 3.4.2 — 2026-12-11

### Fixed

- **`hooks/rex-team-status.sh` no longer reads a records directory it cannot stat as absent** (#205). With a macOS `deny readattr` ACL on `~/.rex-team` and no built rexlead, `proven_absent` stopped at the readable parent and the cold path stayed silent. It now lists that parent and treats a listed name, or a listing error, as unknown, so the hook prints "state unknown". A macOS test sets the ACL and failed before the change; it skips on other hosts.

## 3.4.1 — 2026-12-11

### Changed

- **The Tessl manifest `repository` URL is lowercase** (`https://github.com/gamussa/coding-policy`). GitHub treats the case as one repository, and `acr migrate tessl-plugin` compares it case-sensitively with the Tessl name `gamussa/coding-policy`, refusing `invalid_source` otherwise. First step of the ACR migration prep (bean `cp-7dfu`).

## 3.4.0 — 2026-12-11

### Changed

- **The Codex SessionStart adapter is a Bash script**. `hooks/codex-session-start.sh` replaces `hooks/codex-session-start.py` with the same stdin, argv, stdout and exit contract, and runs each child hook under `hooks/bounded-run.sh` instead of its own process-group code. Codex now needs Bash and `jq`, not Python 3.11 (ADR 0061); a host without `jq` gets an error naming it. `hooks/hooks.json` registers the new script; the README names it and drops the direct-Python exception paragraph for it. The suite is `hooks/tests/test_codex_session_start.sh`, 64 checks including a child past its deadline whose process group is stopped, a hook outside `hooks/session-start-hooks.txt` that never runs, and the manifest and Stop-handler parity checks. A guard check shown failing: with the allowed-list test disabled, four checks go red.

## 3.3.3 — 2026-12-11

### Changed

- **`rex-teamlead` SKILL.md** names Trellis as the reader of the `board` JSON.

## 3.3.2 — 2026-12-11

### Changed

- **`rexlead` test support modules drop their module-wide `#![allow(dead_code)]`**. `tests/support`, `tests/fake_rex` and `tests/gate_support` now carry `#[allow(dead_code)]` with its reason only on the items some suite mounting the module leaves unused, per `rules/language-diagnostics.md`; the `Launched.block` field, which no suite read, is removed. `cargo clippy --all-targets --locked -- -D warnings` stays clean (#199).
- **`rules/review-severity.md`** ends the Judge-Accepted Defect carve-out lead line with its period (#199).

### Fixed

- **`rexlead` refuses a task record that repeats a key**. A repeated key let its last value decide the read silently, while the board view already refused it. The task-record read (`team` commands) now fails `state_corrupt` naming the key and telling the operator to restore or remove the file and run `team up`; the lead's Stop gate (`hook.rs`) and the lead-marker release (`markers.rs`), which decide on `lead_session`, `schema_version` and `task` from the same files, read such a record as unreadable. Tests feed a record with a repeated key to each reader and expect the refusal, and the same record without the repeat to read; each was shown failing before the change (#199).
- **The session-start team status and the handoff-hygiene Stop hook refuse the same records**. `rexlead --session-start-status` read task records leniently, and `hooks/stop-handoff-hygiene.sh` read them with `jq`, which keeps a repeated key's last value: a record whose repeated `workers` ended in `{}` hid a live worker, and the hook offered its worktree for removal. The status now skips a record that repeats a key or holds `NaN`/`Infinity` with a `could not read <file> (ValueError)` warning. The hook streams the record through `jq --stream`, counts each value's path once, and treats a repeated path or a non-finite number as an unparseable record: it warns and offers no worktree for removal. It also refuses a number literal past the float range (`1e1000`), which `jq` reads as `Infinity` and the owner accepts. `state-schema.md` names every reader that applies the rule. Reject and accept cases run through `hooks/rex-team-status.sh` and the Stop hook as the agent invokes it; each reject case was shown failing before the change (#199).

## 3.3.1 — 2026-12-11

### Fixed

- **Claude Code Stop hooks run again**. The `nativeHooks.claude-code.Stop` entries declared `"command": "bash"` with the script in `args`. Tessl copies native hooks into `.claude/settings.json` unchanged, and Claude Code runs only a hook's `command` string, so each Stop hook ran bare `bash`, which read the hook's JSON payload on stdin as a script and exited 127 ("Stop hook failed, exit 127" on every stop). `stop-handoff-hygiene.sh` and `rex-team-stop.sh` never ran. Both are now single command strings, matching the native SessionStart hook and the Codex Stop hooks. `hooks/tests/test_stop_handoff_hygiene.sh` pins the shape: no claude-code native hook may use `args`, and Stop runs the two scripts in order (red on the previous manifest, green now). Consumers pick the fix up on the next `tessl install`.

## 3.3.0 — 2026-12-11

### Fixed

- **A registry install can build the Rex team lead**. The Tessl registry serves an installed plugin without `.rs`, `.toml` and `.lock` files, so the `rexlead` crate never reached a consumer and every `rex-team.sh` command failed with `setup_error` ("the Rust source is missing") while `tessl install` reported the plugin up to date. Found on 2026-12-10 in NapTimer at 2.8.0: a publish dry run lists the crate, a local-path install carries it, a registry install does not. The published plugin now also carries the crate's build inputs as one plain-text bundle, `skills/rex-teamlead/rexlead-source.txt`, written by `scripts/bundle-rexlead.sh` and never committed; the publish workflow publishes through `scripts/publish-plugin.sh`, which copies the tracked files to a temporary directory, writes the bundle there, publishes from that copy and publishes nothing without the bundle, so the checkout is never written. `build-rexlead.sh` builds from `rexlead/` when it is there and otherwise unpacks the bundle, checking every file against its digest; `--unpack <dir>` writes the verified source for a by-hand build into an empty directory, and a repeat into the same directory changes nothing (ADR 0060). Proven with a fake cargo on a bundle-only plugin (build, locate, five kinds of damaged bundle refused) and by a publish dry run from a staging copy that lists the bundle; a path `.gitignore` or `.tesslignore` matches is not packed even there, so neither may match the bundle.

## 3.2.1 — 2026-12-11

### Fixed

- **`spawn` never removes a worktree under a tab that may be running** (#215). A `rex run` that timed out or answered unreadably was cleaned up as a refusal: the worktree was removed under an allow-all tab that may have opened, or the tab went unnamed. Only a refused launch removes what `spawn` created now; an unknown outcome keeps the worktree and names the tab, and a record that cannot be saved after the launch closes the tab first, unless the save failed after its rename landed and the record already names the worker. A failed save whose record cannot be read back keeps the tab and the worktree and names both with `team down --task … --role …`: whether the record names the worker is unknown. Tests: `test_a_seat_save_that_failed_with_the_worker_absent_closes_the_tab_and_worktree`, `test_a_seat_save_that_failed_with_the_record_unreadable_keeps_the_tab_and_worktree`, `test_a_launch_with_no_answer_keeps_the_worktree_and_names_the_tab`, `test_a_launch_answered_unreadably_keeps_the_worktree_and_names_the_tab`, `test_a_record_that_cannot_be_saved_after_the_launch_closes_the_tab`.
- **A failed model check keeps `model_mismatch` when closing the tab fails** (#215). A close that failed with an OSError returned that error before the record was cleared and the worktree removed. Every undo step now runs and names its failure beside the cause. Test: `test_a_close_that_fails_unreadably_keeps_the_model_cause_and_still_removes_the_worker`.
- **A paste or Enter that fails with its effect unknown opens `delivery_unconfirmed`** (#215). An OSError or a malformed answer returned with the dispatch counted and no obligation open, so `standup --ask` could paste over an unsubmitted brief and an `assign --fix` round was counted twice. Tests in `session_dispatch.rs`, `session_spawn.rs` and `session_standup.rs` named `…unreadably…`.
- **A deadline or a signal kills the child's whole process group** (#215). Only the direct child was killed at a deadline, so a helper it started (`gh`, `openusage`, a board git call) kept running. The child now leads its own group, which the terminal's SIGINT, SIGTERM or SIGHUP never reaches, so the wait holds the interrupt handlers: a signal kills the group first, then ends `rexlead` as before. The signal is raised again on every return path of the wait, a call that finished, timed out or failed as the signal arrived included, so `rexlead` never goes on with a command it was told to stop. A cancelled `rex run` can no longer open a tab after the command is gone. A signal `rexlead` was started ignoring (`nohup`, a background job from a shell without job control) stays ignored, in `check` too: it never cancels a call, and the child inherits the ignored disposition as before. Tests: `process::tests::a_deadline_kills_what_the_child_started_too`, `a_signal_that_ends_rexlead_ends_the_rex_call_it_was_waiting_on`, `a_signal_caught_as_the_rex_call_finishes_still_ends_rexlead`, `a_signal_rexlead_was_started_ignoring_never_cancels_a_rex_call`, `an_ignored_signal_stays_ignored_and_a_default_one_is_caught_then_restored`.
- **Status reads inside a `wait` are bounded by the wait's budget** (#215). Each read got the full 30 s call budget, so `wait --timeout 5` against a silent Rex returned after about 30 s as `rex_failed`. A read now gets what is left of the wait, at least one second, so a silent Rex fails the wait within about a second of its budget, as `rex_failed` naming the bound the read had. Tests: `a_wait_whose_status_reads_go_unanswered_fails_within_its_own_budget_naming_the_bound`, `a_wait_with_no_budget_left_still_gives_its_status_read_the_floor`.
- **A record save syncs the records directory after its rename** (#215), so a power loss cannot roll a saved record back. Tests: `store::tests::a_save_that_cannot_sync_the_records_directory_fails_and_keeps_the_record`, `store::tests::a_failed_directory_sync_after_the_rename_fails_the_save_with_the_record_published`, `test_a_seat_saved_but_not_flushed_keeps_the_tab_and_worktree_the_record_names`.
- **`up` refuses a new task id starting with `lead-`** (#215). Task locks and lead-marker locks share `<name>.lock` in `REX_TEAM_HOME`; the usage error says why. A record already named `lead-*` keeps `schema_version` 14 and still works with a repeated `up`, every other command, the board and the status hint. Only a regular-file record that loads keeps the id: a dangling symlink, a symlink to a record, a directory, an unreadable file or a record that does not load is refused before the lock is taken, naming the path and why. Tests: `a_new_task_id_in_the_lead_marker_lock_namespace_is_refused_naming_why`, `test_up_on_an_existing_record_in_the_lead_lock_namespace_reuses_it`, `test_up_refuses_a_lead_task_whose_entry_is_no_loadable_regular_record`, `test_an_existing_record_in_the_lead_lock_namespace_is_addressable`, `test_an_existing_record_in_the_lead_lock_namespace_is_listed`.
- **The `standup` markdown escapes worker text** (#215) as the board does with `visible()`, before the column widths are measured. Test: `test_the_markdown_escapes_worker_text_and_keeps_its_columns_aligned`.

## 3.2.0 — 2026-12-10

### Added

- **A Rex round can carry a title in its tab names** (ADR 0059). `up --title` stores `title` on the task record at `schema_version` 14, and `spawn` and `assign` prefix the worker tab with it. A record below 14 migrates to `title: null`. `board` tasks include `title`.

## 3.1.0 — 2026-12-10

### Changed

- **The Codex policy reviewer is told to keep severity proportionate** (`AGENTS.md` Proportion). Style, comment length and test-harness shell style are advisory unless they change behavior; a fix answers a finding with its smallest change, never a new subsystem, ADR, schema bump or live-system check; and a re-review reports only what the new commits introduced or left unfixed.

## 3.0.0 — 2026-12-10

### Changed

- **The README names Trellis as the live board.** A request for a board of every task is `rex-team.sh board` (`skills/rex-teamlead/references/board.md`), or Trellis.

### Removed

- **The `rex-board` skill and `skills/rex-teamlead/board-view.sh` are retired** (ADR 0058). [Trellis](https://github.com/gAmUssA/trellis) is the live board: it follows each agent's status per bean, and reads `rex-team.sh board`. That command and its JSON contract stay, so the operator's own tools and Trellis keep working. The `watch` terminal view, its tests, the `board_terminal` Rust test and the `rules/script-delegation.md` carve-out for `board-view.sh` go with it. A consumer that installed the skill loses it; update with `tessl update --force` or reinstall.

## 2.11.2 — 2026-12-10

### Fixed

- **`rexlead` no longer hangs or grows on a report that is not a regular file** (issue #215). A worker writes the report and note files a record names, and `read_bytes` followed a symlink and blocked on a FIFO, so a worker could hang the lead's Stop gate. Those reads now go through the bounded regular-file reader (16 MiB cap); a symlink, FIFO, device or oversize file reads as unreadable.
- **The lead marker is replaced atomically**, so a Stop gate that runs during `team up` or `spawn` never reads it half-written.
- **A repeated `spawn` refuses a different commit or kind.** `team spawn --role review --ref <new sha> --read-only` on a live reviewer used to reconnect to the old checkout while the brief named the new SHA; it is now `tier_mismatch`, as is asking a writer for read-only or the reverse.

## 2.11.1 — 2026-12-10

### Changed

- **`rules/code-comments.md` states two points its reviews had left open** (issue #199, from #171). A comment a configured linter requires counts as code, and a note runs one line, or two at most when the second carries a new fact.
- **The Rust crate no longer narrates the Python it replaced.** The "ported from `team.py`" clauses in `rexlead`'s crate, module and test headers are gone; the remaining `team.py` provenance comments are tracked in bean `cp-3crg`. `.gitattributes` says `merge=ours` needs a configured merge driver.

## 2.11.0 — 2026-12-10

### Added

- **The Stop hook can check Rust on the changed set** (issue #187, ADR 0056). With `STOP_HYGIENE_RUST=1`, a changed `.rs` file puts its crate through `cargo fmt --check` and `cargo clippy --all-targets --locked -- -D warnings`, run from the crate's directory under `hooks/bounded-run.sh`; a finding blocks the handoff once, a missing `cargo` blocks with install guidance, a missed deadline is a note, and a `.rs` file with no `Cargo.toml` above it warns. Without the opt-in the hook runs no cargo and names the unchecked files, because cargo can run the repository's own code outside the agent's sandbox. `rules/language-diagnostics.md` and the README name the opt-in.

## 2.10.0 — 2026-12-10

### Fixed

- **Step 8 of `skills/rex-teamlead/SKILL.md` runs `wait` in the background** (issue #173). A foreground `wait` left the lead sitting after a worker finished, and a detached one never woke it. The step now says to run it as a background command and yield until it reports, and to run it again on `state: timeout`. Steps 14 and 19 run theirs the same way. A worker-to-lead push stays out: the report file and the worker's Rex status are the two signals, and Trellis shows the live status to the operator.

## 2.9.2 — 2026-12-10

### Fixed

- **A lead terminal that exports no `REX_SESSION` is still found** (issue #175). Rex 1.0.2-preview.1 stopped exporting it to a resumed terminal, so `team up` bound no lead and the Stop gate stayed silently off. `skills/rex-teamlead/rex-session.sh` resolves the session from `rex whoami --json` (`session_id`) when only `REX_BLOCK` is set; `rex-team.sh` and `hooks/rex-team-stop.sh` call it and warn when it cannot answer. Step 1 of `skills/rex-teamlead/SKILL.md` names the fallback. Tests: `skills/rex-teamlead/tests/test_rex_session.sh`, the launcher suite and the Stop hook suite.

## 2.9.1 — 2026-12-10

### Fixed

- **The Stop hook no longer offers a live Rex worker's worktree for removal** (issue #176, ADR 0055). `hooks/stop-handoff-hygiene.sh` reads the Rex team records and asks the live Rex server whether each worker's block still exists; a live worker's worktree stays off the orphaned-worktree report, and a stale record protects nothing. A record that is malformed or not the current `schema_version`, a symlinked record, an unlistable records directory, or a Rex that does not answer within its deadline (`hooks/bounded-run.sh`) offers no worktree for removal and warns (`skills/rex-teamlead/state-schema.md` Worktree Reader). Tests cover live, stale, forgotten, symlinked, malformed and unavailable cases.

## 2.9.0 — 2026-12-10

### Fixed

- **`spawn --safe` is claude only until a live check shows the flag beats a bypass config** (issue #203, ADR 0054). Omitting the allow-all flag left a bypass setting in the operator's own config in force. claude gets `--permission-mode default`. A 2026-12-10 live check with `defaultMode: bypassPermissions` left the file uncreated and reported one permission denial. grok `--permission-mode default` created the file in a headless run. `codex exec` rejects `--ask-for-approval`. grok, codex, agy, pi and copilot: `--safe` is a usage error that names the kind. grok and codex point at `skills/rex-teamlead/references/safe-spawn.md`. `launch` carries claude's flags. A reconnected worker's `launch` is rebuilt from the recorded `launch_mode`.
- **Task records at `schema_version` 13 record `launch_mode`** (issue #203, ADR 0054). `spawn` writes `allow-all`, or `ask-first` for a `--safe` spawn of claude. A worker of an older record migrates to `allow-all` when `allow_all` is true, otherwise `legacy`. A `legacy` reconnect reports the agent argv with no permission flags. `spawn --safe` against a `legacy` claude worker is `tier_mismatch` and tells the operator to `down`, then spawn again with `--safe`. At 13 a missing or unknown `launch_mode` is `state_corrupt`. The pair is invariant: `allow-all` if and only if `allow_all` is true; `ask-first` and `legacy` require `allow_all` false; `ask-first` is admitted by `ASK_FIRST_SINCE` at the record's version (`claude` at 13). A later kind is a schema bump. Every mismatch is `state_corrupt` naming `launch_mode`.

## 2.8.0 — 2026-12-09

### Changed

- **The session-start Rex team status runs in `rexlead`, and the Python reader is gone.** `hooks/rex-team-status.sh` now finds `rexlead` with `build-rexlead.sh --locate --path`, a new locator mode that keeps the JSON answer and also writes the bare path on descriptor 3, and runs `rexlead --session-start-status`. The reader shares the crate's schema version, JSON and timestamp code instead of keeping its own copy. It refuses symlinked, non-regular and oversized records with a warning, and every `rex` call shares one deadline. The roster and its silences match the Python reader; warnings for refused or oddly named files are reworded. Two behaviours changed: a records directory that cannot be listed reports an unknown team state, and with no usable `rexlead` (a fresh plugin version before any `rex-team.sh` command built it, or a failing binary) a Rex terminal whose records directory may hold task records gets one `state unknown` status instead of nothing. That directory is resolved as `rexlead` resolves it, an unset `HOME` included, and an unsearchable ancestor counts as possibly holding records. See [ADR 0052](docs/adr/0052-rex-team-session-start-status-in-rust.md), which supersedes ADR 0048.

## 2.7.0 — 2026-12-09

### Changed

- **The repository tracks its work with beans** (ADR 0053). `.tesslignore` excludes `.beans/` and `.beans.yml`, so no bean ships in the plugin.
- **A backlog of `draft` or `todo` beans can be committed without code** (`rules/work-tracking.md`).
- **State files a third-party tool owns follow that tool's format** (`rules/stateful-artifacts.md`).

## 2.6.0 — 2026-12-08

### Added

- **`status` names each worker's Rex `block`, and `down` reports the task's `session` and `workers_left`**. A caller such as a terminal dashboard can map a worker to its pane and close the task's session itself once `down` leaves no worker. Both outputs are additive: no field is renamed or removed, and the record stays at schema version 12. `down` still closes only worker tabs. Proven by `test_status_names_each_workers_block` and `test_down_reports_the_session_and_the_workers_left` in `skills/rex-teamlead/rexlead/tests/session_round.rs`, both shown failing without the change.

### Changed

- **Step 23 of `skills/rex-teamlead/SKILL.md` offers the operator the task's own Rex session to close at round end** (issue #180, Step 23 part only). The operator asked that finished rounds stop leaving sessions behind. Once `down` reports `workers_left: 0` and `attention` reports no open obligation, the lead reports the full session id `down` named as ready to close, with `rex session kill <session>`, and runs it only on the operator's yes. It never closes another session or its own `REX_SESSION`. The lead never kills on its own judgment: a lone tab or its label does not prove the shell is idle, and `rex session kill` ends every program in the session. See [ADR 0051](docs/adr/0051-rex-caller-outputs-and-session-closing.md). This is a process change, hence `minor`. The Step 2 sweep of older sessions and the do-not-rename delivery line from #180 stay open there.

## 2.5.0 — 2026-12-08

### Added

- **The Rust team lead reads agent usage from the optional `openusage` CLI** (issue #185, [ADR 0050](docs/adr/0050-rex-agent-usage-from-openusage.md)). `suggest` excludes a kind at 90% or more of a counted account-wide window, naming the window and its reset, and orders eligible kinds by seats, then known usage with the most room, then unknown usage, then the existing rotation; a seated role keeps its kind with a note. `status` adds `usage` to each worker, and `board` adds a `usage` object and one usage line per kind to `markdown`. grok reads the `cursor` (Grok Build) entry, agy reads `antigravity`, and pi is not applicable. openusage is resolved on `PATH` or `REX_TEAM_OPENUSAGE_BIN`, run once per command with a timeout and an output cap, and never installed; the child starts with the worker API-key variables removed. A missing, failing, stale or unknown-schema reading, or a counted window present without a valid utilization, is unknown usage with a fixed `reason` (`not_found`, `timeout`, `exit`, `malformed`, `unsupported_schema`, `stale`, `no_window`), ranked last and never counted as free; a counted window the provider omits is not evidence while another is valid. Room compares raw utilization. The board keeps output `schema_version` 1, with `usage` optional for readers and a missing kind read as unknown. No account id, display name or plan is output, logged or stored, and the record schema is unchanged. Proven by unit tests of the reader against fake `openusage` programs and integration tests of `suggest`, `status` and `board`; none runs the real CLI.

## 2.4.0 — 2026-12-08

### Changed

- **The Rex team lead now runs in Rust** (issue #184, ADR 0049). `rex-team.sh` runs the `rexlead` binary that `skills/rex-teamlead/build-rexlead.sh` builds with cargo 1.100+ on the first command of each plugin version, into `~/Library/Caches/coding-policy/rexlead/`; a warm cache needs neither cargo nor the network. Paths, command names, JSON and exit codes are unchanged, and records written by the Python version (`schema_version` 12 and older) load and migrate as before. Rex team rounds now run on macOS on Apple Silicon only, and need cargo instead of uv. The launcher forwards one new kind of stderr line: a first build's `{"warning":{"code":"cleanup_failed",…}}`, which names a cache path to remove by hand.
- **The Stop hook runs the `rexlead-stop` binary and never builds it.** It finds the binary with `build-rexlead.sh --locate`, which runs no cargo, creates nothing and takes no lock; with no ready binary a marked lead is held once with a block naming the build, as when Python was missing. A terminal outside Rex or a worker's is allowed without running anything. A task-record directory the gate cannot list, a lead marker it cannot read, a worker entry that is not an object, a Stop input `rexlead-stop` cannot read, or a gate that reaches no verdict (it exits 70) holds a marked lead once; only a missing directory or marker means none.
- **The Python `rexlead` package and its tests are deleted**, with the Python/Rust compatibility suites and the coverage list. All 503 Python tests were ported to Rust tests or dropped with a reason first: 500 ported, 3 dropped (a test counting `str.__eq__` calls, one injecting a Python `RuntimeError`, and the `python -m rexlead` entry point). The crate directory `rexlead-rs/` is renamed `rexlead/`, and its tests stay out of the published plugin (`.tesslignore`). The board's documented `watch` and pager lines, and the Stop hook as each manifest registers it, now run end to end against the built binaries in the crate's suites.
- **Where the commands write under `$REX_TEAM_HOME/<task>/`**, a symlink or another user's entry is refused with `unsafe_path`, where Python followed it: the `reports`, `memory` and `retros` directories and an existing review package. Packages and stowed notes are written through a fresh temporary file and renamed, and records are flushed to disk before their rename.
- **Small differences from Python on malformed input**: `spawn` refuses anything at a worker's worktree path with `worktree_conflict`, a dangling symlink included; a tab label whose `rex` cannot start is reported in `tab_label_error` instead of failing the command; git output that is not UTF-8 no longer fails `check`; and a file name that is not UTF-8 shows as U+FFFD. Each `rex`, `gh` and board `git` call stays within its budget while its output is read, as Python's `timeout=` did: a descendant still holding the call's output pipe times the call out, and an interrupted `check` still answers `check_interrupted`. An output pipe that fails mid-read fails the call, never returns short output.
- **Three crates**, pinned in `Cargo.lock`: `sha2` 0.10.9 (std has no SHA-256), `icu_properties` 2.3.0 (std has no Unicode property data) and `libc` 0.2.191 (std exposes no `O_NOFOLLOW`, `strerror` or `getpwuid`). A cold first build fetches them from crates.io.

### Security

- **`spawn` starts every worker with 54 API-key and cloud-billing variables removed** (issue #186). Agents run on the operator's subscriptions, and Rex starts a worker through its login shell, whose profile exports such keys: the worker's argv now begins `env -u <name> …`. The names (`WORKER_UNSET_ENV` in `rexlead/src/commands/session/spawn.rs`) are the nine the issue names plus every provider key and billing switch a scan of the installed `claude`, `codex`, `grok`, `agy` and `pi` found. It applies to every agent kind, with or without `--safe`. Subscription logins (`CLAUDE_CODE_OAUTH_TOKEN`, `CODEX_ACCESS_TOKEN`, copilot's `GH_TOKEN`/`GITHUB_TOKEN`) and base URLs still reach the worker; copilot's own reads could not be scanned. A worker reconnected by a repeated `spawn` keeps the environment it started with.
- **Pi runs only on a local model.** `spawn` refuses, before any tab, worktree or record write, a pi `--model` whose provider is not in `PI_LOCAL_PROVIDERS` (`ollama` and the installed pi's loopback providers `omlx`, `rec`, `splash`, `unsloth`, `mtplx`, `inferd`); every pi built-in provider is hosted, and an unknown one is refused. A pi worker also starts without the 21 AWS and Google credential variables pi's bundled SDKs read (`PI_UNSET_ENV`). Other kinds keep those for the work itself; the Bedrock and Vertex switches they read are removed.

## 2.3.0 — 2026-12-08

### Added

- **The Rust foundation of rexlead, the Rex team lead** (issue #184, slice a, ADR 0047). `skills/rex-teamlead/rexlead-rs` is one Cargo package, a library and the `rexlead` binary, with `Cargo.lock` committed, the toolchain pinned in `rust-toolchain.toml` and no dependency beyond the standard library: `clap` was rejected because its errors and exits would have to be mapped back to argparse's anyway, and `serde_json` because the only JSON this slice writes is the error envelope. It parses every `team` subcommand and option with Python 3.13 argparse semantics (abbreviated long options, `--opt=value`, `-h`, repeated and appended options) and answers usage errors with the same `{"error": {"code": "usage_error", …}}` bytes and exit 2. Numbers accept exactly what Python 3.13's `int` and `float` accept: Unicode 15.1 decimal digits and whitespace, PEP 515 underscores and the 4,300-digit integer limit; an integer beyond `i64` keeps only its sign, the one bounded contract ADR 0047 records. The independent review found the first cut refused `٣` and accepted a leading U+001C, which Python treats the other way round. A 383-case comparison against the Python 3.13.17 parser now finds no difference in outcome or message. Every command answers `not_ported` (exit 1): `rex-team.sh` still runs the Python implementation, which stays the behavior specification.
- **`skills/rex-teamlead/build-rexlead.sh`, the build-on-first-use bootstrap**, not yet wired into `rex-team.sh`. The plugin ships source only; the first use compiles it into `~/Library/Caches/coding-policy/rexlead/<arch>-<key>/`, keyed by the SHA-256 of the manifest, lock file and sources, running `cargo fetch --locked` then `cargo build --release --locked --offline` from the cache under `env -i`, so the calling project's `.cargo/config.toml` and `rust-toolchain.toml`, `RUSTFLAGS` and wrappers never reach the build. Config on the cache's own ancestor path still applies: cargo and rustup search every parent of the cache, so `~/.cargo/config.toml`, a `~/rust-toolchain.toml` and rustup's default and directory overrides reach it. Concurrent first runs build in isolation and publish with an atomic rename; a warm cache needs no cargo. Every cache directory and the binary must be the user's own, no symlink and writable by nobody else: review showed a 0777 cache, a directory in place of the binary and a symlinked entry were all trusted, the last writing the binary outside the cache. Cargo's stdout and stderr go to `/dev/null`, so nothing cargo prints, a credential included, reaches a file, the cache or the envelope; a failed `--version`, fetch or build step names the step, cargo's exit status and the command to run by hand to see its output. An earlier cut kept a build log on failure behind a pattern redactor, and review found an `Authorization: Basic` credential passed through it; no redactor can enumerate every credential shape, so no output is kept. No cargo, a failed fetch (offline), a failed build, an unwritable or unsafe cache, a failing `uname` and a platform other than macOS on Apple Silicon each answer exactly one `setup_error` envelope naming the fix. A staging path the exit cleanup cannot remove adds one `cleanup_failed` warning line and never changes the exit status: review found an unguarded `rm` in the `EXIT` trap, under `set -e`, turned a successful build into exit 1. Its harness, `tests/test_build_rexlead.sh`, builds with the real cargo on macOS arm64 and runs its platform-independent cases everywhere.
- **`scripts/rexlead-coverage.tsv` and `scripts/check-rexlead-coverage.py`**: every one of the 502 Python tests unittest discovers under `skills/rex-teamlead/tests/` maps to a Rust test (2), `pending` (500) or `dropped` with a reason (0); the check fails on a missing, stale, duplicate or malformed entry, or on a Rust test the `cargo test` listing lacks. It inventories through unittest discovery, after review found an AST scan missed classes based on an aliased or imported `TestCase`, and it fails closed on a suite that does not import or a tree with no test. Both stay out of the published plugin under `scripts/`.

### Changed

- **CI runs the Rust checks on macOS Apple Silicon** in a `rust-macos` job of `tests.yml`, through the `.github/actions/rust-checks` composite action: the pinned toolchain, `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test` through the zero-test guard, the coverage list against cargo's test listing, and the bootstrap tests. Renovate renews the toolchain pin and the action's uv pin.
- **The publish job runs no Rust check; the PR's `rust-macos` job is the Rust gate for now.** A merge landing between a PR's checks and the publish run, or `push-release.sh`'s rebase retry, can publish a tree no Rust check saw; #191 tracks binding publication to the Rust-validated source before the cutover slice (ADR 0047). An earlier cut ran the Rust checks in the publish job and refused to publish anything but the validated commit or its release commit, but with `push-release.sh` rebasing onto a later `main` that guard skipped a version and failed the publish when the incoming merge carried its own fragment, so it was dropped. Only the `rust-macos` job proves the bootstrap; it runs the cargo commands directly. The Darwin branches of `run-tests.sh` and `run-diagnostics.sh` are proven by their own suites under a fake `uname`, and no CI job runs either script against the real crate on macOS.
- **`scripts/run-cargo-tests.sh`: one zero-test guard for every cargo test run.** It fails a run where cargo exits 0 but executed no test (every test `#[ignore]`d, for one), which the first CI action accepted on cargo's exit code alone. `run-tests.sh` and the CI action both call it.
- **`scripts/run-tests.sh` and `scripts/run-diagnostics.sh` run Cargo packages on macOS**: a package is a test suite passing only when cargo's own counts show tests ran, and rustfmt and clippy join the diagnostics gate, each run from its package's directory so rustup honors the crate's `rust-toolchain.toml` (review found the first cut ran them from the caller's directory). Elsewhere they skip with a note, since rexlead builds on macOS only; a missing cargo on macOS is a setup error.
- **Rust rows in the stack tables** of `rules/code-formatting.md`, `rules/language-diagnostics.md` and `rules/testing-standards.md`, and `Cargo.toml` with `--locked` builds in `rules/dependency-management.md`. `rules/language-diagnostics.md` now says the Stop hook runs shellcheck and pyright over the changed set, which is what it does; #187 tracks adding the Rust checks there without the hook building rexlead. `Cargo.lock` is marked `linguist-generated=true merge=ours` in `.gitattributes`, and a source-index test fails for any tracked `Cargo.lock` without them. The plugin descriptions name Rust among the stack defaults.

## 2.2.0 — 2026-12-08

### Added

- **Session start reports the live Rex team.** `hooks/rex-team-status.sh` restores what the removed Herdr team-status hook did: in a Rex terminal it names each live worker as `<task>/<role> (<agent>) <state>`. It reads task records without writing and reports `unknown` for a state Rex cannot vouch for (ADR 0048).

## 2.1.0 — 2026-12-08

### Added

- **`rex-team.sh board`: a read-only, per-project board of every Rex team task** (issue #164, slice 1, ADR 0046). It reads every `$REX_TEAM_HOME/*.json` record without locking, migrating or writing, and derives stages from the current record `schema_version` only: as a non-owner reader under `rules/stateful-artifacts.md`, it shows any older record as `unknown` (`state_older`) with the instruction to run `team status --task <task>` so the owner migrates it, groups tasks by the main checkout of their `repo` so linked worktrees share a project (git runs without `GIT_DIR` and the other repository-selecting variables, so the caller's environment cannot regroup them), and derives each stage (`develop`, `check`, `review`, `test`, `gate`, `needs-human` or `unknown`) from recorded activity alone. `gate` needs the writer's latest assignment to predate its passing check, the approving review and the passing tests. A closed round, an adviser-only assignment, a tie, or a corrupt (a duplicate JSON key included, found in one pass), older or newer record stays `unknown` with its reason, and never fails the board. The JSON carries a plain-text `markdown` view no wider than `--width`, with every dynamic value's control, escape and bidi characters shown escaped; `references/board.md` documents running it live in a Rex tab through `watch`, and reading the whole snapshot in a pager; both run the new `skills/rex-teamlead/board-view.sh` (`live` or `page`), which holds the pane width within the bounds of `--width`, reads it from `COLUMNS` under `watch` and from an argument in an interactive shell (which does not export `COLUMNS`), and fails visibly with no empty page when the board fails. `page` runs `less` in its secure mode with no history file, no input preprocessor and no lesskey file, whose `#env` section would otherwise outrank the environment, so paging writes nothing. Its tests are `tests/test_board_view.sh`, and a real `less` on a pty in `tests/test_board.py`.
- **New `rex-board` skill: show the Rex project board, read-only.** An action router (print the board once, open the live view in a Rex tab, or hand the operator the pager command) that never runs `up`, `spawn` or any other command that writes, and tells the operator the board is recorded activity, not live state. The PR #181 policy review found that adding board triggers to the `rex-teamlead` description turned that sequential team-round workflow into an intent router whose preamble still said to process every step in order; the board triggers moved here and `rex-teamlead` now invokes `Skill(skill: "rex-board")` for a board request, keeping its `board` command row. The code, `board-view.sh` and the references stay under `skills/rex-teamlead`, and the new skill's steps use the plugin-mount paths.
- **Per-project board columns in `.rex-team/board.json`**, operator-authored, versioned and display-only, read from the main checkout's working copy. Version 1 renames, reorders and combines the six stages; a missing file selects the defaults and an invalid one falls back to them with a visible diagnostic (`skills/rex-teamlead/references/board-settings.md`).
- **`rules/script-delegation.md`: narrow exception for `skills/rex-teamlead/board-view.sh` plain-text stdout**, approved by the operator on 2026-12-07. The view's whole purpose is to put the board's `markdown` on a terminal for `watch` or a pager, so it cannot also emit JSON; the JSON stays on `rex-team.sh board`. The width clamping, invocation and `jq` extraction previously lived in `bash -c` strings in `references/board.md`, which the PR #181 policy review flagged under Scripts Are Real Files. Preconditions: it only renders `markdown`, its diagnostics go to stderr, its header documents its arguments and exit codes, it is tested, and it writes nothing.

## 2.0.0 — 2026-12-07

### Changed

- Retain Rex worker protection against shared-checkout synchronization and worktree cleanup, including conservative portable SessionStart handling. Move live policy and documentation references to Rex and retarget routing, standup and release-gate evals. Use Rex's nonce and candidate report markers, reviewer `approve`/`changes-requested` verdicts and tester `pass`/`fail` verdicts.
- Bind the accepted-defect exception to Rex's recorded judge diagnosis. A `stop` ends its round; reduced shipped scope requires a separate operator-authorized plan.

### Removed

- Remove `herdr-teamlead`, `herdr-standup`, the Rex-to-Herdr adapter, Herdr session status and supervision hooks, trigger configuration and the Herdr-only trigger eval. Consumers lose Herdr dispatch, standup, saved-state commands and their report protocol; use `rex-teamlead` for team rounds, standup and saved attention. Existing consumer Herdr state is left untouched and is not imported into Rex.
- Remove Herdr environment and Python configuration, hook registrations and bootstrap/review-package policy exceptions. Only standalone work and Rex team rounds remain (ADR 0045).

## 1.25.0 — 2026-12-07

### Added

- **Code comment hygiene rule**: explanatory comments an agent writes or edits must carry information absent from the code. The rule preserves intent and constraints, removes decorative and redundant narration, requires specific TODO tasks, limits notes to two lines, and keeps cleanup from changing code or tool directives. Contract documentation and legal notices may retain the text they need beyond two lines; this preserves script headers, docstrings, and comments required by other rules. TODOs may cite their tracking issues; fix history, version history, and reasoning chains stay excluded. Adapted from the comment-hygiene ideas in [miqdadbadjuber/anti-slop](https://github.com/miqdadbadjuber/anti-slop) (MIT), with original wording and the repository's rule format. Registered in the plugin manifest, README rules table, and maintainer imports.

## 1.24.1 — 2026-12-07

### Fixed

- **Changelog and timestamp checks reject lookalike inputs**. `scripts/check-changelog-fragment.sh` accepts `CHANGELOG.md` and `changelog.d/README.md` only when the tree entry is a regular file (mode `100644` or `100755`). A directory, a symlink (mode `120000`), or any other mode is refused. The lookup is anchored at the repository root, so a deletion is still caught when the script runs from a subdirectory. The strict `T` separator applies only to new `--now` and operator `at` input in supervision and preflight. `teamlead.chronology.timestamp` is the tested public strict reader and has no production caller. `teamlead.chronology.parse_iso8601` accepts that input only when `T` follows one of `YYYY-MM-DD`, `YYYYMMDD`, `YYYY-Www-D`, `YYYYWwwD`, `YYYY-Www`, or `YYYYWww`. `2026-10-14x12:00:00+00:00`, a space separator, `2026-10-14t12:00:00Z`, `2026-10-14-120000-0400`, `20261014W120000-0400`, and `202610141120000-0400` are refused on that new input. A missing `T` names that requirement and the example `2026-10-14T12:00:00Z`. A timestamp with no timezone keeps the timezone refusal. `2026-10-14T12:00:00+00:00`, the `Z` form, `2026-10-14T12:00:00.5-04:00`, `20261014T120000Z`, `2026W423T120000Z`, `2026-W42T12:00:00Z`, and `2026W42T120000Z` stay valid. Every other timestamp read keeps `datetime.fromisoformat`, including a stored value in any module and a newly submitted acknowledgement `recheck_at`. The acknowledgement `at` stays strict. A memory lesson's `last_verified_at` and `expires_at` stored with a space separator still load and view. A stored ledger assignment, a stored specialist assessment, and a stored supervision record do too.

## 1.24.0 — 2026-12-06

### Changed

- rex-teamlead: `suggest` keeps a seated role on its held kind whatever `--avoid` says, adds a `note` naming `down` as the way to change it, and keeps `candidates` least used first (ADR 0044, which supersedes ADR 0043).
- rex-teamlead: the judge spawn passes `--model`, and `no_agent` tells the lead to report the missing kinds and their install commands to the operator, never to install one.

### Fixed

- rex-teamlead: step numbering in the exhaustion and adviser sequences, and repo-relative `SKILL.md` paths in them.

## 1.23.0 — 2026-12-06

### Changed

- rex-teamlead: the developer, reviewer and tester spawn steps and the adviser and judge sequences run `suggest` before `spawn` and route `no_agent`; the reviewer and tester spawns pass `--model` and `--effort`.
- rex-teamlead: `suggest` returns a seated role's held kind as `pick` (`seated: true`), so the repeated spawn step after `not_ready` still reconnects (ADR 0043).

### Fixed

- rex-teamlead: `suggest` counts the queried role's own seat, so a rerun after the role is seated no longer reports its kind as unused (ADR 0043).

## 1.22.0 — 2026-12-06

### Added

- **`team suggest` ranks agent kinds so unused kinds take seats first**. For a role it lists the installed kinds that role admits, least used among the seats held now first, rotating equal ones by task and role, never the developer's kind for a read-only role and never `pi`; `--writer` ranks a developer role not named `dev`; `--avoid <agent>` skips an agent that is out of quota. `SKILL.md` Step 1 now tells the lead to take every `--agent` from it and to vary model and effort per role. Rounds were landing on Claude with codex in every other seat and the other kinds unused. [ADR 0043](docs/adr/0043-rex-suggests-agent-kinds.md). Proven by `SuggestTest`.

## 1.21.1 — 2026-12-06

### Fixed

- **bounded-run waits for the group after SIGKILL**. `stop_group` returned as soon as the leader was reaped, so a member whose parent had already died could still be exiting when the runner returned 124. It now polls `group_alive` for `KILL_WAIT_POLLS` polls and warns on stderr if members remain. Proven by a bounded-run test against a fake `ps` that fails with the wait removed.
- **Test liveness reads ps state, not `kill -0`**. On Darwin 27 `kill -0` succeeds on an unreaped zombie, so the `stopped` helper in `test_bounded_run.sh` and the hung-ssh checks in `test_check_git_sync.sh` could count a stopped process as alive. Both now use a `pid_alive` helper that treats state `Z` or an absent process as stopped. Closes #64.

## 1.21.0 — 2026-12-06

### Added

- **Static launch-readiness gate for web repos**. `onboard-repo/scaffold.sh --web` also scaffolds `.github/workflows/launch-readiness.yml` and `.github/launch-readiness/check.sh`, which scan the built site on each pull request: missing `lang`, viewport or title and a shipped `debugger` fail; description, canonical, Open Graph, favicon, `robots.txt`, `sitemap.xml`, `404.html` and `console.log` warn; a scan that finds no HTML document exits 2 and never passes. Native checks replace the preflight.sh dependency evaluated in #135 ([ADR 0042](docs/adr/0042-native-launch-readiness-checks.md)). Proven by `test_launch_readiness.sh` (accept and reject through the CLI) and two `--web` cases in `test_scaffold.sh`. Closes #135.

## 1.20.1 — 2026-12-06

### Fixed

- **Rex adviser spawn refuses a legacy writer**. A schema-12 record could hold a writer with a branch under the role `design` or `architect`; `spawn` reconnected to it as the read-only adviser. It now exits 1 `role_taken` and names `down --role`, so no persisted field is reinterpreted. Proven by a regression test that fails with the check reverted. Closes #149.

## 1.20.0 — 2026-12-06

### Added

- **Rex designer and architect roles**. Both are read-only advisers seated before development (a spec report the developer brief cites) and after it (a verdict at the Step 15 gate). The designer judges web accessibility, responsive layout and states, and Apple Human Interface Guidelines for iOS. The architect judges integration contracts, ADRs, documentation and security, and `spawn` refuses one without `--model` or below the `high` effort floor. New templates `brief-designer.md` and `brief-architect.md`, the reference `references/advisory-roles.md` and [ADR 0041](docs/adr/0041-rex-designer-and-architect-roles.md). Proven by `AdvisoryRoleTest`, which fails with the spawn guards reverted.

## 1.19.4 — 2026-12-06

### Fixed

- A Rex standup test pins the confirmation waits to their shares of `--timeout` (a quarter of what is left, then nothing once it is spent) by recording the budget handed to the real `Rex.wait_status`.

## 1.19.3 — 2026-12-05

### Fixed

- The Rex pi replaced-worker race test seats the replacing worker through a `FakeRex` `on_capture` hook, so the real `_confirm_model` runs and no code under test is patched.

## 1.19.2 — 2026-12-05

### Fixed

- The Rex standup short-timeout test runs the real `Rex.wait_status` under an injected Rex clock instead of wall-clock time. The floor on confirmation waits and a distinct label for a spent budget were considered and dropped: a floor runs confirmations past `--timeout` and starves the retries, and a new label hides the open `delivery_unconfirmed` obligation from the lead's `unconfirmed` handling.

## 1.19.1 — 2026-12-05

### Fixed

- **`standup --ask` now confirms the question reached a copilot worker**. Copilot can drop the first Enter while it loads startup state, so the question could sit unsubmitted and the row read `no_answer` with no obligation opened. The question now presses Enter again until the worker's status moves, up to `SUBMIT_RETRIES` and never past the `--timeout` budget the whole round shares; a worker that never reacts is `unconfirmed` and opens a `delivery_unconfirmed` obligation (#139)

## 1.19.0 — 2026-12-05

### Added

- `rex-team.sh spawn --agent agy` seats the Antigravity CLI as a developer or an independent reviewer; `--model` and `--effort` are optional. Allow-all is `--dangerously-skip-permissions`; `--safe` drops it. Its folder-trust dialog surfaces as `not_ready` and is answered once in the worker's tab (#100, ADR 0040)
- The task record moves to `schema_version` 12, which admits the worker agent `agy`; older records migrate unchanged

## 1.18.0 — 2026-12-04

### Added

- `rex-team.sh spawn --agent copilot` seats the GitHub Copilot CLI as a developer or an independent reviewer; `--model` and `--effort` (as `--reasoning-effort`) are optional. Allow-all sets `COPILOT_ALLOW_ALL=true` (which also trusts the worktree) with `--allow-all-tools --allow-all-paths --no-ask-user`; `--safe` drops them (#101, ADR 0039)
- `assign` to a copilot worker presses Enter again until its status moves, because copilot can drop the first Enter while it loads startup state; a worker that never reacts is `delivery_unconfirmed`
- The task record moves to `schema_version` 11, which admits the worker agent `copilot`; older records migrate unchanged

## 1.17.0 — 2026-12-04

### Added

- `rex-team.sh spawn --agent pi --model <provider>/<id>` seats a pi developer; `--effort` is its thinking level. Pi is developer-only: a read-only role is exit 2. Pi without `--model` is exit 2 (#93, ADR 0038); a malformed `--model` is exit 2
- `spawn` for pi captures the tab's footer and exits 1 `model_mismatch` unless it names the requested model, so a fallback to pi's default model is refused; it then closes the tab and removes the worker and the worktree it created, so a retry is a fresh spawn; the first `assign` to a pi worker repeats the check
- The task record moves to `schema_version` 10, which admits the worker agent `pi`; older records migrate unchanged

## 1.16.0 — 2026-12-04

### Added

- `rex-team.sh spawn` starts each worker in its agent's allow-all mode (`--permission-mode bypassPermissions` for claude, `--dangerously-bypass-approvals-and-sandbox` for codex, `--always-approve` for grok), so a round no longer stalls on permission prompts; `--safe` keeps the prompts, and a worker's `allow_all` field records the choice (#92, ADR 0037)
- `spawn --safe` on a live allow-all worker exits 1 `tier_mismatch`
- The task record moves to `schema_version` 9: each worker carries a required boolean `allow_all`; older records migrate it to `false`
- Codex allow-all also disables codex's sandbox, which ADR 0037 records as a consequence

## 1.15.6 — 2026-11-30

### Fixed

- **`spawn --ref` on a kept writer worktree no longer reports a commit the worktree is not at.** An adopted writer worktree reports its real `HEAD`. A `--ref` ahead of it fast-forwards a clean tree; a dirty tree, or a `--ref` that is not ahead of the kept work (the branch counts even when its worktree was removed), is refused with `worktree_conflict` and nothing is moved.
- **A fresh worker's first `assign` waits for its startup `working` blip to settle.** Codex reports `idle`, then briefly `working`, at startup, so the first `assign` could fail with `worker_busy`. A worker with no earlier dispatch now gets `ASSIGN_SETTLE_SEC` to return to a ready prompt; a worker that already has a dispatch is still refused at once.

Closes #89.

## 1.15.5 — 2026-11-30

### Fixed

- **Keep Rex stderr out of Rex team error messages.** `Rex.run` no longer echoes the first 300 characters of the `rex` binary's stderr into `RexError`; the message names the command and exit code with fixed recovery guidance, the same fix #97 applied to git stderr. The now-unused `quiet_payload` flag is removed. Closes #96.

## 1.15.4 — 2026-11-29

### Fixed

- **`rex-teamlead` schema doc states when `warnings` appear**. The marker section said every warning rides in the JSON result; only a successful command carries them. The launcher passes on only the error envelope after a failure, so a command that fails after warning loses its warnings. Closes #130.

## 1.15.3 — 2026-11-29

### Fixed

- **`rex-teamlead` marker release locks another task before reading it**. `down` read another task's record, classified its version, and tried that task's lock only to migrate an older one, so a busy lock left a read record unmigrated. It now tries the lock first (never waits for it), holds it through the read, validation and migration, and keeps the marker with a warning that the record was not read when the lock is busy. See [ADR 0036](docs/adr/0036-rex-marker-release-locks-before-reading.md), which supersedes ADR 0035. The launcher drops stderr when a command succeeds, so every warning also rides in the JSON result as `warnings` (present only when non-empty), and Step 22 tells the lead to relay it. Closes #128.

## 1.15.2 — 2026-11-29

### Fixed

- **`rex-teamlead` marker release migrates the older records it reads**. `down` read other tasks' records of an older schema without migrating them, against the owner-migrates policy. It now loads a record of any older version through the owner's migration before deciding, with the other task's lock only tried (`Store.locked(wait=False)`): a busy lock keeps the marker with a warning and leaves the record alone, which keeps two concurrent `down` calls from deadlocking. See [ADR 0035](docs/adr/0035-rex-marker-release-migrates-by-try-lock.md), which supersedes ADR 0031. Closes #120.

## 1.15.1 — 2026-11-29

### Fixed

- **`rex-teamlead` follow-ups from #120, #122 and #125**. The lead-marker warnings now say what to do (check permissions or restore or remove an unreadable or malformed record, update coding-policy for a newer schema, check `rex whoami` when Rex cannot confirm workers). The standup budget arithmetic is `budget_left` and is tested directly, and the standup tests no longer replace `Rex.wait_status`; the silent-worker test drives the real wait. SKILL.md Step 21 keeps its directive without the rationale, the `standup --ask` obligation bullet is split in two, and the `standup` row points at `ASK_TIMEOUT_SEC` and `ASK_TIMEOUT_MAX_SEC` instead of restating the bounds. The owner-migration half of #120 stays open. Closes #122 and #125.

## 1.15.0 — 2026-11-29

### Added

- **`rex-teamlead standup --ask`**. Sends each ready worker the four-line question (DONE, PLAN, BLOCKED, REPORT), reads its nonce-bound answer file, and fills every other worker from the record; each row reports `ask` (`answered`, `no_answer`, `unparseable`, `refused`, `unconfirmed`, `rex_failed`, `blocked`, `error` or `not_asked`) and the worker's state as observed after the wait. A busy worker is never interrupted. The command records no dispatch; it opens an obligation only for a paste it cannot confirm or a question that ends the turn blocked or in error, and its waits share one `--timeout` budget. No schema change. See [ADR 0034](docs/adr/0034-rex-standup-question-round.md), the last piece of the Herdr standup left out by ADR 0028.

## 1.14.0 — 2026-11-29

### Added

- **`rex-teamlead` transition coverage (blocking)**. `down` refuses with `retro_required`, closing nothing, when a named worker has an assignment and no intact retrospective was saved at or after its latest assignment. One retrospective covers a batch; a worker with no assignment is exempt; a missing, changed or foreign-format retrospective does not count. The skill runs Step 21 before every `down` of an assigned worker. No schema change. See [ADR 0033](docs/adr/0033-rex-transition-coverage.md), the blocking half of Herdr's retrospective contract that ADR 0032 left advisory.

## 1.13.0 — 2026-11-29

### Added

- **`rex-teamlead` retrospective cadence (advisory)**. `status` and `standup` report `retro: {due, reason, last_at}`: due when any worker has an assignment and the latest retrospective is 24 hours old or older, or none exists; a team with no assignment is not due. The standup table ends with a `retrospective:` line, and the skill tells the lead to run Step 21 when it is due. Nothing is scheduled and no command refuses. No schema change. See [ADR 0032](docs/adr/0032-rex-retrospective-cadence.md), the cadence half of Herdr's retrospective contract that ADR 0028 left out.

## 1.12.5 — 2026-11-29

### Fixed

- **Releasing the lead marker validates other rounds and asks Rex**. `down` kept or removed the marker from a partial check of other task records and trusted their stored workers. It now validates every other record with the shared record validator (without migrating it), keeps the marker for a malformed record, one that names another task than its file, or one of a version it does not read, and keeps it for a record bound to this terminal only when Rex confirms one of its worker blocks is live; Rex unable to answer keeps it with a warning. The marker warnings go to the stream `main` hands the team, and the tests assert them. See [ADR 0031](docs/adr/0031-rex-marker-release-reads-live-state.md), which supersedes ADR 0030's marker lifecycle. Closes #118.

## 1.12.4 — 2026-11-29

### Fixed

- **The Rex lead marker is written only after `up` succeeds and removed when the round closes**. `up` wrote `leads/<session id>` before it had loaded or validated the task, so a failed `up` still marked the terminal, and a marker that could not be written failed `up`. The marker is now written after success, an unwritable one is a warning, `down` that leaves a task with no workers removes it unless another round the terminal leads still has workers, is of a version this plugin does not read, or cannot be read, and `spawn` writes it again. The skill's `up` and `down` rows name the marker, and the shell test's header no longer carries a stray line. An unreadable Stop input still allows the stop with a warning, with the reason recorded. See [ADR 0030](docs/adr/0030-rex-lead-marker-lifecycle.md), which supersedes the marker lifecycle of ADR 0029. Closes #116.

## 1.12.3 — 2026-11-29

### Fixed

- **The Rex Stop gate holds a lead once when it cannot run, and never a worker**. A missing or failing `python3` made `hooks/rex-team-stop.sh` allow the stop silently; it now holds a lead once with a structured block, and every failure-path hold (the wrapper's and the gate's own) requires the marker `team up` leaves in a lead's terminal (`leads/<session id>`, a versioned one-line file), because `REX_SESSION` alone marks nothing; a terminal with `REX_TEAM_ROLE` (a Rex worker) is never held. The gate's docstring now matches its behavior, its shell test has an entry-point guard and needs no interpreter of its own, and its failure test drives a real bad input instead of replacing the evaluator. See [ADR 0029](docs/adr/0029-rex-stop-gate-failure-handling.md), which supersedes the wrapper clause of ADR 0027. Closes #111.

## 1.12.2 — 2026-11-29

### Fixed

- **`rex-teamlead` writers in separate processes no longer lose each other's entries**. The task store saved through one shared temporary file and `authority`, `check`, `package`, `verdict`, attention, `resolve`, `stow` and `retro` read, changed and saved with no lock. A save now uses a temporary file of its own, and every command that writes the record runs under a per-task advisory lock (`<task>.lock`, reentrant): whole-command for `up`, `assign`, `diagnose`, `down`, `resolve`, `stow` and `retro`, and a short re-read-and-save section for `check`, `spawn` and the ledger and attention notes, so slow work never holds it. A read that migrates an older record does so under the lock on a fresh read, and `spawn` refuses a role another spawn took meanwhile. Closes #106.

## 1.12.1 — 2026-11-29

### Fixed

- **A `diagnose` ruling resolves the `fix_exhausted` obligation it answers**. The obligation stayed open after a `continue` or `restructure` ruling and, because obligations deduplicate by kind and role, kept a later exhaustion from opening a new one. `diagnose` now resolves the writer's open `fix_exhausted` obligation in the same save and a later exhaustion opens a fresh one; Step 2 reads accordingly. Closes #108.

## 1.12.0 — 2026-11-29

### Added

- **`rex-teamlead` retrospectives and standup**. `team retro` saves an immutable retrospective (a digest computed from the task record, then the lead's conclusions) with its hash and what it counted; `team retros` lists them and shows one after checking its hash; `team standup` prints each worker's live state, assignments, fix rounds, check and open obligations as a fixed-width table. The skill gains Step 21 (before the workers close, so the digest still counts them) and every later step moves by one. The task record is `schema_version` 8 (additive, owner-migrated). See [ADR 0028](docs/adr/0028-rex-retrospectives-and-standup.md), slice 9 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Fixed

- **The Rex Stop gate reads every record version from 7 to the current one**. It accepted only version 7, which a schema bump would have silenced.

## 1.11.0 — 2026-11-29

### Added

- **`rex-team-stop` Stop hook for the Rex lead**. `team up` binds a round to the lead's terminal (`lead_session`, the task record is `schema_version` 7, additive and owner-migrated), and `hooks/rex-team-stop.sh` blocks that lead's stop once per handoff chain while a worker's latest assignment has no delivered report or an obligation is open; a stowed handoff note newer than all of them releases it. It reads task records only and allows the stop on any failure. Wired for Claude Code and Codex. See [ADR 0027](docs/adr/0027-rex-supervision-stop-gate.md), slice 8 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

## 1.10.0 — 2026-11-29

### Added

- **`rex-teamlead` judge effort floor and launch proof**. A `judge` role spawns only with an `--effort` at or above `high` on its agent's scale (a missing, lower or unknown level exits 2 before anything starts), and every spawn returns `launch`, the agent's argv with the model and effort flags it was started with (a reconnect to a worker at another tier answers `tier_mismatch`). Rex measures no usage window and ranks no seat by headroom. No schema change. See [ADR 0026](docs/adr/0026-rex-round-tiers.md), slice 7 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

## 1.9.0 — 2026-11-29

### Added

- **`rex-teamlead` attention and working memory**. `wait`, `assign` and `diagnose` open an obligation when a worker is blocked, errored or stalled, an allowance is spent, a delivery is unconfirmed or the judge rules `stop`; `team attention` lists the open ones and `team resolve` closes one with the lead's words. `team stow` keeps a handoff note with its hash and `team resume` returns it as a hint, refusing a changed note. Step 2 has a reused session read both first. The task record is `schema_version` 6 (additive, owner-migrated). See [ADR 0025](docs/adr/0025-rex-attention-and-working-memory.md), slice 6 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

## 1.8.0 — 2026-11-29

### Added

- **`rex-teamlead` task ledger**. `authority`, `check`, `package` and `verdict` record what they answered in the task record's `ledger`, once per distinct fact and never on a refusal; `team ledger` prints the entries with each diagnosis, and the release step puts them in the pull request body. The task record is `schema_version` 5 (additive, owner-migrated). See [ADR 0024](docs/adr/0024-rex-task-ledger.md), slice 5 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

## 1.7.0 — 2026-11-29

### Added

- **`rex-teamlead` judge seat and specialist roles**. `team diagnose` records a judge's ruling on an exhausted fix loop: `continue` or `restructure` adds a bounded number of fix rounds, `stop` ends implementation (`fix_stopped`). The ruling cites the investigator's assessment, descends a ladder that never runs backwards, repeats a rung once with `progress:`, and a task takes five diagnoses. Roles `judge`, `spec-investigator` and `spec-<topic>` are read-only workers; the skill gains Step 20, `references/exhaustion.md` and briefs for the judge and specialists. The task record is `schema_version` 4 (additive, owner-migrated). See [ADR 0023](docs/adr/0023-rex-judge-seat.md), slice 4 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Changed

- **`fix_exhausted` is no longer final**. Step 6 routes it to Step 20; every later step moves by one.

## 1.6.0 — 2026-11-29

### Added

- **`rex-teamlead` authority check**. `team authority --task` reports whether the operator owns the repository (their namespace, or an organization they administer; write permission never decides) from the `origin` push URL and `gh`; a missing remote, a missing or logged-out `gh` and an unanswered API are errors, never a verdict. The skill gains Step 3, which proceeds on `authorized: true`, or on `authorized: false` only with a permission source `rules/external-repo-contributions.md` recognizes, and stops on every error. Every later step moves by one. See [ADR 0022](docs/adr/0022-rex-authority-check.md), slice 3 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

## 1.5.0 — 2026-11-28

### Added

- **`rex-teamlead` stall classification and fix allowance**. `wait` reports a `stall` (`partial_work`, `committed`, `diverged`, `no_work` or `unknown_base`) from the stopped worker's checkout against the dispatch's recorded `head`; `assign --fix` refuses a writer's fix round past `FIX_ALLOWANCE` with `fix_exhausted`; `status` shows `fix_rounds`. The task record is `schema_version` 3 (additive, migrated by the owner). See [ADR 0021](docs/adr/0021-rex-stall-classification-and-fix-allowance.md), slice 2 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).

### Changed

- **The fix-loop cap is five rounds, enforced by `assign`**. The skill said three in prose; Step 13 now stops on `fix_exhausted`.

## 1.4.0 — 2026-11-28

### Added

- **`rex-teamlead` tester role and review package**. A role named `test` or `test-<n>` is a read-only tester whose report carries `verdict: pass` or `verdict: fail`; `team package` writes the immutable base-to-candidate package the tester reads. The skill gains Steps 14–18 and `templates/brief-tester.md`. See [ADR 0020](docs/adr/0020-rex-tester-role-and-review-package.md), slice 1 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md). Proven by new tests in `skills/rex-teamlead/tests/test_team.py` that fail with the `team.py` change reverted.

## 1.3.3 — 2026-11-23

### Fixed

- **Keep Git stderr out of Rex team error messages.** All three `git_failed` paths now identify the failed command and repository path with fixed recovery guidance, preventing credentials printed by clean filters or Git configuration errors from reaching the JSON envelope. Regression tests cover the shared Git helper, sparse-checkout detection and a real failing clean filter, and fail when raw stderr is restored.

## 1.3.2 — 2026-11-23

### Fixed

- **Stop Rex checks for an operator decision after repeated failures or unsupported checkouts.** Step 8 now names the stop and the continuation for a correction, rerun, or ended round. Both unsupported-checkout diagnostics direct the lead to the operator instead of suggesting a manual bypass.
- **Clean up interrupted check commands.** The check wait always kills its process group in `finally`; scoped SIGTERM and SIGHUP handlers let that cleanup run, alongside SIGINT. CLI regression tests interrupt a live command and its background child and assert both are dead. The command table and error-code list now name exit-1 `check_interrupted`, including interruptions during a run, alongside Step 8's routing. SIGKILL remains uncatchable; Linux-only `PR_SET_PDEATHSIG` was omitted to keep this fix portable and avoid adding a separate process-supervision mechanism. Processes that leave the group with `setsid` retain the existing limitation.
- **Keep validation reliable with small pipe buffers.** Feed Rex fixture events concurrently and handle short writes; macOS can shrink pipe buffers below the size of one event. The existing outcome-label test stalled on a 512-byte pipe before this change and passes with it. Standup prompt assertions now read here-strings so an early `grep -q` exit cannot make the producer fail with SIGPIPE under `pipefail`.

## 1.3.1 — 2026-11-23

### Fixed

- **Remove a noise intensifier from README onboarding**. Drop "fully" without changing the onboarding requirements, following the context-artifacts writing style. A README scan found no other listed noise intensifiers.

## 1.3.0 — 2026-11-09

### Added

- **`rex-team.sh check`: the lead runs the checks itself** (ADR 0017). A worker's `done` proves it stopped, never that its work is right; following andrebrov/agent-factory-lab experiment 10's validity rules ("never on another agent's word"), the lead now runs commands it chose, one `--run` each, in the developer's worktree after the `candidate` gate. Nothing is read from the worker's report. The command refuses with `check_mismatch` unless the writer's branch tip and the worktree `HEAD` are the candidate, and with `check_dirty` when the worktree has uncommitted or untracked changes, before running anything. Both clean-tree reads compare content, not `git status`: the candidate's tree is read into a temporary index in the checkout's own git directory, which git never lists as worktree content whatever `TMPDIR` says, and the working tree is staged into it with `git add -A`, so every tracked and untracked, non-ignored file is hashed through the repository's clean filters and `core.autocrlf`, then diffed against `HEAD`. The real index, its cached stat data and its assume-unchanged and skip-worktree flags are never read or written, so neither a same-size rewrite with its mtime restored in the same ctime second, nor a dangling symlink or other change under skip-worktree, nor a hiding `status.showUntrackedFiles` or `core.fsmonitor` setting records a false `pass`, and clean content under those flags is accepted. `core.fileMode=true` is forced so an executable-bit change shows. An untracked nested repository, such as one a run `git init`s or clones, is a change named by its path. Paths ignored through `.gitignore`, `info/exclude` or `core.excludesFile` are exempt, so build output in them is not a change. Submodules and sparse checkouts are unsupported: a candidate whose tree holds a gitlink, or a sparse checkout, is refused with `check_unsupported` before any run, and the lead takes it to the operator instead of the developer. Hashing costs one `git add -A` per read, one before the runs plus one after each run: on this repository's 390 files, one read took about 0.09 s and `check --run true` about 0.22 s. Each command runs with `bash -c` in its own session, with no stdin and a per-command timeout (default 1800 s) that kills its whole process group. Its stdout and stderr go to `/dev/null`: `check` keeps no command output, so nothing a command prints, a secret included, is persisted, and there is no log to redact. `check` classifies by exit status and process state only and never reads test results. Exit 0 is `pass` and any non-zero exit is `fail` with reason `exit <n>`, 2, 101, 126 and 127 included, since a command that launched and exited 126 or 127 is a failure (`rules/verify-before-done.md`). Once the command's leader exits, its process group is sent `SIGKILL`: what the command left running in that group is killed, not reported, and a process that left the group with `setsid` survives. A refused kill is retried for up to 1 s, since macOS refuses a group of only zombies until they are reaped; a refusal that persists makes the run `invalid`, and a timed-out command that still cannot be killed is reported as possibly still running. A timeout, a signal, `bash` failing to start, or a run that moved `HEAD` or left the tree dirty is `invalid`, and a run that changed the worktree stops the remaining runs, which are reported as not run. The overall verdict is `invalid` over `fail` over `pass`, and the command exits 0 whenever its runs were classified. The latest check is recorded on the worker and shown by `status`, and the tab reads `· #<n> checks pass|fail|invalid`. Covered in `skills/rex-teamlead/tests/test_team.py` with real `git` and real `bash -c` commands: pass, fail, exit 2, 101, 126 and 127 as `fail`, `bash` failing to start, a signal, a timeout, a command that leaves a background process (killed) and one that waits for its own, a kill refused until the group's exited leader is reaped, a command that commits, a command that leaves a file, each refusal in both directions, and the recorded state, plus one run through `python -m rexlead`.

### Changed

- **`skills/rex-teamlead` gates the reviewer on the lead's check.** Step 1 picks the repository's own check entry points, the test, lint and diagnostics commands its CI workflow, `CLAUDE.md` or `AGENTS.md` names, and the lead passes each to `--run` verbatim, never composing, wrapping or rewriting one. A test command's own guarantees, such as failing when it runs zero tests, belong to that repository's test entry point under its `testing-standards`. New Step 8 runs `check` with those commands: `pass` spawns the reviewer, `fail` sends the developer one correction brief naming each failed command and its exit status, which the developer reruns in its own worktree to see the output, and `invalid` goes to the operator and never enters the fix loop as a code defect. The later steps are renumbered. The reviewer brief names the passed checks, and the reviewer need not rerun the full suite. The Step 6 routing list and the Step 13 blocking-findings bullet are split into atomic bullets, folding in PR #84's last advisories.
- **The reviewer's verdict binds the Rex round; the operator alone approves a downgrade.** Step 13 routes on the reviewer's `verdict:` instead of the lead's own classification of the findings. `approve` proceeds to the release and `changes-requested` runs the fix loop. An `approve` that lists a `blocking` finding routes as `changes-requested`, and a `changes-requested` that lists none routes as `approve`. The reviewer's classification of each finding binds too: the lead never reclassifies on its own, and a `blocking` finding it disagrees with is reclassified as advisory only on the operator's explicit approval, recorded in the PR body at release; without approval it stays blocking. `rules/review-severity.md` Two Tiers states this for every Rex team round, so the skill and the policy reviewer read the same rule; ADR 0018 records the decision.
- **The Rex team state record is `schema_version` 2.** It adds the optional worker `check` (`candidate`, `verdict`, `checked_at`). The owner upgrades a version-1 record on read and rewrites it; `skills/rex-teamlead/state-schema.md` documents the version handling.

## 1.2.2 — 2026-11-08

### Security

- **The onboard-repo credential-leak guard scans decoded review output**. It grepped the raw JSON bytes, but `post-review.sh` posts decoded string values, so a credential written with JSON escapes (`sk-...`) passed the scan and would have been published. The guard now also scans every decoded string value and object key, and fails closed (exit 2) when the output is not JSON. Found by the scaffolded reviewer on gAmUssA/reels-producer-skill#69; the new escaped-value, escaped-key and unparseable cases fail on the previous template. Consumers refresh with `scaffold.sh --override`.

## 1.2.1 — 2026-11-08

### Fixed

- **`onboard-repo` templates fail closed when no verdict exists**. `assert-no-secret-leak.sh` returned 0 (clean) when the auth file or the review output was missing, and `post-review.sh` accepted any valid JSON, so `{}` became zero findings and an APPROVE with no review behind it. The guard now exits 2 on a missing input, and `post-review.sh` refuses a result whose `summary` lacks the schema's `Policy loaded: N rule files from <dir>` indicator (N >= 1) or whose `findings` is not an array of objects, posting nothing. Only a well-formed advisory finding (every field typed, `line` an integer >= 1) is non-gating; a malformed one counts as blocking, and one predicate drives both the count and the rendered sections so every finding is listed under its real tier. The template tests no longer read the machine-local `/nope` path. Raised by the scaffolded reviewer on gAmUssA/reels-producer-skill#69 (#85); the new reject cases fail on the old templates and pass on the new. Consumers refresh with `scaffold.sh --override`.

## 1.2.0 — 2026-11-08

### Added

- **`skills/rex-teamlead`, a Rex-native team round** (ADR 0016). A lead opens one Rex session per task with `rex-team.sh up`. It then spawns each worker as an interactive Claude Code, Codex or Grok tab in its own worktree under `~/.worktrees/`, marked with `REX_TEAM_TASK` and `REX_TEAM_ROLE`, dispatches a brief with `assign`, and blocks on `wait`, which returns within 300 seconds by default so it ends as `state: timeout` before an agent lead's shell tool would kill it. A dispatch is delivered when the worker's own OSC 7501 program status reaches `done` after the dispatch, read from Rex's `program_status_changed` events, and the report file's first line is that dispatch's nonce. No pane text is read, no screen state is guessed and no `REPORT:` line is parsed. The skill covers a developer, an independent reviewer of a different agent kind (`spawn` refuses a reviewer of the developer's kind as `not_independent`) on a read-only checkout of the exact candidate, and a bounded fix loop before the release skill. Two tested gates hold the commit identity: `candidate` refuses a reported SHA that is not the developer branch's tip, and `verdict` refuses a review that does not name exactly that candidate or carries no single verdict, a review whose read-only checkout, read live from git, is no longer detached at the candidate, and a candidate the developer's branch has since moved past, so the release ships the reviewed commit. The lead routes the round on its own blocking/advisory classification of the findings, never on the `verdict:` word alone. A live round on Rex 0.1.0 (1853) on 2026-11-07 had a Claude Code developer commit and a Codex reviewer approve that commit, each delivered on its own `done` event with the matching nonce. Every Rex object is named from the task and role so a session reads at a glance on any Rex client, the mobile apps included: the session `team-<task>`, its shell tab `shell · <repo>`, each worker tab `<role> · <agent>`, then `· #<n>` once dispatched and `· #<n> delivered`, `no report`, `blocked: <kind>` or `error` after `wait`, and each pane `<task>-<role>`. Rex draws the live working and blocked state on those tabs itself. An agent that errors at startup is reported as `agent_failed` instead of timing out as `not_ready`. Every command can be repeated or resumed: a repeated `spawn` reconnects to a live worker, a failed launch rolls its worktree and branch back, `up` after a Rex restart keeps the task's base and workers, and `down` forgets a worker whose tab was already closed, removing a reviewer checkout only while git still shows it detached at the reviewed commit and keeping the developer's worktree for the release. The design borrows from jbaruch/software-factory: scripts own transitions, one state store, explicit Rex ids. It stays on interactive workers and Tessl packaging, with no hosted routing service. Covered by `skills/rex-teamlead/tests/test_team.py`: a fake `rex` at the process boundary, a real event pipe and real `git`. The launcher is covered by `tests/test_rex_team_launcher.sh`.

### Changed

- **`rules/agent-team-operation.md` names a Rex team round.** Workers carry `REX_TEAM_TASK`, and `REX_SESSION` alone never marks a round, since Rex sets it in every terminal. A Rex worker's report starts with the brief's `task-nonce:` line instead of ending its chat with `REPORT:`. A Rex lead's contract is the `rex-teamlead` skill. `rules/sync-before-work.md` now says team lead and worker for the sync duties both modes share.

- **`hooks/check-git-sync.sh` and `hooks/stop-handoff-hygiene.sh` recognise a Rex team worker.** `REX_TEAM_TASK` alone marks a worker, checked before any Herdr signal: such a session neither fetches the refs it shares with the lead nor gets the lead's worktree and branch cleanup orders at Stop.

### Deprecated

- **`herdr-teamlead`, `herdr-standup`, the ADR 0015 Rex adapter (`rex-herdr.sh`, ADR 0015 now superseded by 0016) and the Herdr hooks** are frozen and slated for removal in coding-policy 2.0.0. They stay as they are until then, and the new skill shares no code with them.

## 1.1.0 — 2026-11-08

### Added

- **`skills/herdr-teamlead/rex-herdr.sh`, a Herdr-compatible adapter over Rex, as a transport preview** (ADR 0015). It implements the `agent`, `pane` and `workspace` commands the team-lead skills call, answers in Herdr's JSON envelope and error codes (`agent_not_found`, `agent_name_taken`, `pane_not_found`, `timeout`), and drives the Rex session in `REX_SESSION` through the `rex` CLI, launched with `uv run`. Agent state comes from each agent's own OSC 7501 program status, which a live probe on Rex 0.1.0 (1853) confirmed for Claude Code, Codex and Grok; OpenCode reported none. `process-info` reports the shell as the idle pane's foreground process, the agent's parent as `shell_pid`, and an interpreter-run agent (`node …/codex`) from its own executable, the shapes `launch.holds_only_shell` and `restoration._pane_state` read; `agent start` returns only once the agent reports a ready prompt. A foreground process that exits between Rex's read and `ps` makes the adapter re-read the session a bounded number of times, so a release wait sees the pane after the exit instead of failing. Rex keeps one label per block and it carries the agent's name, so `pane rename` refuses an agent's block with `pane_title_unsupported` instead of renaming the agent out of every name lookup. Every failure, usage errors and launcher setup errors included, is Herdr's stderr JSON envelope with a next step in its message; the launcher JSON-escapes every control byte and never forwards raw `uv` or interpreter stderr, a failed Rex command that carried operator text (a prompt, typed text, a label) never quotes Rex's own stderr, a diagnostic names a caller value only when it has an identifier's shape, and every envelope is redacted at the boundary. A Rex team round still needs a team mode, which this change does not add. Covered by `tests/test_rex_herdr.py` (fake `rex` at the process boundary), `tests/test_rex_herdr_core.py` (the unchanged `launch` and `restoration` functions run against the adapter) and `tests/test_rex_herdr_launcher.sh`.

### Changed

- **`TEAMLEAD_BACKEND` selects how pane text is read.** Unset or `herdr` keeps Herdr's raw `agent read`/`pane read` rows; `rex` makes `HerdrClient` and `wait-report.sh` read the adapter's `{"result":{"type":"pane_text","text"}}` and refuse anything else; any other value is refused. The adapter answers JSON for every command, so the plugin's JSON-producing script rule needs no exception.

## 1.0.0 — 2026-10-29

### Changed

- **Reviews outside every lane stay readable**. `poll-pr-reviews.sh` adds `other_reviews` (the active verdict per unclassified login, with `is_bot`; a later `COMMENTED` never clears a `CHANGES_REQUESTED`, only `APPROVED` or a dismissal does, and `reviews[]` keeps every body) and `inline_comments.other`, so Copilot and human bodies and comments still reach Step 6. Any `CHANGES_REQUESTED` there, human or bot, makes `watch-pr-reviews.sh` return `changes_requested` until resolved through review, matching `rules/ci-safety.md` Never Skip Tests; `rules/review-severity.md` drops its "Copilot never gates" bullet for that bullet.
- **Eval scenario-3 scores Claude findings by substance**. The input-validation finding is blocking and the docstring finding advisory, whatever the lane's gating flag.
- **The watcher waits only for owed verdicts**. It waits for every gating lane, and for the advisory Claude lane only when `lanes["claude-quality"].expected` is true: `review-lanes.sh` names its workflow (`CLAUDE_QUALITY_WORKFLOW`) and a check from it ran on head. A repo without the Claude reviewer never stalls, and one with it never reaches `ready` before the Claude body posts. `test_review_lanes.sh` pins the workflow name to `.github/workflows/review-claude.yml`.
- **The Claude lane's promotion points at ADR 0014** in `rules/review-severity.md`.

### Removed

- **The Copilot reviewer plumbing**. `skills/release/request-copilot-review.sh` and its test are deleted, and the release skill no longer requests Copilot after a push. The Claude code-quality lane (`.github/workflows/review-claude.yml`) replaced it; `docs/adr/0014-retire-copilot-lane.md` records the decision and supersedes `docs/adr/0010-review-lanes.md`.
- **The `copilot` review lane**. `skills/release/review-lanes.sh` drops `COPILOT_LOGINS`, `COPILOT_GATES` and the lane's config entry; a review from `copilot-pull-request-reviewer[bot]` now classifies as no lane and is never dismissed by script. `test_review_lanes.sh` and `test_dismiss_stale_reviews.sh` cover it.
- **Copilot fields in the review snapshot**. `poll-pr-reviews.sh` drops `reviews.copilot`, `lanes.copilot` and `inline_comments.copilot` with no compatibility stub, and `watch-pr-reviews.sh` drops the `review_unrequested` result. `reviews.codex.requested` stays.
- **The scaffolded `.github/copilot-instructions.md`**. `onboard-repo` no longer writes it and its template is deleted; a consumer's existing copy is neither a target nor removed, which `test_scaffold.sh` and `test_preflight.sh` cover.

## 0.19.2 — 2026-10-28

### Fixed

- **`parse_claude_usage` reads both layouts of Claude Code's `/usage` dialog**. The same build stacks the header, `N% used`, and `Resets` at a pane width of 62 columns or more, and below 62 prints `Current session · Resets 5pm (America/New_York)`, with `(America/New_York)` able to wrap onto the next line and `N% used` after the bar. The matcher required the header alone on its line and only read a `Resets` line after the percentage, so `measure` raised "No usage windows found". A narrow pane that ends the header at ` · `, or on the word `Resets`, keeps the reset text from the next line, including a wrapped `(UTC)` zone and a time phrase split across lines. A second `N% used` row under a label that already has one raises `ParseError` instead of dropping that window, and the message names the label above and the wrapped line when one was seen: a header wrapped after `Resets` had left `measure` reporting headroom 95 where the account week was 61. Credit sections (`Claude Code and Cowork credit`, `Credit`, `Usage credits`) render another `N% used` row and are not rate-limit windows, so they no longer fail the read. A header with no percentage, or a percentage above the first header, means the pane cut the dialog: the read raises and names a taller pane, instead of returning the windows that remain. A wrapped rate-limit header that follows a credit row fails the same way, instead of leaving that window out of the result.
- **A scrolled `/usage` pane no longer hides a rate-limit window.** The dialog paints `↑` and `↓` on the viewport edges. An arrow on the first or last rate-limit window's own row, or an up arrow before the first window, means a window may be off-screen. The read raises `ParseError` and names a taller pane. The section titled "What's contributing to your limits usage?" ends the rate-limit list; a down arrow on or after any other section fails the read. An arrow painted on a percentage row is not read as a missing percentage or as part of the reset text. A second section whose rate-limit label was already read raises `ParseError` and names that label, instead of overwriting the earlier window. Proven by the captured panes in `skills/herdr-teamlead/tests/test_parsers.py`, `skills/herdr-teamlead/tests/test_parsers_claude_layouts.py`, `skills/herdr-teamlead/tests/test_parsers_claude_adversarial.py`, `skills/herdr-teamlead/tests/test_parsers_claude_tester3.py`, `skills/herdr-teamlead/tests/test_parsers_claude_tester4.py`, and `skills/herdr-teamlead/tests/test_parsers_claude_tester5.py`.

## 0.19.1 — 2026-10-24

### Fixed

- **`herdr-teamlead` scopes a Claude seat's headroom to the model it runs**. Claude's `/usage` now prints a per-model weekly window (`Current week (Fable)`) beside `Current week (all models)` and `Current session`, and `headroom_pct` took the minimum across all of them. Once the Fable-only window was spent, every Claude seat read 0% headroom, an Opus 5.5 judge included, and `plan` halted every judge round with "There is no substitute judge" (#69). `measure` now counts a per-model window only for a seat whose `model_label` names that model; the account-wide windows bind every seat, and a seat with no `model_label` keeps every window. `plan` re-reads each record's stored `windows` under the model the seat runs this round, the pinned `judge.model` for the judge and the tier row's `model` otherwise. This covers both ranking and judge affordability across the pool, so a Fable sibling on the same account no longer re-imposes the Fable window on an Opus judge. The decision is recorded in `docs/adr/0013-model-scoped-usage-headroom.md`. Snapshots move to `schema_version` 4 and every agent record gains `headroom_model`, the `model_label` its headroom was scoped to. The owner's `3 → 4` migration stamps it empty and keeps the version-3 all-window minimum, which is the version-4 reading for an unknown model, so a migrated record never claims more headroom than it measured. Proven by tests in `test_parsers.py`, `test_measure.py`, `test_planner.py` and `test_state.py` built on the real 2026-10-23 snapshot, each shown failing before the fix.

## 0.19.0 — 2026-10-22

### Changed

- **The Herdr lead reads the team contract on demand.** `rules/agent-team-operation.md` no longer has the lead read all of `skills/herdr-teamlead/references/team-operation.md` before each round. The lead now reads the contract's core before Step 1, and reads every other section at the `herdr-teamlead` step that names it. Every section still binds every round. The core (Reading This Contract, Two Modes, a new Lead Seat section split out of Writers and Checkouts, Reports, Authority and Policy, User Attention, Fleet Supervision) now sits at the top of the file. No contract bullet was dropped. Each `herdr-teamlead` step lists its step reference and contract sections in a typed `text` block, which also folds in the PR #67 advisory on inline-code reference paths. The contract read before Step 1 drops from 32,589 to 3,723 bytes. See ADR 0012. Adapted from upstream jbaruch/herdr-policy 64a8082.
- **`test_skill_invocations.sh` guard 7 checks contract-section pointers.** It reads typed `text` block pointers as well as prose "`<path>` Step N" pointers. It refuses a `<path> <Section>` line with no exact `## <Section>` heading, and any other text-block line that is not a reference pointer. It is proven against fixtures in both directions and against a broken pointer in the real `SKILL.md`.

## 0.18.1 — 2026-10-22

### Fixed

- **`hooks/bounded-run.sh` holds its deadline in wall-clock time on a loaded machine**. The runner counted its deadline in polls of `sleep 0.1`, but every poll also forks `ps` and `awk`. Under load those forks outlast the sleep, so the deadline stretched with the load: a 1s deadline plus 2s grace took about 6s with ten suites running in parallel. That made `hooks/tests/test_check_git_sync.sh` flaky in a loaded parallel test run, because its ssh-deadline and nested-deadline cases ran past their 20s guard. It also failed `hooks/tests/test_bounded_run.sh` whenever its 8s sleepers finished first. The deadline now also ends once `$SECONDS` shows more than the budget elapsed, so it never fires early and fires under two seconds plus one poll late. The SIGTERM graces stay counted in polls. They stretch with the load, so a nested runner's shorter grace still ends before its outer runner escalates to SIGKILL. Capping them too failed the nested case once in 30 loaded runs. The bounded-run test's sleepers now run 60s so a stretched grace cannot outlast them. A new case 12 puts a fake `ps` that takes 2s per call on the process boundary. It fails before the fix (exit 0, a 15s command ran to completion under a 1s deadline) and passes after.

## 0.18.0 — 2026-10-22

### Changed

- **`herdr-teamlead` `SKILL.md` is now a step router; each step's detail loads only when the lead reaches it.** The lead loaded the whole 26 KB skill on every invocation, and `tessl plugin lint` warned about its size. `SKILL.md` keeps the 20 flat steps, the Step 1 mode gate and routing, and the command blocks no reference already carried; it drops to about 8.6 KB. The rest moved without changing its meaning: Steps 2–7 detail and command blocks into `references/round-setup.md`, which already carried most of them twice. Steps 8–10 moved into the new `references/round-dispatch.md`, the judge chain into `references/judge-round.md`, read only when a judge trigger fires, and Steps 18 and 20 into `references/round-completion.md`. Every bootstrap command block stays in a file the `rules/script-delegation.md` carve-out already covers, so the carve-out is unchanged. Adapted from upstream jbaruch/herdr-policy c2416d4a (#40).
- **`tests/test_skill_invocations.sh` follows the moved blocks.** It reads the carve-out's covered reference list from one array. It rejects a `$CP` bootstrap block in any other Herdr skill file, and it requires every `references/<file>.md` Step N pointer in `SKILL.md` to land on a real step heading. Both new guards are tested with a fixture they must reject and one they must accept.

## 0.17.1 — 2026-10-22

### Fixed

- **A no-work retry's own brief must name the recovered checkout, and a spent receipt no longer takes an old retry ID** (#62). `brief_identity` masks the report path, so a retry brief whose report path prefixes its checkout path could share the original brief's identity while naming a different, never-verified checkout. Both retry gates (`prepare` and the pre-reservation `recheck`) now require the retry brief's worktree field to resolve to the receipt's canonical checkout. Separately, a listed `not_sent` retry ID was checked only while its receipt was the task's open one. After another retry applied and was refused, re-applying the old ID passed, was saved, and left the ledger unreadable. The ID's own receipt is now checked whatever the latest applied dispatch is, in `recheck` and in `reserve`, before any save. Proven by two regressions in `skills/herdr-teamlead/tests/test_no_work_recovery.py` that failed on the prior code.

## 0.17.0 — 2026-10-22

### Changed

- **Recovery store version 10 adds `no_work_recoveries`**. The owner migrates a version-9 store by adding the empty collection, and refuses a version-9 store that already carries it. The schema is in `skills/herdr-teamlead/state-schema.md` Recovery records, and the decision is ADR 0011 (`docs/adr/0011-no-work-recovery.md`).

### Fixed

- **A closed no-work initial developer assignment can be retried once through `teamlead recover-no-work`**. `skills/herdr-teamlead/references/team-operation.md` Stalled Workers calls a clean, unchanged stall a `not_sent`-equivalent that may be retried, but the owner refused a second initial assignment and the only way forward spent fix 1. The new owner command takes the saved `wait-report.sh --worktree --base` JSON. It verifies the stall against the dispatch's enrolled worker, report and task base, and requires the stalled checkout to resolve to the one worktree the developer brief's worktree field names. It then rechecks live state: the pane is gone, the enrollment is resolved, the report is absent, and the checkout is clean at the base. It then writes a receipt. `plan` and `apply` admit one fresh initial assignment of the unchanged brief, with a fresh, unoccupied report path and a fresh context. A dry run of the retry runs the static checks and contacts no Herdr. `apply` repeats every live check before any input and again immediately before reservation, so a report that lands late refuses the retry, and binds the retry to the receipt in the reservation save. The receipt keeps the checkout's canonical real path, and each retry gate first requires the brief's worktree to still resolve to it. A recovered refusal move no longer counts as the outstanding move, so the retry goes to a provider that has not refused that brief. A recovered operator-authorized dispatch passes its authorization, with its provider and brief limits, to its retry, and the retry must use a fresh dispatch ID so an older `not_sent` row cannot be bound and leave the store unreadable. The original row and the correction count are unchanged, and replay grants nothing more. Proven through `teamlead.sh` with a real git checkout and a real `wait-report.sh` run in `skills/herdr-teamlead/tests/test_no_work_recovery.py`. The test failed on the prior code with `invalid choice: 'recover-no-work'` and the initial slot refused. Adapted from upstream jbaruch/coding-policy 45f98ac2 (#763).

## 0.16.1 — 2026-10-22

### Fixed

- **A new plugin's first release can capture its registry baseline.** The versions API answers a plugin with no versions with a structured `{"error":{"status":404,"title":"Not Found"}}` body and `tessl api` exits 1. `registry-version.sh` treated that as a tool failure, and `capture-registry-baseline.sh` parsed `tessl plugin info`, which answers the same case with prose and exit 1. Either way the release stopped before its first merge. `registry-version.sh` now classifies that exact body (top level holds only `error`; `error` holds only `status`/`title`/`message`; numeric 404; title `Not Found`) as never published only when `tessl` exits 1 for it, the status the CLI returns for that answer. The same body with any other status (0, 2, 126, a 137 kill) is a failure. Any other 404 shape, a 401, a 5xx, a transport failure or an unparseable body still fails.
- **`capture-registry-baseline.sh` reads the versions API and can emit `unpublished`.** It sources `registry-version.sh` instead of parsing `tessl plugin info`, and prints `{"version":"unpublished"}` for a verified never-published plugin. It never prints an empty or guessed baseline.
- **`verify-publish-landed.sh` accepts the `unpublished` baseline.** From it, conjunct 2 requires the registry to show any published version: a still-absent plugin after a successful run is exit 1 (did not land), never a vacuous pass. A baseline that is neither numeric `MAJOR.MINOR.PATCH` nor `unpublished` (a stray `null` from `jq -r`, a prerelease) is now an argument error, exit 2. `skills/release/SKILL.md` Step 7 names the sentinel.
- **`registry-version.sh` rejects malformed version entries.** It used to drop entries whose `.attributes.version` was missing or null, and it ignored the extraction's exit status. So `{"data":[{"attributes":{}}]}`, a numeric `"version":123` or a non-object entry read as never published, and capture turned that into `unpublished`. Now every `.data` entry must carry a numeric `MAJOR.MINOR.PATCH` version string, or the read exits 2. That covers an empty string, `1.2`, `v1.2.3` and a prerelease such as `1.2.3-rc1`, alone or hidden behind a valid version that sorts later. Prereleases are rejected because this plugin family never publishes them. A failed extraction also exits 2. Only an empty `.data` array or the exit-1 not-found body yields an empty result.
- **Step 7 guards every script-to-jq handoff.** `PRE=$(capture-registry-baseline.sh ... | jq -r .version)` reported jq's status, and jq accepts empty input, so a failed capture yielded an empty `PRE` with exit 0. The baseline capture and both `resolve-publish-run.sh` calls now capture the script's JSON in a guarded assignment, then parse it with a guarded `jq -e` that requires a string `.version` or a numeric `.database_id`. Never substitute an empty or guessed baseline such as `0.0.0`.
- Proven with a fake `tessl` (and `gh`) on PATH: the structured 404 is accepted, the reject cases still exit 2, and the first-publish landed check passes, fails on a still-absent plugin, and fails on a failed run. The accept cases fail on the previous scripts.
- Adapted from upstream jbaruch/coding-policy 6bc2d0f4.

## 0.16.0 — 2026-10-22

### Added

- **Review lanes classified by login plus body marker** (`skills/release/review-lanes.sh`, ADR 0010). A Claude code-quality reviewer will replace Copilot and post as `github-actions[bot]`, the same login as the Codex policy reviewer. Without lanes, a clean Claude comment would dismiss a blocking Codex `CHANGES_REQUESTED` and the watcher would read it as the Codex verdict. Poll, watch and dismiss now read each verdict per lane. The snapshot gains a `lanes` view with a `gating` flag, and `reviews.codex` / `reviews.copilot` keep their shape. Dismissal needs a later all-clear from the same lane. The Claude lane is advisory (`CLAUDE_QUALITY_GATES=false`) until ADR 0010's promotion criteria are met. Unmarked older Codex reviews classify as Codex by login. Adapted from upstream jbaruch/coding-policy ac184669 (#776).

### Changed

- **The Codex policy reviewer's body opens with a lane marker.** `skills/onboard-repo/templates/post-review.sh` prefixes `<!-- coding-policy:codex-policy-review:v1 -->`, which GitHub does not render. Consumers pick it up on the next `onboard-repo` upgrade; until then their unmarked reviews classify as Codex by login.

## 0.15.2 — 2026-10-22

### Fixed

- **A cancelled CI check with no replacement now reads `ci.status: pending`, never `success`.** `skills/release/poll-pr-reviews.sh` dropped every cancelled bucket and judged only the live ones, so one cancelled required job next to any other passing check read `success` and `skills/release/watch-pr-reviews.sh` reported `ready`. That let a merge pass the Red exit of `rules/ship-on-green.md`. Supersession is now per check name on head: a cancel is settled only by a live run of the same name, and that replacement's result (pass, fail or pending) drives the status. A replacement that never appears is bounded by the watcher's own budget (`pending_at_budget`). New `test_poll_pr_reviews.sh` cases cover an unreplaced cancel, a replacement by pass, a replacement by fail, and one replacement that cannot settle a different cancel. New `test_watch_pr_reviews.sh` cases run the real watch and poll scripts with a fake `gh` on PATH. The unreplaced-cancel cases failed on the old filter, which read `success` and `ready`. Adapted from upstream jbaruch/coding-policy 7702ec29 (#774).

## 0.15.1 — 2026-10-22

### Fixed

- **`stateful-artifacts` accepts any single owner: a skill, hook, runtime, or service**. The rule required an "owner skill", but `hooks/state-schema.md` documents throttle stamps that each belong to one hook, so our own tree could not satisfy it. Required Attributes, Migration Policy (including the operator-authored configuration exception, whose first precondition now reads "No component writes the file"), and Rename / Removal now say "owner", and the writer / reader contract names components. Every other requirement is unchanged. The policy reviewer prompt (`skills/onboard-repo/templates/prompt.md` step 5) now tells the reviewer to apply the widened owner definition and never demand an owner skill. Upstream's runtime-owned database-table bullets and its classification-approval change were not adopted: no artifact here is a runtime-owned table, and we never took the base Bounded Classification section. Adapted from upstream jbaruch/coding-policy 4e9694dd (#778).

## 0.15.0 — 2026-10-15

### Added

- **Configurable judgment pins: `top_models` in config.json.** An optional top-level `{kind: [model id, ...]}` block extends the built-in `TOP_MODELS` per kind, never replacing it. Validation is strict (known kinds, non-empty arrays of distinct model ids); an id already built in is accepted so a later built-in addition never breaks a config. The effective pins reach tier parsing, `select_tier`'s high-risk top-model switch, and the `judge` check. The block needs config schema 4; schemas 1 to 3 stay readable unchanged, and one carrying `top_models` is refused with the instruction to set `schema_version` 4 (the operator owns that bump; the Codex policy reviewer asked for an explicit version instead of a silent shape change). Decision recorded in `docs/adr/0009-configurable-top-model-pins.md`. Fixes #47, where a 0.7.10 config broke on upgrade because the frozen allowlist lagged the CLIs.

### Changed

- **`rules/stateful-artifacts.md`: operator-authored configuration exception.** Migration Policy gains a narrow exception, with seven atomic preconditions, for a file no skill writes: the owner reads every documented version and upgrades in memory only, refuses a version-gated field in an older file with the version to set, and its schema doc lists the gates. The Codex policy reviewer flagged that the config's 1-3 to 4 bump had no owner migration; the coordinator chose not to let teamlead rewrite the operator's config, so the rule names the alternative instead. herdr-teamlead's `config.json` takes it: `state-schema.md` cites it with the gate table (`tiers` 2, `capabilities` 3, `top_models` 4; `launch_args` ungated, correcting the doc that said schema 2 added it), and the `tiers` and `capabilities` refusals now name the file, the agent index and `set "schema_version" to N`.

- **Built-in pins track the current CLIs.** Codex adds `gpt-6-astra` and `gpt-6.1-sol`; Claude adds `opus-5-5` and `claude-fable-5-1` (`claude-opus-5-5` was already pinned). Superseded ids stay.
- **Codex accepts `max` and `ultra` effort.** codex-cli 0.160.0 lists `low, medium, high, xhigh, max, ultra` as `supported_reasoning_levels` for `gpt-6.1-sol`, `gpt-6-astra` and `gpt-5.6-sol` (`~/.codex/models_cache.json`); `codex exec --help` documents no effort enum. Risk escalation no longer lowers a `max` or `ultra` row to `xhigh`.
- **The judge block meets the judgment floor.** When the judge's agent is configured, its model must be a pin of that agent's kind (`top_models` included) at high effort or above; `preflight` now checks the judge before any worker contact. A judge on an unpinned model, previously accepted silently, is refused with the `top_models` fix named. A configured judge agent whose kind has no pins or effort floor is refused instead of passing silently; a judge naming an undeclared agent is still left to the planner. Test fixtures that pinned the judge to retired ids (`claude-opus-4-6`, `grok-4`) move to current pins.

### Fixed

- **`start-judge`'s config is part of its contract.** `start-judge` compares the plan against the current config, but neither `start-judge-worker.sh` nor SKILL.md Step 14 named `--config`, so a round planned on a non-default config was compared against the default one (Codex policy review on PR #54). The launcher header and usage now carry `[--config FILE]` (forwarded to `teamlead.sh`, which already accepted it) and refuse a `--config` without a path; SKILL.md's preflight, measure, plan, start-judge and apply blocks, `references/round-setup.md`, and the retrospective and recovery command notes pass the round's same `--config`.
- **A non-string agent `kind` is a config error, not a crash.** A list or object `kind` reached the top-model lookup and raised `TypeError` with a traceback, bypassing the structured error (Copilot on PR #54). `validate_config_schema` now refuses it before any pin lookup, for every reader.
- **Every config.json reader checks the schema first.** `parse_judge` and `parse_role_costs` skipped `parse_config`'s readable-version check, so a schema 5 config's `judge` and `role_costs` were consumed (Codex policy review on PR #54). Schema and field-gate validation now live in one function, `validate_config_schema`, which all three readers (and their `load_*` loaders) run before reading a field; a newer, older-unreadable or missing version and an under-versioned gated field are refused. The `top_models` guard is also exercised through the real `teamlead.sh plan` entry point (`tests/test_top_models_cli.py`).
- **Retained fixes rank effort on the shared order.** `assign.py` kept a private rank table ending at `max`, so a verified `ultra` session was refused an `ultra` retained fix and a `high` or `xhigh` session silently continued below a requested `ultra` (found by Copilot on PR #54). The check is now `retained_developer_tier`, ranking on `tiers.EFFORT_ORDER`; no other private effort table exists.
- **A refused judgment row says what to change.** The error names the agent, the round, the refused model and effort, the accepted models and efforts for that kind, and `top_models.<kind>` in config.json, with the same facts in the error details.
- **`start-judge` checks the plan against the current config.** It used to trust the plan's tier and the caller's `--kind`, validating the pair only as a non-judgment build row. It now loads the current config before any Herdr contact and refuses a plan whose judge agent, model, effort, kind or normalized `launch_args` differs from the configured judge block and its agent, or whose pair misses the effective judgment floor, then launches from the current config's `launch_args`. Refusing on a launch-option mismatch, instead of silently launching the current value, keeps the plan the audited record of what started, the same rule as for model and effort; the Codex policy review on PR #54 found launch_args had been left out. Audit of every plan field start-judge reads: judge `agent`, `model`, `effort` and `launch_args` are verified against the current config; `kind` comes from `--kind` and is verified against the agent's configured kind; `mode` and `task_context.task` are plan decisions checked against the flags, not config fields.
- **An explicit `"top_models": null` is refused.** It read as an omitted block; it is now refused as a non-object like any other malformed value, through the `teamlead.sh plan` entry point as well.
- **Step 13 and Step 14 name the right inputs.** Their placeholders pointed two steps ahead (`<step-14-measure-output>`, `<step-15-plan-file>`); they now read `<step-12-measure-output>` and `<step-13-plan-file>`, the steps that produce them.

## 0.14.1 — 2026-10-15

### Changed

- **Hook comments, messages and tests describe process cleanup in neutral words.** 0.14.0 published but the registry's content safety filter blocked installs, without naming a file. The release's new text paired "child" and "grandchild" with "killed" throughout the deadline-runner tests; those words now read "descendant", "stopped" and "stops", and "SIGKILLed" reads "sent SIGKILL". Commands, signals and identifiers that do the work are unchanged.
- The exported `kill` override in `hooks/tests/test_bounded_run.sh` also suppresses SC2317 beside SC2329 (advisory from the policy reviewer on PR #52).

## 0.14.0 — 2026-10-15

### Added

- **`hooks/session-start.sh`: one SessionStart hook that delivers every status.** Probed on tessl 0.115.0 with a throwaway fixture plugin under `$TMPDIR`: `tessl hook run` keeps only the LAST hook's output in a SessionStart group (also across groups), and the hook sees `TESSL_AGENT` and `TESSL_PLUGIN_DIR` but not `HERDR_ENV` or any other session variable. Our group ended with `beans-prime`, silent outside a beans repo, so Claude Code sessions received `{}`: no sync, version, or team status, and worker detection never saw `HERDR_ENV`. A scratch-project install of the old tree returned `{}` with `main` one commit behind; the new tree's native entry returned the merged statuses. The aggregator runs the hooks listed in `hooks/session-start-hooks.txt`, merges their `additionalContext`, and reports a failing or malformed child as its own status line. It is declared under `nativeHooks.claude-code` (single-string command, the session's environment intact) and stays the only portable SessionStart hook for other agents, where it exports `SESSION_START_MODE=portable`; the portable run defers when `TESSL_AGENT=claude-code`. The Codex adapter reads the same list for its allowlist, so the Codex plugin's separate handlers are unchanged. Without jq the children still run and the payload is one fixed status naming the jq install step; the aggregator never calls python3, so it needs no Direct Python Carve-Out entry. The decision, payload contract, shared list, portable-mode behavior, and compatibility are recorded in `docs/adr/0006-native-aggregating-session-start.md`. Idea from upstream jbaruch/coding-policy 73fbcb5 and 0.3.278.

### Changed

- **`check-git-sync` fast-forwards instead of only reporting** when the session is a proven non-worker in native mode, the default branch is checked out with no tracked changes, and a fresh fetch shows it strictly behind; `git merge --ff-only` refuses everything else. Off-default, dirty, diverged, portable, and unverified sessions are still reported, and `rules/sync-before-work.md` now says so: a standalone agent or a Herdr lead syncs any drift the hook reports, and a Herdr worker only reports it (`rules/agent-team-operation.md` Workers). Idea from upstream 0.3.275. Upstream also fast-forwards a default branch that is not checked out (`fetch . origin/<b>:<b>`); not adopted, so the hook never moves a branch the session is not on.
- **`check-policy-freshness` is kept, not removed.** Upstream removed its counterpart as a duplicate of `check-tessl-latest`. Ours is not one: `check-tessl-latest` returns before `tessl update` in a project with no `gamussa/*` dependency and never reports other plugins, while `tessl outdated --json` reports every plugin in the project, third-party pins included (verified in a consumer pinning `jbaruch/blog-writer` 1.1.42 against 1.1.50). Removing it would leave those pins with no renewal signal (`rules/dependency-management.md` Freshness).
- **`rules/script-delegation.md`: narrow exception for `hooks/bounded-run.sh` transparent deadline-wrapper stdout.** The runner passes its command's stdout and stderr through unmodified, so it cannot also emit JSON; its own diagnostics go to stderr only, and its exit codes (the command's, 124, 125) are documented and tested, now including stderr pass-through. Raised by the Codex policy review on PR #52.
- **`rules/testing-standards.md` Determinism: narrow exception for elapsed-time bounds in tests of code that enforces a deadline.** A fake clock cannot prove that real processes are stopped, so such a test may assert an upper bound on elapsed time only: a named constant at least 4x the deadline under test plus fixed slack, with no exact duration, lower bound, ordering, or date input, and a deterministic outcome preferred wherever one exists. Raised by the Codex policy review on PR #52.
- **The Codex adapter tolerates EPERM from a process group.** macOS answers `killpg` with EPERM while a group's members cannot take a signal yet (a child between fork and exec) or only unreaped zombies remain; the adapter read that as a fatal error and reported `cannot load policy context` instead of the timeout. It now counts EPERM as a present group and keeps polling to the SIGKILL. A test refusing the first group signal fails on the old adapter with that exact message; the suite's own liveness probes accept EPERM for zombies. Found as a CPU-load flake in the PR #52 test run.
- **Liveness never comes from `kill -0`.** `bounded-run.sh` read every `kill -0` failure as "gone", so an EPERM probe (macOS, a member mid-exec) let the runner wait on a running leader past its deadline. Leader and group liveness now come from `ps` alone (`ps -p` exit 1 is the only "gone"); an unreadable state counts as running. A test exporting a `kill` that refuses every `-0` probe got exit 0 from the old runner and 124 now.
- **`check-git-sync` surfaces a repository git cannot read.** Only exit 128 with "not a git repository" (read under `LC_ALL=C`) is the silent non-repo case; any other `rev-parse` failure, such as a broken `.git/config` or dubious ownership, now warns on stderr instead of passing as a no-op. Raised by the policy reviewer on PR #52.

### Fixed

- **`check-git-sync` never runs repo code, never fetches from a worker, and never loses local data.** Every git call that can update refs, the index, or the work tree carries `-c core.hooksPath=/dev/null`: the fetch (`reference-transaction`), the `git status` check (an index refresh runs `post-index-change`), and the fast-forward merge (`post-merge`). The Herdr role is decided before the throttle stamp and the fetch: a worker reports drift as last fetched, and a session whose role cannot be proven (a failed probe with `HERDR_ENV` set, or a linked worktree in portable mode) neither fetches nor fast-forwards. The merge passes `--no-overwrite-ignore`, so a path origin starts tracking that holds ignored local data refuses the fast-forward instead of overwriting it. Each guard has a case that fails with that guard reverted. Ideas from upstream 7e436ae, 89393f0 and 0.3.278; the status hook and the ignored-file overwrite were raised by Copilot on PR #52.
- **`check-git-sync` runs no command from repo-local config.** Every git call now goes through one helper adding `-c core.hooksPath=/dev/null -c core.fsmonitor=false -c gc.auto=0 -c maintenance.auto=false`, so a repo-configured `core.fsmonitor` program never runs on the status check or the merge, and fetch and merge start no background gc. A filter driver (`filter.<name>.clean/smudge/process`) defined in repo-local config refuses the fast-forward with a report: a checkout would run it, and git has no switch that disables filters without changing the checked-out bytes. Reviewed and left as configured: merge drivers and `diff.external` (neither runs in `merge --ff-only` or `status --porcelain`), and the fetch transport (credential helpers, a custom ssh, `core.gitProxy`, `uploadpack`), which is how this remote is reached and runs identically under the hand-run `git fetch` the sync rule requires; disabling credential helpers would break authenticated fetches. The filter lookup reads repository config through its includes and the per-worktree config (`--includes --show-scope`, scopes `local` and `worktree`); a filter in the user's own global or system config stays trusted and does not block. An fsmonitor case, a local-filter case, an included-filter case and a worktree-config filter case each ran their program on the old hook and do not now. Raised by Copilot on PR #52.
- **Session-start work has hard deadlines without `timeout`.** New `hooks/bounded-run.sh` runs a command in its own process group (bash job control, no python3) and returns its exit code once the whole group has exited, or stops the group (SIGTERM, a 2s grace, SIGKILL; liveness checked on the group, not the leader) and returns 124 at the deadline, even when the leader already exited 0. A runner stopped from outside stops and reaps its own group within a 1s grace, so nested runners never leave a process holding stdout.
  - `check-git-sync` always runs its fetch through it at `SYNC_FETCH_TIMEOUT`; git's `http.lowSpeedLimit`/`http.lowSpeedTime` and ssh `ConnectTimeout`/`ServerAlive*` (plain default `ssh` only) end most stalls sooner. An ssh that connects and then never answers is killed at the deadline.
  - `session-start.sh` runs each child through it (45s each, 120s total), reports a stopped or never-started child as its own line, keeps every other status, and exports the child's deadline as `SESSION_START_CHILD_DEADLINE_SEC`; `check-git-sync` caps its fetch at two thirds of it, so the inner deadline fires first.
  - `hooks/codex-session-start.py` exports the same variable, and on timeout sends SIGTERM, waits up to 3s for the whole group, sends SIGKILL, and drains output for at most 2s, instead of a SIGKILL that skipped the runner's trap followed by an unbounded drain.
  - Group liveness skips defunct members: `kill -0` alone counts a zombie on Linux, so under a non-reaping parent an exited orphan held the group open and a hook that exited 3 came back as 124. The runner now reads states with `ps -A -o pgid= -o stat=` (macOS and procps alike) and ignores `Z`; when `ps` cannot answer, every member counts as running, so the deadline still holds. A fake-`ps` case on the liveness helper failed first on both shells; an end-to-end case with a real unreaped zombie in the group passes on macOS (whose `kill -0` already skips zombies) and is the Linux regression in CI.
  - Raised across Copilot's reviews on PR #52. The escalation, nested-runner, early-leader-exit, deadline-cap, stalled-child and adapter cases each fail with their fix reverted, on bash 3.2 and 5.3.
- **The aggregate keeps agent instructions out of the relayed status block.** `session-start.sh` appended every child's `additionalContext` into one run, so the beans guide, which is deliberately not a status, read as a continuation of the `Session-start status — ` block the agent relays verbatim (`rules/hook-action-reporting.md`). Statuses now come first; each non-status payload follows under its own "Agent context, not a session-start status — do not relay it to the user (from <hook>):" header, in native and portable mode alike. `rules/hook-action-reporting.md` now names that header as the end of a payload's relayable status, with the text after it read and acted on but never relayed. A delimiter in `additionalContext` was chosen over a separate channel: a SessionStart hook has no agent-only field besides `additionalContext`, and `systemMessage` is shown to the user. A test requires the header the aggregator emits to appear verbatim in the rule and in ADR 0006, and fails when either side drifts. The Codex adapter runs each hook as its own handler and needed no change. A status-plus-guide case failed first in both modes. Raised by the Codex policy review on PR #52.
- **`check-git-sync` leaves a custom ssh command unchanged.** The OpenSSH `-o ConnectTimeout`/`ServerAlive*` options were appended to any configured ssh, so a `GIT_SSH_COMMAND` or `core.sshCommand` wrapper using the simple variant, which rejects extra arguments, failed every fetch. The options now go only to the plain default `ssh` (no `GIT_SSH_COMMAND`, `GIT_SSH`, `GIT_SSH_VARIANT`, `core.sshCommand` or `ssh.variant`); `bounded-run.sh` bounds every fetch either way. A strict simple-variant wrapper now fetches and fast-forwards through both settings; before the fix both cases logged "rejected -o ConnectTimeout=…". Raised by Copilot on PR #52.
- **`check-policy-freshness` throttles per session directory.** One machine-wide stamp let a check in one project silence every other project for 24 hours. The stamp is now `last-check-<cksum of $PWD>`; the old `last-check` file is no longer read.
- **`check-tessl-latest` no longer updates plugins in portable mode.** Under `SESSION_START_MODE=portable` a Herdr worker cannot be ruled out, yet the hook still ran `tessl update --yes`, contradicting ADR 0006's report-only portable mode. It now reports installed versions, never "latest", and says why it did not update. An audit of the other children found no other write: `check-policy-freshness` runs `tessl outdated`, `herdr-team-status` reads the roster, `beans-prime` prints `beans prime`. A test through `session-start.sh` with a consumer `tessl.json` and a recording fake `tessl` failed first with `update --yes` logged in portable mode, and confirms native mode still updates. Raised by the Codex policy review on PR #52.
- **The hook harnesses prove outcomes, not durations.** Deadline cases assert the exit code, the process dead, and the absence of a marker a surviving process would write; the only elapsed-time check left is the `check-git-sync` stall watchdog, a named upper bound under the new testing-standards carve-out. The stall cases require the hook's exit 0, the stall server's teardown must end by signal (143/137), and the `check-git-sync` harness no longer inherits the operator's `HERDR_ENV`.

## 0.13.0 — 2026-10-15

### Added

- **Rules byte-budget gate.** `scripts/check-rules-budget.sh` fails CI when `rules/*.md` totals more than its named 95,000-byte budget and names the largest files to move into skill references. Every rule file loads into every consumer session, and nothing stopped the total (87,927 bytes when the gate landed, ~8% headroom) from creeping up. Adopted from jbaruch/coding-policy `2a70807`.
- **Conflict-marker gate.** `scripts/check-conflict-markers.sh` fails CI on git's start, diff3 base, or end marker at column 0 of any tracked text file. A bare `=======` is never flagged, since Markdown setext headings use it and every real conflict also carries a start and an end marker. A hand-resolved conflict can otherwise ship in prose that every other check passes. Adopted from jbaruch/coding-policy `1c8f152`.
- **`skills/release/origin-repo.sh`.** Prints the GitHub repository `origin` points at as JSON. It refuses a non-GitHub origin or a push URL naming a different repository, and never echoes the URL, which can carry credentials, nor suggests a command that prints it; remediation sets a known URL with `git remote set-url`.

### Changed

- **The Codex policy reviewer's model and effort are pinned.** `.github/workflows/review-codex.yml` runs `codex exec --model gpt-5.6-sol -c 'model_reasoning_effort="high"'` instead of the CLI default, so a Renovate bump of `@openai/codex` no longer silently changes the merge gate. Renovate does not track the pin; the comment beside it names the hand renewal (`TOP_MODELS["codex"]` changes, each CLI bump). Adopted from jbaruch/coding-policy 0.3.258/0.3.309.
- **Every gh command in the release and onboarding flows targets origin's repository.** `skills/release/SKILL.md` Step 1 resolves `<owner>/<repo>` with `origin-repo.sh`, and `gh pr create/merge/view`, `gh run watch/list`, and `gh secret set` carry `--repo <owner>/<repo>`. Without `--repo`, gh targets `gh repo set-default`, which in a fork can be the upstream parent: a PR, merge, or secret landing in a repository the operator does not own (`rules/external-repo-contributions.md`). The onboard skill's secret step, the reviewer workflow's and consumer template's `gh secret set` instructions (the runtime error names `${GITHUB_REPOSITORY}`), and the `rules/ci-safety.md` merge-state diagnostic follow. The decision is recorded in [ADR 0008](docs/adr/0008-origin-binds-github-operations.md). Adopted from jbaruch/coding-policy `13bf9a2` and `bd1d356`.
- **Every gh call and printed gh hint is pinned to github.com.** A hostless `--repo <owner>/<repo>` or a bare `gh api` resolves its server from `GH_HOST`, so an environment pointing at a GitHub Enterprise host would redirect it, and onboarding could upload `CODEX_AUTH_JSON` there. `origin-repo.sh` now also prints `host` and the host-qualified `target` (`github.com/<owner>/<repo>`). The release and onboarding commands, `rules/ci-safety.md` (including the formerly bare `gh run rerun --failed`), the reviewer workflow, its template, and the example environment file use it. The release helpers (`poll-pr-reviews.sh`, `dismiss-stale-reviews.sh`, `request-copilot-review.sh`, `resolve-publish-run.sh`, `publish-outcome.sh`, `verify-github-release.sh`, `verify-publish-landed.sh`), the reviewer's `post-review.sh`, the onboard preflight, and the Herdr `verify-authority.sh` pass `--repo github.com/<owner>/<repo>` or `--hostname github.com` on every call and in every recovery hint. The release suites route their gh mocks through `skills/release/tests/gh_pin_gate.sh` with `GH_HOST` pointing elsewhere and assert each printed recovery command names github.com. Verified against gh 2.100.0: with `GH_HOST` unreachable, `gh repo view cli/cli` fails while `gh repo view github.com/cli/cli` and `gh api --hostname github.com repos/cli/cli` reach github.com. From a Copilot finding on PR #50.
- **`verify-publish-landed.sh` takes `<owner> <repo>`.** The call is now `verify-publish-landed.sh <workspace> <plugin> <pre-baseline> <run-id> <owner> <repo>`, and `gh run view` reads the run from that repository. The old four-argument call exits 2 with a usage message pointing at `origin-repo.sh`. Its recovery hints (`gh run view --log-failed`, `gh run watch`, `gh run list`) carry the same `--repo`.

## 0.12.0 — 2026-10-15

### Added

- **ADR 0005** (`docs/adr/0005-report-gate-lines.md`) records the report gate-line contract.
- **Worker reports carry a machine-readable `## Gates` section, and the lead checks it in code.** The developer, tester (Modes B and C) and reviewer brief templates require one line per gate, `- <name> exit=<code> cmd=<exact command>`, with the real exit code of the final run or `unknown`. A new read-only `teamlead check-gates --report <path> [--require NAME]` command (`skills/herdr-teamlead/teamlead/gates.py`) exits non-zero when the section is missing, duplicated, empty, malformed, names a gate twice, lacks a required gate, or carries any non-zero or `unknown` exit. Fenced code never counts (CommonMark fence matching, backtick or tilde), the section runs to the next level-1 or level-2 heading so gates under `###` children are validated, every Markdown list entry in it must be canonical, a blank command is refused, and any level-1 or level-2 heading reading `Gates` under CommonMark ATX rules (indent, tabs, closing hashes, case) opens a section, so a variant second section is refused as a duplicate. `record-report` now refuses an `approved` review whose gates are not green. `references/round-flow.md` Reading a Report says when the lead runs it. Adapted from drover's `bin/fleet-done` evidence gate and `skills/roles/coder.md` (`126def9`, `9757a55`): the recurring defect class was a report claiming more than ran, and prose acceptance could not catch it. No state record shape changed; historical imported reviews (`record-historical-review`) predate the contract and stay unchecked. Proven by `tests/test_gates.py`, `tests/test_recovery.py` `test_approved_review_requires_green_gate_lines`, and the `record-report` CLI accept and reject cases in `tests/test_recovery_cli.py`; the reject cases fail with the guard reverted and the accept case fails when approvals are wrongly refused.

### Changed

- **Reviewer brief: negatives need proof, and unexplained deletions are reported and classified by effect.** A reviewer never asserts that something is absent or unused without pasting the command and its output. It reports every deleted file that no commit message or PR body explains and classifies it under `rules/review-severity.md`: blocking when behavior or a contract changes, advisory when only an explanation is missing. Negative claims are a common hallucination shape in model reviews (drover `skills/fleet-peers/SKILL.md` Reviewers; LESSONS "Name every deletion", `a7e17b9`). drover makes every unexplained deletion fail review; that ignores our behavioral severity test, so we classify instead.
- **`## BLOCKED` names a person and an action; a finding in your own branch is never a blocker** (`templates/COMMON.md` Reporting). This cuts BLOCKED reports the lead has to turn around (drover LESSONS, `d421e6c`).
- **Workers never print the environment or process argv** (`env`, `printenv`, `ps` with a command column), one line in `templates/COMMON.md`. Child processes inherit credentials and pane text is captured. The lead's own argv verification runs inside the owner script and is unaffected (drover `skills/fleet-peers/SKILL.md` Never).
- **`templates/COMMON.md` Policy and the developer brief point to the rules instead of restating them.** The restated error-handling bullet had already drifted from `rules/error-handling.md` (it lacked `|| :`). Pointers were cheaper and more honest than a drift test, which would have forced verbatim copies of rule text into every dispatch. `COMMON.md` shrank from 1158 to 1135 words despite the two new lines (drover `bin/fleet-rules-sync`, `9757a55`; LESSONS "One authority per clause", `ee82a13`).

## 0.11.0 — 2026-10-15

### Changed

- **Herdr tier policy picks the cheapest round each seat allows** (ADR `docs/adr/0007-herdr-tier-cost-policy.md`). Our live config carries full tier tables for every worker kind, so the old defaults decided real dispatches, and every round paid for them. Changes in `skills/herdr-teamlead/teamlead/tiers.py`, `references/model-tiers.md` and `references/team-operation.md`:
  - The tier qualification battery is retired (`teamlead/qualification.py` and its tests are removed; upstream jbaruch/coding-policy `963b95b`). It required a paired 5-case screen, a 20-case promotion battery and a weekly canary per model/effort/role before any tiered dispatch. No config held a recorded result, so it either blocked tiered dispatch or demanded a weekly campaign of paid trial runs. Judgment rounds stay pinned to the top model, every other round is independently reviewed and tested, and launch-argv proof still binds each dispatch to its configured row. A `qualification` field in an existing tier row is accepted and ignored (`RETIRED_TIER_FIELDS`), and `plan --preview-tiers` is accepted as a no-op, so current operator configs and scripts keep working. An unknown tier field is still refused.
  - A tester round escalates on evidence, not on its round name (upstream `a0491e5`). `hostile_verify` is the tester's default round, and the unconditional `round_type == "hostile_verify"` clause put every tester round on xhigh. Two risk flags, an oversized context or a recorded prior miss still escalate it. On that same evidence any Grok row now rises to `high`, Grok's ceiling: Grok's only model is already its top model, so before this a cheap Grok consultation or release row never escalated. The example's `hostile_verify` rows are now `high`.
  - Advisor and investigator default to a new non-judgment `consultation` round, release to `release_mechanics`, and `test_plan` leaves the judgment set (upstream `7f187b4`, adapted). The judgment round is one `--round ROLE=ROUND` away. Only a developer's `mechanical` round still requires the mechanical predicate; a release worker's loud failure is the release skill's own gates. A table without the new row keeps the role's earlier default when that row exists (`LEGACY_DEFAULT_ROUNDS`), so this is additive with no config schema bump.
  - The lead is no longer pinned to the top model (upstream `b595acc`, minimal adaptation). `lead` leaves `JUDGMENT_ROUNDS`; the lead's seat is a non-judgment `coordination` round selected like a worker's tier. A `lead` row in an existing table parses as the same seat under its old name. The judge seat keeps its model pin.
  - The Claude judgment pin accepts `claude-opus-5-5` beside the existing `opus-5` ids (upstream `8d5aa4a`). No Codex id was added without provider evidence.
  - For reviewer and tester seats the planner breaks a headroom tie in favour of a worker whose kind differs from every recorded contributor's, ahead of rotation count and name (drover `fleet-peers`). Each contributor's kind comes from its recorded ledger rows (`tier.kind`, `result.tier.kind` or the dispatch `provider`). Current config stands in only when nothing was recorded, so a reconfigured or removed contributor still counts. It is a preference only and never excludes a worker.
- **The Herdr state ledger moves to schema 7**. New tiered assignment rows no longer carry the battery's accepted qualification summary, so the owner bumps `STATE_SCHEMA_VERSION` in `skills/herdr-teamlead/teamlead/state.py`. The 6 → 7 migration drops `tier.qualification` and rewrites the file. A schema-7 row that still carries it is refused as unowned. A newer ledger takes the lagging-reader path: empty state in memory, file untouched. The read-only retrospective history reader accepts versions 1–7 without migrating and refuses newer ones. Recovery dispatch evidence keeps its original bytes. Reconciling a pre-upgrade pending dispatch promotes a copy of its saved tier without the retired field; before this fix it wrote the summary into a schema-7 row, and the next read rejected the ledger. An older owner build reads a migrated ledger as newer, so upgrade every dispatcher together.
- **The mechanical predicate (`MECHANICAL_TASKS`/`MECHANICAL_PROOFS`) is unchanged**. Upstream found its equivalent fired zero times in 702 assignments. Our local ledger holds 6 historical assignments, none on a mechanical round, which is too few to justify a change.
- Each behaviour change was shown failing with its code reverted: the qualification-free plan and ignored field in `tests/test_tier_integration.py`, the Opus 5.5 pin, the tester floor, the consultation, release, lead and legacy-fallback defaults in `tests/test_tiers.py`, the family tie-break in `tests/test_planner.py` and `tests/test_composition.py`, and the schema-7 migration, round trip and unowned-summary refusal in `tests/test_tier_integration.py`.
- Operator follow-up for an existing `~/.config/teamlead/config.json`: lower each `hostile_verify` row from `xhigh` to `high`. Add `consultation` and `coordination` rows (see `config.example.json`) to take the cheaper defaults. Delete the stale `qualification` arrays at the next edit.

## 0.10.0 — 2026-10-15

### Changed

- **ADR 0004** (`docs/adr/0004-judge-rules-on-cited-evidence.md`) records the judge-evidence contract and the investigator handoff.
- **The judge checks cited evidence instead of investigating the tree.** Adjudication told the pinned judge, which runs on the most expensive model at max effort, to verify "the disputed facts against the tree itself" — open-ended investigation that diagnosis had already moved to the cheaper investigator seat. Each adjudication position now cites its evidence (a file and line, a command and its output, or a revision); the lead copies those citations into the new `POSITION_A_EVIDENCE` / `POSITION_B_EVIDENCE` placeholders of `templates/brief-judge.md` and never supplies its own. The judge checks only what is cited and never explores beyond it. A fact no citation settles gets the new ruling `insufficient — <facts needed>`: the lead runs an investigator consultation to establish exactly those facts with citations, then re-dispatches the judge on the same dispute with that report as `INVESTIGATION_REPORT`. `blocked` narrows to questions only the operator can answer. `insufficient` is not a completed ruling, so a checkpoint cannot cite it; `teamlead`'s checkpoint refusal now says so. Diagnosis mode is unchanged: it still rules on the investigator's assessment. Updated `references/round-flow.md` (The Judge, Ruling Outcomes), `references/team-operation.md` Judge Seat, `references/round-setup.md`, and `SKILL.md` Steps 11 and 17. Proven by `tests/test_compose_briefs.sh` 6f (the packaged judge brief composes with both positions' evidence and refuses without one; the accept case fails against the old template) and `tests/test_recovery.py` `test_an_uncompleted_ruling_cannot_be_cited_by_a_checkpoint` (fails against the old message). Idea from upstream jbaruch/coding-policy `8285c07` (0.3.264), ported to our tree.
- **The Herdr lead routes every edit and code review to a worker.** `SKILL.md` Step 1 let the lead "do it directly" for a single edit or existing-code review with `HERDR_ENV` set, contradicting `references/team-operation.md` "The lead reads the shared checkout and never edits it". With `HERDR_ENV` set the lead now answers a question or one bounded read-only lookup itself, citing what it read, and sends any edit or code review on to Step 2; standalone mode is untouched. Moving edits and reviews off the lead also keeps crew work out of the longest-lived, top-model context. `tests/test_skill_invocations.sh` check 5 rejects a direct-finish Step 1 branch naming an edit or review, and requires an edit branch that routes to Step 2; its fixtures prove the old Step 1 text is rejected and the new one accepted. Adapted from upstream `d546c76` (nonworking foreman) and `67678a0` (bounded factual lookup), keeping our cheaper direct answer for questions and lookups.

## 0.9.3 — 2026-10-15

### Changed

- **Tightened six always-on rules with lessons from `andrebrov/drover` and upstream `jbaruch/coding-policy`** (+1,443 bytes in `rules/`, about 350 tokens). Each bullet folds into the section that already covers the neighbouring case, so no existing bullet is restated.
  - `rules/error-handling.md`: a check that cannot reach a verdict reports unknown or fails, never pass, and a missing or stale result reads as failure (drover `12407ca` "Failure is unknown, not clean"). Our session-start hooks are non-fatal by design, which is where "could not check" most easily reads as "fine". Shell: `x=$(cmd)` under `set -e` exits silently, so a status that matters is captured with `if` or `|| rc=$?` (drover `12407ca`). The existing `grep` 1-vs-2 bullet stays the tool-specific case.
  - `rules/testing-standards.md` Coverage: a guard's accept case runs through its documented entry point (the hook as the agent invokes it, the CLI, the workflow), and a config change is tested in every environment class it reaches (drover `7127d9f`, `a7e17b9`: a gate whose must-fire tests called the SQL directly could never be satisfied through the real migration runner). Extends the existing two-direction guard bullets.
  - `rules/testing-standards.md` Assertions: a boundary mock proves shape, never validity; text crossing a boundary runs once against the real counterparty or a recorded contract (drover `ee82a13`, `12407ca`: a mock accepted SQL naming a missing column, and a provider swap shipped on fake-client tests alone). A status write ships with a test where its dependency fails and the record reads failed or unknown (drover `d421e6c`). This is the counterweight to the existing licence to mock at the process boundary.
  - `rules/testing-standards.md` Determinism: a non-deterministic evaluation (Tessl evals, model or tier trials) runs at least 3 times and reports the spread, never the best run (drover `d421e6c`). "Flaky tests are bugs" still governs deterministic tests.
  - `rules/testing-standards.md` Fixtures: tests never read machine-local paths (drover `efabdac`: one such test refused every push for two hours).
  - `rules/agent-worktree-isolation.md`: restore or revert by path, never with `checkout .`, `reset --hard`, `clean -fd` or a pathless `stash` (drover `fleet-peers` Never, `e6b6eac`). `rules/verify-before-done.md` asks for a fix shown failing with the change reverted, which invites exactly these commands against the operator's uncommitted work.
  - `rules/verify-before-done.md` Report Faithfully: exit 126 or 127 reports "did not run" only when the wrapper confirms the command never launched; a command that launched and then exited 126 or 127 is a failure, since a script can propagate either status from a missing helper (drover `ee82a13`, narrowed after review).
  - `rules/cross-boundary-changes.md` Map Before Editing: a new governed path maps every other writer of the same object and routes or removes each in the same change (drover `7127d9f`). The consumer map did not catch a competing second writer.
  - `rules/dependency-management.md`: a lock file is one this repo's build, test or CI reads; per-machine installer state such as `skills-lock.json` is not one and may be gitignored (upstream `1be06a0`, where the reviewer blocked a consumer PR twice for gitignoring it).
  - Post-edit audit found no drift: test fixtures that name `/Users/...` are string literals, every test touching `HOME`/`XDG_*` points it at a temp dir, no script or skill uses a tree-wide git restore, `scripts/run-tests.sh` already treats a missing interpreter as a setup error rather than a failing suite, and the hooks' command substitutions already capture `|| rc=$?` and report "sync not verified" when a fetch fails.

## 0.9.2 — 2026-10-15

### Changed

- **The plugin carries a Tessl eval suite, and `rules/language-diagnostics.md` states that a style note never fails a script**. `evals/` holds ten scenarios generated from the plugin: PR format, the shell syntax gate, changelog fragments, review triage, onboarding, the merge and publish sequence, Herdr routing, trigger declarations, standups and the release gate. They run with `tessl eval run .`. On the default model, the generated tasks scored the agent 98% with the plugin against 84% without it. After the rewrite, the scores were 97% against 61%. In that run, an agent with the plugin marked a script failed over a shellcheck SC2181 style note. The rule already kept info and style findings out of the Stop hook's block, but not out of a validation report; it now says so, and that the CI gate still runs at zero findings, notes included. Fixture repos are stored as `git fast-export` streams because a nested `.git` cannot be committed: git records a bare gitlink and drops the history. Scenario 3's rubric penalized folding an advisory into an open blocking round, which `rules/review-severity.md` prescribes. It now accepts either disposition the rule allows, paired with the matching reply literal. Six scenarios whose task text spelled out the convention under test were rewritten so that only the plugin supplies it.

## 0.9.1 — 2026-10-14

### Fixed

- **Four review advisories deferred from #42 and #43 are closed**.
  - `teamlead preflight` refuses a malformed or timezone-less `--now` before any worker contact. Before, it reached the retrospective check after the roster and authority calls, and `measure` could store it as `measured_at`.
  - `scripts/assemble-release.sh` exits 1 when `changelog.d/` is missing; before, it reported a no-op release and silently stopped assembling.
  - `scripts/check-changelog-fragment.sh` rejects a PR that deletes `CHANGELOG.md` or `changelog.d/README.md`, which the post-merge assembly needs.
  - Release skill Step 7 captures `publish-outcome.sh`'s exit status separately from its JSON. Before, `| jq` hid the indeterminate exit 2.

  Each code fix's new case fails with the fix reverted.

## 0.9.0 — 2026-10-14

### Changed

- **The version is assigned on merge from changelog fragments** (ADR 0003). Every PR that changed shipped content bumped both manifests and wrote the `## <version> — <date>` CHANGELOG heading, and `.github/workflows/publish.yml` published that version as-is. Two such PRs always conflicted, so Herdr rounds that open several PRs at once had to merge them one at a time, rebasing and re-bumping each. A PR now adds `changelog.d/<name>.md` with `bump: patch|minor|major` front matter and its `### <Section>` entries (`changelog.d/README.md`). It never edits a manifest `version` or adds a version heading. `scripts/check-changelog-fragment.sh` replaces `scripts/check-version-bump.sh` as the PR gate in the renamed `changelog-fragment` job. That job diffs the PR from its merge base and no longer reads the registry. On push to `main`, the publish job checks out the current tip. `scripts/assemble-release.sh` takes the highest of the registry and both manifests, bumps it by the highest pending level, writes both manifests and a CHANGELOG entry with sections merged by name, and deletes the fragments. `scripts/push-release.sh` commits `chore(release): <version>` as `github-actions[bot]` and pushes, rebasing once if a merge landed meanwhile. The job then publishes only when the manifest is ahead of the registry, so a merge with no fragment publishes nothing and re-running a failed publish ships the committed version. `rules/context-artifacts.md` Versioning and CHANGELOG states the new contract. `rules/ci-safety.md` Protected Branches gains the narrow exception for the workflow's release commit. The release skill's Steps 1, 3 and 7 run the fragment gate, add a fragment instead of a bump in repos that assemble on merge (other publishing repos still bump by hand), and report a merge without fragments as no publication. Each guard was shown failing with its check removed: the manifest-version, missing-fragment and version-heading checks in the gate, validation before writing in the assembler, and the rebase retry in the push script.

## 0.8.6 — 2026-10-14

### Added

- **`teamlead preflight` gathers the lead's pre-planning facts in one call**. Before this, the Herdr lead spent four turns before planning a round: roster, repo authority, retrospective cadence plus headroom, and trigger detection. Each turn re-read its whole context. `teamlead.sh preflight --repo <dir> --slug <owner/repo> [--base/--head/--planned]` runs the existing owners in one call: `roster.sh`, `verify-authority.sh`, the daily `retro-check`, `measure`, and `detect-triggers` without staffing. It returns one JSON with `verdict`, every blocker in `stops`, and the references this round needs in `read_next`. A stop exits 0. Only bad arguments, an unreadable config or planned file, or a git failure exit non-zero, and all of these are checked before any worker is contacted. `herdr-teamlead` Steps 2–4 collapse into one preflight step and the later steps renumber to 3–20. `detect-triggers` and `plan` keep the staffing check unchanged, and the standalone commands stay documented in `round-setup.md` for recovery. `DeclarationError` and `UnclassifiedRoundError` now give two trigger refusals their own types; `detect-triggers` output is unchanged.

## 0.8.5 — 2026-10-14

### Changed

- **The always-on team rule is a stub; the lead's contract moves into the `herdr-teamlead` skill**. `rules/agent-team-operation.md` loads in every session. That included standalone sessions and every worker pane in a team round, so each one carried about 5,000 words of lead-only contract it never acts on: staffing, specialist triggers, judge seat, tiers, fix loops, dispatch safety, ledger, memory, attention, supervision, retrospectives and review before the PR. In a five-worker round that text loaded six times. The rule now carries only the standalone/team mode switch and the worker essentials (about 380 words): one writer per worktree, no git on the shared checkout, report files, deciding instead of blocking, and no subagents in reviewer or tester briefs. The full contract moves verbatim to `skills/herdr-teamlead/references/team-operation.md`. The skill's preamble has the lead read it in full before Step 1, and it binds every team round as before. A line-by-line check confirms every line of the old rule is in the stub or the reference, and the two do not repeat each other: the reference points to the stub for the worker directives. All 28 citing files are repointed, hooks and the worker notice to the stub and lead-side citations to the reference. `.herdr/triggers.json` lists the reference as a trust boundary, as `rules/*` covered it before.

## 0.8.4 — 2026-10-14

### Fixed

- **A stop diagnosis's defect issue must name a valid GitHub owner**. In 0.8.0 the `defect_issue` owner segment accepted a trailing hyphen (`owner-/repo#1`), a doubled hyphen (`owner--name/repo#1`) and 40-character names. GitHub account names allow none of these, so a `stop` could record a reference that resolves to no issue. `DEFECT_ISSUE_RE` now holds the owner to GitHub's rules: 1–39 characters of letters, digits and single hyphens, never leading or trailing. The new reject cases fail with the old pattern. Valid owners still pass, including a single character, an inner hyphen and the 39-character limit. This was a Copilot advisory deferred from #36.
- **The Herdr invocation guard rejects a backslash escape after the script path**. Its quote stripping was not escape-aware. For `bash "$CP/…/roster.sh" \" | other-command \"`, which bash runs as a pipeline, the guard removed the text between the escaped quotes and found no pipe. A backslash anywhere after the script path is now rejected; only the trailing line continuation stays allowed. Two new reject fixtures, for escaped double and single quotes, fail with the check removed. This was a Copilot advisory deferred from #37.
- **`standup-render.py` refuses a malformed `--extra` record instead of crashing**. Only the outer JSON object was checked. A record such as `{"grok": "absent"}` reached `build_rows` and raised `AttributeError`. A new `extra_records` helper validates each value as null or an object of text fields and returns the CLI diagnostic otherwise. The new reject cases crash with the previous renderer, and a null record still renders the bare name. This was a Copilot advisory deferred from #38.
- **ADR 0002 names its strict trees exactly**. Its Consequences said all new Python outside `herdr-teamlead` is strict. Only `hooks/`, `scripts/` and `skills/herdr-standup` are, and a new top-level tree inherits `standard` until it is added to the list. This clarifies the recorded scope and does not change the Decision. It was a Copilot advisory deferred from #38.

## 0.8.3 — 2026-10-14

### Changed

- **Herdr test fakes moved to the process boundary** (#11). The Herdr and Codex-hook suites no longer patch teamlead's own functions: `retro._install_note`, `save_state`, `supervision.enroll`, `assign.send_message`, `report_delivery.source_path`, `memory.state_lock`, `recovery.receipt`, `RECOVERY_STORE_VERSION`, the adapter's `run_hook`, and the CLI fixtures' `retrospective_runtime.Guard`. Each failure is now caused at the boundary underneath: `os.replace`/`os.link`, a FakeRunner interrupt, fixture session trees under `CODEX_HOME`/`CLAUDE_CONFIG_DIR`, `fcntl.flock`, sockets, and `Popen.communicate`. Shared helpers in `tests/fakes.py` cover these boundaries: `failing_replace`, `forbid_reads`, `forbid_writes`, `forbid_processes`, `forbid_locks`, `forbid_network` and `PhasedReads`. CLI fixtures now pass the real retrospective Guard by recording the coverage it asks for through `retrospective.record`. Two CLI tests show the gate refusing and accepting. Each rewritten test was shown failing against a broken production line, and no production code changed.

## 0.8.2 — 2026-10-14

### Changed

- **Pyright strict for `hooks/`, `scripts/` and `skills/herdr-standup`; `herdr-teamlead` stays at standard** (#2, ADR 0002). The Herdr port left the repo at `standard`, and #2 planned a sequenced strict adoption for the whole tree. Re-measured on 2026-10-14, strict reports 21,890 findings: 21,674 in `herdr-teamlead`, 125 in `herdr-standup`, 80 in `hooks/` and 11 in `scripts/`. 81% are `reportUnknown*` from JSON-shaped ledgers handled as plain dicts, and `herdr-teamlead` still syncs from upstream. `docs/adr/0002-pyright-strict-scope.md` records the decision. The small trees adopt strict now, through the `strict` list in `pyrightconfig.json`, with all 216 findings fixed by annotations, a `TypeGuard` helper and casts behind existing checks, and no suppressions. `herdr-teamlead` stays at `standard` with zero findings and nothing switched off. The ADR names what would reopen a strict adoption there: the tree stops syncing from upstream, or gains typed record definitions.

## 0.8.1 — 2026-10-14

### Changed

- **Documented Python test commands run through uv, and the Herdr invocation guard rejects shell operators** (#16). The release skill and the Codex setup guide now run the suites through the documented `uv run --no-project --no-python-downloads --python '>=3.11'` command instead of ambient Python. The invocation validator in `skills/herdr-teamlead/tests/test_skill_invocations.sh` now rejects a pipe, a redirection, a background `&` or a `;` after an accepted script path. Quoted arguments, `<placeholder>` tokens and `[a | b]` alternatives are still accepted. Fifteen reject and five accept fixture cases cover both directions without running their payloads, and with the old guard 26 of them fail. README now records the remaining migration order. The CI workflows move to uv first, in a CI-scoped PR that installs a pinned uv. `teamlead.sh` and `prune-worktrees.sh` follow, because the unit suites call both scripts and CI does not install uv yet. ADR 0001's status is normalized to the literal `accepted`.

## 0.8.0 — 2026-10-14

### Changed

- **Stop diagnoses record the issue tracking their accepted defect** (#22). No owner record could satisfy `rules/review-severity.md` Judge-Accepted Defect Carve-Out precondition 2 before this. `teamlead diagnose` now requires `defect_issue` (`owner/repo#number`) when the judge's remedy is `stop`, refuses it on `continue` and `restructure`, and rejects a bare `#number` or an issue URL. The `stop` attention obligation names that issue as a second source. Diagnosis records move to schema 3. Version-2 non-`stop` rows migrate with `defect_issue: null`. Version-2 `stop` rows stay at version 2, since migration never invents an issue; they keep their terminal remedy but do not satisfy precondition 2. `state-schema.md`, `references/round-flow.md`, `references/dispatch-recovery.md` and the judge-diagnosis brief now say that the lead files the issue before recording the `stop`. The `stop` obligation is also filed only after the recovery store saves. A refused save no longer leaves an attention entry for a stop the ledger never recorded, and replaying the diagnosis restores an entry whose write failed after the save.

## 0.7.15 — 2026-10-14

### Fixed

- **A refused initial developer dispatch no longer admits an imported or role-clear fix round 1** (#23). `import-correction` and `recover-role-clear` checked whether a preceding developer row existed, not whether it bore work. A provider-refused initial dispatch leaves an applied row while the confirmed count stays 0, so both commands accepted fix 1. That skipped the initial slot instead of requiring the same brief to move to another provider. New imports now require at least one work-bearing developer attempt, and a new role-clear recovery refuses a refused preceding developer dispatch. A shared `recovery.refused_developer_indices` helper backs both checks and `developer_attempts`. Both are write gates only: ledgers that earlier releases wrote with such records still read. `state-schema.md` and `references/dispatch-recovery.md` document that compatibility decision. New tests in `tests/test_developer_refusal.py` drive the real CLI, real Git and a real `record-refusal`: both refusals fail with the fix reverted, and moving the initial work to another provider still admits fix 1.

## 0.7.14 — 2026-10-13

### Fixed

- **`beans-prime` leaves no temp file when it is killed** (#13). The hook captured `beans prime`'s stderr in a `mktemp` file and removed it afterwards. On a Codex timeout, `codex-rs/hooks/src/engine/command_runner.rs` kills the hook's whole process group with a signal no trap sees, so the file leaked. An EXIT trap, the fix the review suggested, cannot run on that kill. The hook now reads stderr, the exit code and stdout off one pipe, NUL-separated, and creates no file. A new case SIGKILLs the hook's process group while a fake `beans` hangs and asserts its private `TMPDIR` is empty; it fails against the previous hook. The other #13 advisories:
  - The missing-CLI hint is now the tap-qualified `brew install hmans/beans/beans`, the form in the upstream beans README.
  - The fixture's `/usr/bin:/bin` PATH segment can no longer let a real `beans` stand in for the fake: `run_hook` aborts if one resolves outside the case dir, and the missing-CLI case asserts none resolves at all.
  - `rules/work-tracking.md`'s compound status/type bullet is split in two.
- **The Stop hook's shellcheck engine failures are tested** (#18). The hook already blocked when shellcheck exits above 1, but only a finding (exit 1) and a missing engine were covered. New cases stub exits 2 and 3 and assert a block naming the exit and carrying the tool's own diagnostic. With the threshold loosened, both fail.
- **The runner's summary remediation names the saved token**. The message for a shell suite without a tokened summary told the author to print `TEST_SUMMARY_TOKEN`, which the contract unsets; following it printed an empty token and failed again. It now shows the save-and-unset line and `token=${SUMMARY_TOKEN}`. This is the Copilot advisory deferred from #32.

## 0.7.13 — 2026-10-13

### Fixed

- **Codex SessionStart hooks now run on forked threads** (#9). Codex emits a fifth SessionStart source, `fork` (`SessionStartSource::Fork` in `codex-rs/hooks/src/events/session_start.rs`, also present at the `rust-v0.160.0` tag). The native `hooks/hooks.json` matcher listed only `startup|resume|clear|compact`. Codex treats a pattern made only of letters, digits, `_` and `|` as an exact-match list, so a forked thread skipped the policy loader and all five translated lifecycle checks. The matcher now includes `fork`. A regression test in `hooks/tests/test_codex_session_start.py` copies Codex's `HookMatcher` rules and checks that every source Codex emits runs every registered SessionStart handler. With the old matcher the test fails on `source='fork'`.

## 0.7.12 — 2026-10-13

### Fixed

- **A shell suite's summary is bound to the suite by a per-suite token** (#31). 0.7.11 judged a shell suite exiting 0 by its last `test-summary:` line anywhere in its output. A harness that echoed a nested harness's passing summary and then exited 0 before printing its own inherited the nested line and passed: the same early-exit shape #26 closed. Requiring the summary to be the final output line was tried first and is not enough: a nested summary immediately followed by `exit 0` is itself the final line (the policy reviewer's blocking finding on #32). The runner now exports a fresh `TEST_SUMMARY_TOKEN` for each suite and accepts only a summary line carrying it, `test-summary: passed=<N> failed=<M> token=<token>`. Every harness saves the token and unsets it before running anything, so a harness it runs directly prints an empty token, and a nested runner hands out tokens of its own. Seven cases in `scripts/tests/test_run_tests.sh` cover the rejections (zero passes, no line, reported failures, an untokened line, another run's token, an inner harness's summary) and the accept case of an outer harness's own tokened summary followed by an inner one. With the previous runner restored, the untokened-summary case passes when it must fail.

## 0.7.11 — 2026-10-13

### Fixed

- **A shell test harness that runs zero cases now fails the run** (#26). Each shell harness counted its own passes and failures and exited on the failure count alone, so a harness whose cases were all removed or never reached exited 0 and `scripts/run-tests.sh` reported it green. That broke the zero-test bullet added to `rules/testing-standards.md` Assertions in 0.7.8. Every shell harness now prints `test-summary: passed=<N> failed=<M>`. A shell suite exiting 0 passes only when its last such line reports at least one pass and zero failures; a missing line, a zero pass count, or a non-zero failure count fails the suite with the reason named. The last line wins so a harness that runs another harness (`scripts/tests/test_run_tests.sh`) is judged by its own count. Python suites need no line: unittest exits non-zero on "NO TESTS RAN". Five new cases in `scripts/tests/test_run_tests.sh` cover the zero-pass, missing-line and exit-0-with-failures rejections and both orderings of a nested summary; four of them fail with the runner change reverted.

## 0.7.10 — 2026-10-05

### Fixed

- **`compose-briefs.sh` writes a brief value verbatim** (#25). Since bash 5.2 the `patsub_replacement` option is on by default, so an unquoted `&` in the replacement of `${content//pattern/$value}` expands to the matched text. A value such as `cd /tmp && ls` put the placeholder back into the brief, and the leftover check then refused composition with "still holds unfilled placeholders: {{ISSUE}}" — pointing at a missing value instead of the real cause. Both the placeholder pattern and the replacement are now quoted, so each is literal on every bash version; quoting the pattern also stops a key from acting as a glob. A new case composes a value holding `&&`, `&`, `\&`, a backslash and glob characters and asserts the brief line byte for byte; with the fix reverted it fails with the issue's exact error. No other `${var//…/$replacement}` with a variable replacement exists in the repo's shell scripts.

## 0.7.9 — 2026-10-04

### Fixed

- **The onboard-repo `codex-auth` preflight can pass** (#21). It read a top-level `has_refresh_token` that `codex login` never writes, so it failed for every consumer and sent them back to a `codex login` that could not fix it. It now requires a non-empty `tokens.refresh_token`, where the login stores it. It also accepted only `auth_mode: "chatgpt"`, but a current ChatGPT login on the maintainer's machine writes no `auth_mode` at all — the same credential the policy reviewer in CI runs on — so an absent mode now reads as unstated and only an explicit other mode (`apikey`) rejects. The failure reason names which condition failed. `.env.example` and the script header describe the real shape.
- Per `rules/testing-standards.md`, the check is tested in both directions on the shapes `codex login` writes: with and without `auth_mode` pass; `apikey`, an empty refresh token, the old invented `has_refresh_token` shape, and unreadable JSON fail. With the fix reverted, four checks fail, including the all-green case — the suite's success fixture had been built from the invented shape, which is why the defect shipped green.

### Not changed

- `.github/workflows/review-codex.yml` still describes the credential as `"auth_mode": "chatgpt"` and `"has_refresh_token": true` in its setup comment. It is a workflow file, so it is left to a CI-scoped change (`rules/ci-safety.md` Hands Off CI Config).

## 0.7.8 — 2026-10-04

### Changed

Three testing directives borrowed from the incident log of [andrebrov/drover](https://github.com/andrebrov/drover) (`docs/LESSONS.md`, MIT), a bash toolkit that runs a Herdr agent fleet from a daemon. Its code and architecture were not adopted; only the lessons that coding-policy's rules did not already state.

- **A guard is tested in both directions** (`rules/testing-standards.md` Coverage). A new or changed shipped or CI check that decides pass or fail ships with one input it must reject and one it must accept; a test's own assertions are not guards, or the rule would recurse. A guard run only on the input it was written for may reject nothing, or everything. drover's log records a `printf | grep -q` guard under `pipefail` that rejected every input and idled 19 agents for about four hours, and a budget check that read an expired banner as live and refused over a hundred dispatches: both had been run only against the case they were written for. The onboard-repo preflight in #21, which can never pass its `codex-auth` check, is the same class here.
- **Tests that cannot fail** (`rules/testing-standards.md` Assertions). Four bullets: a test that never runs the code under test, or observes none of its outcomes, is documentation — a raised error, crash or timeout counts as an observed outcome, so a no-throw smoke test is a test; a product decision is asserted as a literal, not recomputed by the code that makes it; a grep of the code's own source guards a name, not behavior; a run of zero tests is a failure, so the count is checked, not the exit code alone. Reading a manifest or config file to check it against another artifact is not a source grep — that file is the artifact under test.
- **Prove the fix fires** (`rules/verify-before-done.md` Scope of Proof). A bug fix or new guard shows its new test failing with the fix reverted, then passing restored. A test written alongside a fix often passes on the old code too. PRs #20 and #24 already did this by hand; the rule makes it the expectation.

### Not changed

The audit after these edits found the Python suites already honour the zero-test bullet — `unittest.main` exits 5 on "NO TESTS RAN" and `scripts/run-tests.sh` counts it as a failure — but the shell harnesses each print their own summary and exit 0 on zero cases. Enforcing a count there needs a shared summary contract across every harness and is tracked separately.

## 0.7.7 — 2026-09-30

### Fixed

Advisories deferred from the upstream 0.3.232 sync review (#4), tracked in #6. Each was read against the current tree first: the forgeable delivery receipt and the symlink-following untracked read were already closed in 0.7.3.

- **A relaunch retry re-proves the pane.** After a late `agent_name_taken`, `start_after_release` waited for the name again and started, without checking that the pane still held only its archived shell. `launch.holds_only_shell`, the check the first start already follows, now also gates each retry; a pane something else occupied during the second wait is refused with no further start sent.
- **A Grok attachment marker is stripped only with attachment evidence.** `prompt_matches` removed a trailing `[Image #N]` from any Grok prompt, so a transcript holding the dispatched text followed by that literal passed recovery with no attachment behind it. `prompt_evidence` now returns the prompt with whether its own user group carried an image chunk or an `image_compressed` row, and the marker is stripped only then. Evidence from an earlier turn does not carry forward.
- **An attachment-metadata row is validated before it is skipped.** `source_prompt` serves the ordinary recovery path, where `grok_clear_identity` never runs, and it skipped any `image_compressed` row unchecked; a forged one between two text chunks joined them into the expected prompt. The row now needs the identity parser's method, a well-formed session equal to the recovery's own, and an object envelope, or the transcript is refused.
- **A malformed assignment role reads as no usable state.** A persisted row with an unhashable `role` raised `TypeError` — out of `load_state_checked` through the specialist validator's membership test when it carried `requirements`, and out of `role_counts` at planning when it did not. The loader rejects a non-string role on every row first, so the file is preserved and reported.
- **A snapshot worker absent from `config.json` is excluded from every role.** `selection_constraints` applied the exclusion only where the role carried specialist requirements, so a stale snapshot could rank a ghost agent for developer, reviewer or tester and only `apply` refused it.
- **Trigger coverage counts only planned consultation roles.** `detect-triggers --roles developer` with a requirements file naming an unseated `advisor` marked a fired trigger addressed. With `--roles`, a requirement covers a trigger only when its role is in that list; without `--roles` the reading is unchanged.
- **A partition's `schema_version` must be an integer.** `true` passed the `== 1` comparison.
- **`poll-pr-reviews.sh` validates the PR number and passes it as a GraphQL variable.** The number was interpolated into the query text unvalidated. Owner, repo and number now travel as `-f`/`-F` variables against a `$pr: Int!` query, and `main` refuses a non-positive-integer number with exit 2 before any call — `-F` would otherwise read a file for an `@`-prefixed value. The failed-fetch diagnostic points at the GraphQL `reviewRequests` read the code performs, not the REST endpoint that omits bots.
- `state-schema.md` states that new checkpoints are written at version 3 and version-1 rows migrate to 2; the paragraph said "version 2" while the collection table beside it was correct.

### Testing

- `test_poll_pr_reviews.sh`'s `gh api graphql` mock returned a pre-shaped login array for any call. It now checks the query's field selection and variables, builds a raw GraphQL response, and runs the production `--jq` filter over it, so a wrong selection reads every lane unrequested in the suite too.
- `test_compose_briefs.sh` covers the `brief-specialist.md` fallback for advisor, investigator and architect, a role's own template winning over it, and a non-consultation role getting no fallback.

### Not changed

- The worktree-containment advisory against `hooks/stop-handoff-hygiene.sh` (`base..refs/heads/<branch>` instead of `HEAD`) is declined. A linked worktree with a branch checked out has a symbolic `HEAD`, so both spellings resolve to one commit; a branch ref moved underneath it leaves the index behind the new commit, which `git status --porcelain` reports and the same function already reads as `dirty`.
- The accepted-defect issue reference on the `stop` diagnosis changes the `diagnoses` record and is tracked on its own.

## 0.7.6 — 2026-09-29

### Fixed

- **A refused developer brief can be moved to another provider.** `rules/agent-team-operation.md` Dispatch Safety mandates moving a refused brief unchanged to one other provider, and the refusal machinery shipped upstream in jbaruch/coding-policy 0.3.210 honoured that for the reviewer and tester. The developer could not be moved at all: nothing marked the refused row, so `validate_fix_history` counted it as a completed attempt and demanded fix `N+1` while the move gate demanded `N`, and an initial brief (fix round `null`) hit "already has a developer assignment; do not reset its counter". Upstream's own suites covered refusal moves only through the two roles the developer validator ignores, so the gap shipped green. The count is now derived rather than stored: `developer_attempts` filters the task's applied developer assignments by the `assignment_index` each refused dispatch records, and `confirmed_fix` reads that list — the refused assignment row is never rewritten, relabelled or removed, and stays in the audit history exactly as it landed. `confirmed_fix` takes the recovery store as a required argument so a caller cannot silently fall back to counting refused attempts; `validate_fix_history`, `validate_work`, `checkpoint`, `diagnose`, `authorize_plan`, `task_statuses`, the historical importer and the role-clear recovery all pass it. State validation accepts two applied developer rows in one `(task, fix_round)` slot only when the later row's already-validated `refusal_move.from` names the refused earlier one, so an unexplained duplicate is still "a correction number was consumed twice"; `_validate_refusals` runs before that check so the move's shape is proven before it is relied on. `validate_context_mode` refuses `--retain-context` and `--no-clear` on a replacement — the brief moves to a provider with no prior context — and skips the early-fix fresh-handoff requirement the move itself answers. `apply --dry-run` now runs the same fix-accounting gate as the send it rehearses, so a rehearsal cannot report a dispatch the real send would refuse.
- **A reviewed attempt cannot be relabelled as refused.** A recorded review proves the dispatch delivered its report; a refusal asserts none arrived. Recording either against a dispatch that already carries the other is now refused. Without this, the freed correction number of the refusal accounting could have expanded a spent budget. Reading stays tolerant: earlier releases allowed the pair and the store schema is unchanged, so rejecting such a ledger would strand its owner with no usable prior state (`rules/stateful-artifacts.md` Hints, Not Authority). A stored row holding both counts as a spent attempt instead — the conservative direction, and the only one that cannot expand a budget. One predicate, `bore_work`, carries that reading everywhere it matters: the derived count, the preceding-attempt lookup that demands a blocking review before the next approved correction, and the shared-slot allowance, so a legacy row cannot slip past a gate by looking refused to one reader and spent to another. The new-refusal guard sits after the idempotent replay, so re-recording a receipt such a ledger already holds still replays as `record_refusal` documents.

### Testing

- `tests/test_developer_refusal.py` drives five refusal workflows end to end through the real CLI — initial development (fix round `null`) and fix rounds 1, 4 and 5, plus an operator-authorized third dispatch at fix round 2 — with the owner, planner, supervision and retrospective gates all live and only Herdr's process transport faked. Each workflow refuses a resend to the refusing provider, a reuse of the refused attempt's report path, a reworded brief, `--retain-context` and `--no-clear`, checking that none of them writes state; then moves the unchanged brief, replays both the original and the replacement, and confirms the second independent refusal stops the line. All five fail on the pre-fix tree with the exact error from the issue.

## 0.7.5 — 2026-09-29

### Fixed

- **Reject unusable foreground process IDs.** Matched Herdr worker processes now require a positive integer PID, excluding booleans, before argument lookup, launch verification or restart can continue. Missing and malformed IDs produce an actionable structured error instead of a `KeyError` or an invalid termination target. Regression cases cover missing, null, boolean, nonpositive and non-integer IDs with and without supplied arguments, plus executable-path matching. The standup skill also drops its deferred explanatory clause from issue #3.

## 0.7.4 — 2026-09-29

### Fixed

- **`stop-handoff-hygiene` blocks on ShellCheck warnings and errors only.** An info-level SC2012 in an edited script previously blocked handoff. The hook now separates one GCC-format diagnostic run by severity: warnings and errors block, while info/style notes reach stderr even when a warning also blocks. Engine failures still block. Real-engine SC2012 coverage checks ShellCheck's `note` token. The diagnostics rule and README describe the split; authors still fix or inline-suppress notes before the unchanged zero-findings CI gate.

## 0.7.3 — 2026-09-28

### Fixed

- **Contain untracked trigger evidence.** The detector opens each path component through a held directory descriptor and rejects symlinks, including internal links, and nonregular leaves before reading. Nonblocking opens prevent FIFO hangs. UTF-8 lines, binary-file handling and Git ignore scope remain intact. This closes leaf and ancestor replacement paths that could quote outside content in CLI evidence; hardlinks remain ordinary filesystem entries.
- **Validate complete delivery receipts.** New specialist assessments require the successful wait receipt's five fields, exact worker and report, supported lifecycle state, nonnegative integer elapsed time excluding booleans, and absence of reason or stall fields even when null. Genuine working and blocked-flicker deliveries remain valid. Exact owner-recovered evidence, historical assessments and idempotent retries retain their prior behavior.

## 0.7.2 — 2026-09-23

### Changed

- **Architecture decision:** [ADR 0001](docs/adr/0001-python-execution-with-uv.md) records the uv runner choice, bootstrap and runtime-hook exceptions, installation authorization, and staged entry-point migration.
- **Herdr invocation validation accepts uv-managed Python and rejects ambient Python.** The standup command retains an explicit interpreter under `uv run`, and the existing command-block guard checks its quoted plugin path and no-download form. Negative fixtures cover direct `python3`, missing download protection, and unquoted paths; a valid Bash block prevents those tests from passing only on the separate missing-Bash check.
- **Python execution through `uv`.** `rules/dependency-management.md` now requires agents to use `uv run` for repository scripts and tests, with declared Python requirements and locked third-party dependencies. Project commands keep their project environment; standalone scripts avoid inheriting unrelated projects. Missing `uv` is a visible setup error, and the existing installation-consent rule also covers implicit Python downloads. Standard-library-only bootstrap scripts and runtime hooks may use an existing interpreter only when their owning README documents the entry point and reason. The policy applies immediately to agent invocations; existing developer and CI entry points migrate when their execution path changes. The development test command and standup renderer invocation use uv. The README documents the two hook exceptions and records the remaining entry-point migration, keeping installed runtime behavior and CI workflow changes in their own follow-up. Command semantics were checked against [uv's script guide](https://docs.astral.sh/uv/guides/scripts/) and [project command guide](https://docs.astral.sh/uv/concepts/projects/run/).

## 0.7.0 — 2026-09-23

### Added

- **`rules/work-tracking.md` and the `beans-prime` hook.** Viktor tracks work with [beans](https://github.com/hmans/beans), an agentic-first issue tracker that stores issues as Markdown under `.beans/`, in five repos so far, wired three different ways: a native Claude Code SessionStart hook running `beans prime`, a CLAUDE.md line telling the agent to run it first, or nothing. The plugin now does it once for every agent Tessl configures: `hooks/beans-prime.sh` finds `.beans.yml` upward from the session directory, runs `beans prime`, and injects the CLI's own usage guide as context (no `Session-start status` marker: the payload is instructions, not a status to relay), warning with the install step when the CLI is absent and staying silent outside a beans repo. The rule carries the discipline the guide implies: a bean per task, found or created before the work and kept current during it; beans replace every in-session todo list; completion needs an empty checklist and a `## Summary of Changes`; scrapping needs `## Reasons for Scrapping`; the bean file ships in the same commit as the code and the PR body names it; `beans archive` only on request; etags for concurrent updates. Boy-scout follow-ups become beans in a beans repo; the Herdr task ledger stays the lead's separate round evidence. The hook is registered in both the Tessl manifest and the Codex-native `hooks/hooks.json` through the #8 adapter. The `beans prime` output captured on 2026-09-23 from beans 0.4.2 is the reference this rule was written against.

## 0.6.0 — 2026-09-23

### Added

- **`rules/architecture-decisions.md`.** A change that alters the architecture — a dependency adopted or dropped, a contract or schema shape, a storage or messaging choice, a module boundary, a deployment topology, a security model — ships an Architecture Decision Record in `docs/adr/NNNN-<title>.md` in the same PR, with Title, Status, Date, Context, Decision, Consequences. Records are immutable: a reversed decision is a new ADR that supersedes the old one. Viktor's substitute for the "update docs when code changes" guardrail in the Vibe Engineering with OpenAI Codex tutorial (Jason Liu's nine-line AGENTS.md list): what he wants captured is the decision, not a prose mirror of the code.
- **Decompose Before Building in `rules/cross-boundary-changes.md`.** A multi-component task is built one component at a time in dependency order, each shown working before the next starts, with the whole map in context. The tutorial's central point, that "vibe engineering" means methodically building subcomponents rather than one-shotting the whole and that a one-shot success is luck, which engineering does not rely on.
- **Mocking limits in `rules/testing-standards.md`.** Mock at the process boundary only; a test whose mocks outnumber its assertions tests the mocks; replacing an in-process collaborator with a mock needs the user's stated permission. From the same nine-line list ("avoid heavily mocking tests without user permission"). The rest of that list was already covered: file-scoped staging (0.4.0), lint before commit, type-check before merge, affected tests per change. The ported Herdr suites predate the rule and patch internal collaborators in 22 files; bringing them under it is tracked in https://github.com/gAmUssA/coding-policy/issues/11.

## 0.5.0 — 2026-09-17

### Added

- **Native Codex plugin packaging.** `.codex-plugin/plugin.json` exposes the existing four skills as `gamussa-coding-policy`, distinct from the Cyberdyne demo plugin named `coding-policy`. `hooks/hooks.json` registers the original SessionStart and Stop hooks. The SessionStart adapter reads the Tessl manifest's rule list, identifies always-on and conditional rules for the agent to read, maps co-shipped Tessl script references to the installed Codex root, and translates portable hook output to Codex's native context envelope. The rule bodies, skill files, and existing hook scripts stay shared across both installation paths.
- **Codex installation and verification instructions.** Personal marketplace entries are appended without replacing existing entries; hooks require the host's trust review and a new thread. Herdr's policy resolver falls back to the native Codex index and release skill when Tessl artifacts are absent, preserving local-then-global Tessl precedence. The boundary tests cover installed paths with spaces, rule scopes, invalid input, missing files, path containment, context translation, child failures and timeouts, and agreement between the two manifests and hook registrations. Codex and Tessl versions advance together.

### Fixed

- **Codex hook timeouts terminate the process group.** Killing only the immediate Bash wrapper left foreground `tessl` or `git` descendants running after a reported timeout. The adapter now starts each translated hook in a separate POSIX session and kills the group before draining output. A real-descendant pipe test checks that timeout cleanup releases inherited output streams.
- **The test runner's empty-tree error on macOS Bash 3.2.** Nested command-substitution quoting expanded the `{sh,py}` suffix into two arguments and emitted two JSON objects. Building the error message before escaping keeps the promised single JSON result; the existing empty-tree test covers it.

## 0.4.0 — 2026-09-17

### Added

- **`rules/cross-boundary-changes.md`.** A change that touches a shared contract is mapped before it is edited: the producer, each consumer, the contract, and the verification command per boundary, stated in a few lines before the first edit. Compatibility is resolved explicitly, with a staged migration preferred when consumers deploy separately; conflicting instruction files are cited on both sides rather than silently resolved; one coherent change at a time, narrow tests first, every unverified boundary reported with its consequence. Ported from the `multi-module-changes` skill in [cyberdyne-systemz/coding-policy](https://github.com/cyberdyne-systemz/coding-policy), Viktor's own smaller Codex-plugin policy, which had the one idea this plugin lacked.
- **PR body: Change / Verification / Policy and risks.** The release skill's Step 2 template replaces Summary plus a Test-plan checklist with the three sections the cyberdyne `pr-template.md` carries: the concrete trigger and before/after behavior; each exact command with its observed result and every check not run named as such; the rule names, compatibility impact, and remaining limits. A repo's own `.github/pull_request_template.md` still wins.
- **Provenance honesty in `rules/verify-before-done.md`.** Never invent a PR URL, CI result, run id, or registry state; a local draft is never "the PR" and a prepared fixture is labelled prepared; an approval, auth, or network failure is reported as that failure, never as a policy rejection. From the cyberdyne `prepare-pr` skill and workflow policy.
- **Stage only the intended files.** `rules/commit-conventions.md` One Change Per Commit now says it at the staging step: inspect `git status` first, and unrelated uncommitted work stays out of the commit.

Not ported from the same repo: the read-only MCP policy server and the Codex manifest (Tessl already installs the rules into every agent's context, Codex included), the prepare-only draft mode (it contradicts `rules/ship-on-green.md`), and the hooks-guide-while-branch-protection-enforces disclaimer (the release contract already treats CI and the reviewer verdict as the gate).

## 0.3.0 — 2026-09-15

### Added

- **Herdr fleet synced to upstream 0.3.232.** Twenty-seven upstream releases in five days, taken wholesale into `skills/herdr-teamlead`, `skills/herdr-standup`, `rules/agent-team-operation.md`, and the Herdr hooks, with our five local reconciliations re-applied on top (report-file Phase 2 reviews, the release worker's worktree-only Step 7, no AI disclosure in briefs, full reference paths, and the standup prose trims). What arrived, in the order upstream shipped it: an on-demand specialist bench (UX/product, accessibility, investigator, architect, security, performance/reliability, documentation) with capability and contribution based staffing; a planner that refuses a field it could not have ranked; an open decision or blocker on a task that stops further dispatch on that task; provider refusals recorded, moved once unchanged, then stopped; `prune-worktrees.sh` run before provisioning and after the merge; an exhausted fix allowance that goes to the investigator and then to the judge in a second, diagnosis mode returning `DIAGNOSIS` / `REMEDY: continue | restructure | stop` / `BOUND` / `ASSESSMENT` / `EVIDENCE` / `UNVERIFIED`, with a remedy ladder that only descends; five composition triggers detected mechanically by `teamlead detect-triggers` from the round's diff against `.herdr/triggers.json`; a stall outcome in `wait-report.sh` (report absent, status terminal, budget spent) with the stalled worktree classified as evidence; review partitions validated by `teamlead validate-partition`; a task-owned fixture root carve-out; judge dispatches that declare adjudication or diagnosis mode; and the ledger and recovery fixes from #436 through #442.
- **This repo's trigger declaration.** `.herdr/triggers.json` names the package roots, trust boundaries (workflows, hooks, rules, the Herdr scripts and Python, the reviewer templates, the release scripts), CLI surfaces, and user docs the detector classifies a round against. It is `.tesslignore`d: consumers write their own.
- **`review_unrequested` in the pre-merge watch.** `poll-pr-reviews.sh` reports `requested` per reviewer lane from GraphQL (the REST endpoint omits bot reviewers), and `watch-pr-reviews.sh` ends at once with `review_unrequested` when Copilot has no verdict at the head and no pending request, naming the request command instead of spending its budget. `rules/ci-safety.md` Always Watch CI now separates the merge decision's blocking watch from a non-merging stage's single snapshot, and resolves a reviewer's arrival by how it is triggered. From upstream #369.
- **Judge-Accepted Defect Carve-Out in `rules/review-severity.md`.** A `stop` diagnosis may ship the clean scope with the remaining blocking finding recorded as a tracked accepted defect, every other gate held. From upstream #407.
- **`scripts/tests/test_source_index.py`.** The manifest's `rules` array, the maintainer index's `@`-imports, and `rules/*.md` on disk must agree, and every tracked Python file must sit under a pyright include. Adapted from upstream #368 to accept directory includes, which this repo uses.

### Fixed

- **Two untracked-file blind spots in the synced upstream code.** The handoff hook's cleanliness reads ran `git status --porcelain` without `--untracked-files=all`, so a checkout configured with `status.showUntrackedFiles=no` could read a worktree holding untracked work as clean and list it for removal; every cleanliness read now passes the flag, as `prune-worktrees.sh` already did. `teamlead validate-partition` without `--head` read `git diff` alone, which excludes untracked files, so a partition could pass while a new file sat unowned; the working-tree path now folds `git ls-files --others --exclude-standard` into the changed set, as trigger detection does. Both caught by the policy review on #4 and worth offering upstream.
- **`prune-worktrees.sh` re-reads the tip before removing a worktree.** A commit landing after the ancestry check left a now-unmerged checkout to `git worktree remove`; the compare-and-delete protected only the branch. The tip is re-read immediately before the removal and a moved branch keeps its worktree with reason `moved`, judged again on the next run. From the policy review on #4.
- **A stalled worker's older unpushed history is not its work.** `wait-report.sh --worktree` classified a clean checkout as `unpushed_commits` whenever any unpushed commit existed, including commits that predate the recorded dispatch base, so an untouched assignment was routed into completed-work recovery instead of the retryable `no_work` Stalled Workers prescribes. With a base, the dispatch's own range decides first, and unpushed evidence is scoped to it (`dispatch_unpushed_commits`); without a base the classifier reads as before. From the policy review on #4.
- **A developer's specialty no longer covers a fired trigger.** `teamlead detect-triggers` read the specialty of every planned assignment as consultation coverage, so a developer seated with `specialty: security` marked a fired security trigger addressed with no consultation and no staffing decision. Coverage now counts the advisor, investigator and architect seats alone. The round-flow re-entry text also routes a spent remedy through Step 12's exhaustion workflow, a fresh checkpoint and investigator assessment after the latest attempt, before the next diagnosis, as Fix Loops requires. Both from the policy review on #4.
- **Fixture-root carve-out rationale moved here.** `rules/agent-team-operation.md` Writers and Checkouts states the fixture-root exception's applicability condition without its rationale: a tool that resolves its configuration from filesystem ancestors, given a fixture under the home-based reports directory, walks up to the operator's own project file and initializes that project instead of the fixture's, which is what happened upstream in #367.
- **The handoff hook judges containment against fully qualified refs.** With short names, a tag named like the worker's branch won the resolution and read as zero commits ahead of the default branch, listing an unmerged checkout for removal; a local ref named `origin/main` could shadow the default the same way. The hook now resolves `refs/remotes/origin/<default>` and `refs/heads/<branch>` in full. From the policy review on #4.
- **The handoff hook sees every spent worktree.** A worktree that is clean and holds nothing the default branch lacks is reported removable whether or not its branch was ever pushed; dirty, unmerged, locked, and detached worktrees reach the operator on stderr with their reason and are never listed for removal. The supervision Stop hook no longer writes bytecode into the installed plugin. From upstream #433 and #385.

## 0.2.0 — 2026-09-09

### Added

- **The Herdr fleet, ported wholesale from upstream 0.3.205.** `skills/herdr-teamlead`, `skills/herdr-standup`, `rules/agent-team-operation.md`, `rules/stateful-artifacts.md`, and the `herdr-team-status` (SessionStart) and `herdr-supervision-stop` (Stop) hooks arrive as Baruch shipped them on 2026-09-09, re-namespaced to the `gamussa/coding-policy` mount path. This is the whole protocol he built over four days and sixteen releases: three rotating roles plus a pinned judge, headroom-driven assignment, reports as files with the `REPORT: <path>` marker, internal reviewer and tester passes on the pushed SHA before the PR opens, a five-round fix allowance with retained context for rounds 1 to 3 and a fresh worker after, the judge's `RULING` / `ACTION` / `UNVERIFIED` deliverable, a lead-owned task ledger that separates delivered reports from accepted work and completed tasks, a persistent attention queue, daily and pre-transition retrospectives, lead handoff stows, fleet supervision with an exact-session Stop gate, and verified YOLO relaunches with tier qualification. The 0.1.0 decision to leave this layer out is reversed on the strength of that protocol; the Python under `skills/herdr-teamlead/teamlead/` and its 40-odd suites come along because the protocol is only enforceable through them. Standalone sessions (no `HERDR_ENV`) are untouched: the rule's first section says none of it applies there.
- **GitHub tag/asset publication verification.** `skills/release/verify-github-release.sh` confirms a tag-triggered release the way `verify-publish-landed.sh` confirms a Tessl publish: the resolved run concluded `success` AND a published, non-draft release exists at the exact tag with every asset retrievable. `resolve-publish-run.sh` takes an optional fifth `ref` argument so a tag run, whose `headBranch` is the tag name, resolves through the same four-fact binding. `rules/ci-safety.md` Always Watch CI and the release skill's Steps 3 and 7 now key the confirmation on the publication, not the package: a repo that publishes on both channels owes both confirmations, and neither substitutes for the other. Motivated by upstream #371/#374, where a main-only lookup missed a tag run and a Tessl-only confirmation was applied to a repo that no longer published through Tessl.
- **Imported-tree carve-out in `rules/language-diagnostics.md`.** The port brings the first Python into this repo, and pyright's strict mode reports 16,102 findings on it while standard reports zero. Adopting on a Dirty Tree now says explicitly how a tree the project's configured level has never checked enters the gate: at the engine's default level with zero findings, no rule switched off, no file excluded, the strict-level count recorded in the importing PR, and the adoption filed as an issue (#2) that follows the existing config / fix / CI-gate sequence. Every other lowering of a configured level stays blanket silencing. Raised by the policy review on #1, which read the config diff as a repository-wide suppression.
- **Herdr bootstrap carve-out in `rules/script-delegation.md`.** The Herdr skills' command blocks open with a two-line `CP` resolver (project-local plugin, then `$HOME`) before invoking a co-shipped script. That inline branch is the one sanctioned exception to Scripts Are Real Files, bounded by five preconditions and checked by `skills/herdr-teamlead/tests/test_skill_invocations.sh`.

### Fixed

- **`stop-handoff-hygiene` on stock macOS Bash 3.2 and inside Python projects.** Empty-array expansions under `set -u` no longer abort the hook when the repo has no gone branches or linked worktrees. Pyright now runs with the project's own interpreter (`VIRTUAL_ENV`, then `.venv`, then `venv`) and prefers that environment's pyright, so a changed file's imports resolve against the project's dependencies instead of a global engine; nested worktree calls resolve from the repository root. Findings, including missing imports, stay blocking. Both from upstream #351.
- **Two contradictions in the upstream Herdr briefs.** The reviewer brief's Mode B told the worker to post a GitHub COMMENT review on a PR that, by the Review Before PR sequence, does not exist yet; the report file is now the Phase 2 review, and the COMMENT form applies only when a PR already exists for the branch. The release brief sent the worker through the release skill's Step 7 unadapted, including the base-checkout fast-forward and `git worktree remove` that Writers and Checkouts forbids a worker to run; the brief now runs the merge and publication verification from the worktree and leaves the local cleanup to the lead. `rules/agent-team-operation.md` Review Before PR, `COMMON.md`, and `round-flow.md` say the same thing. Both caught by the policy review on #1.
- **`check-git-sync` inside a Herdr worker pane.** A worker in a linked worktree is told to report the drift, not to sync the shared checkout it is forbidden to touch; the lead's own session still gets the fast-forward or rebase advice.

## 0.1.0 — 2026-09-07

### Added

- **Initial release.** A fork-in-spirit of [jbaruch/coding-policy](https://github.com/jbaruch/coding-policy), rebuilt for Viktor Gamov's agents. The language-agnostic code rules, the autonomous-shipping discipline, the session hooks, the Codex policy reviewer, and the release skill are ported; the Herdr multi-agent layer, the fleet reviewer App, the auto-bump publish pipeline, and the skill-review gate are not.
- **24 rules.** Ten code-quality rules (commits, sync-before-work, testing, error handling, dependencies, file hygiene, CI safety, secrets, formatting, language diagnostics), eleven agent-behavior rules (boy-scout, ship-on-green, response-clarity, worktree isolation, review severity, reviewer-feedback reading, external-repo default-deny, hook-action reporting, verify-before-done, environment-changes, demo-readiness), and three plugin-authoring rules (script delegation, skill authoring, context artifacts).
- **Stack defaults.** `testing-standards`, `code-formatting`, and `language-diagnostics` name the tools to reach for on JVM (Kotlin/Java), Swift, TypeScript, and Python projects that have none configured. An existing project's configured tool always wins.
- **Three new rules Baruch's set does not carry.** `verify-before-done`: "done" means a shown passing run, never "should work". `environment-changes`: no machine-level installs or new project dependencies without stating them first; CI-runner installs are exempt. `demo-readiness`: conference-talk and workshop repos run top to bottom from a fresh clone with one command, a documented reset, and an offline-capable default path. `commit-conventions` additionally forbids AI attribution trailers in commits and PRs.
- **Manual versioning instead of auto-bump.** Every PR that changes shipped content bumps the manifest version and writes the CHANGELOG heading itself; `scripts/check-version-bump.sh` fails the PR when the manifest is not ahead of the registry or the heading is missing. `publish.yml` publishes the manifest version as-is on merge. This trades Baruch's registry-aware auto-bump plus stamp step for one deterministic gate and no bot commits on `main`.
- **Hooks.** `check-git-sync`, `check-policy-freshness`, and `check-tessl-latest` at `SessionStart` (informative, `Session-start status — ` marker); `stop-handoff-hygiene` at `Stop` for Claude Code and Codex (blocks once on leftover merged branches, orphaned worktrees, or diagnostics findings in the changed set).
- **Skills.** `release` (PR, Codex policy review plus advisory Copilot, watch, merge, cleanup, publish confirmation) and `onboard-repo` (install the plugin at `latest`, scaffold the per-repo Codex reviewer workflow that reads rules from a checkout of this repo, set the `CODEX_AUTH_JSON` secret, open the PR).
