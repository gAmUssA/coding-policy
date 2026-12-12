---
# cp-ayrr
title: 'release: wait for Codex only where policy review is enabled'
status: todo
type: feature
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:26:17Z
updated_at: 2026-12-12T02:27:30Z
---

A small fix in an owned repo with ordinary CI should merge when its checks pass. A configured policy reviewer still owes a verdict on the current head.

## Evidence

- rule: ship-on-green, Green Gate Is the Approval. `skills/release/poll-pr-reviews.sh:441` always sets Codex expected. `skills/release/review-lanes.sh:56-59` treats it as a gate. `skills/release/watch-pr-reviews.sh:140,167-173` separately requires a nonempty Codex state. Changing only one flag leaves the wait intact.
- In a stubbed gh run, a clean mergeable PR with a passing test and no reviewer ended at `pending_at_budget`. The same head with a marked Codex COMMENTED returned `ready`. The production budget is 900 seconds at line 66. The existing test at `skills/release/tests/test_watch_pr_reviews.sh:175-186` assumes universal enrollment.
- rule: ci-safety, Always Watch CI. `skills/release/SKILL.md:77,103` assumes installation and suggests repairing credentials even in repos that never enrolled.

## Acceptance

- [ ] Determine enrollment from trusted repo settings or workflow configuration. Honor the onboarding PR adding the reviewer. A missing check, a PR deleting the workflow, or failed discovery cannot silently disable an existing gate.
- [ ] Make poll and watch use the same decision. Test a passing CI-only PR with no bot, an enrolled PR missing its verdict, a stale verdict and an active change request. Keep reading feedback from every reviewer.
- [ ] For a small fix in an owned repo with no CI or reviewer, accept relevant passing local checks for this head only after confirming no required gates. An empty or failed checks query alone proves nothing. Treat pending checks as pending.
- [ ] Update the release instructions and review lane contract together. No new per-repo config should be needed for the usual case.

From the solo workflow review cp-lfkf at 23349d9.

Defensive test only. A simulated gh pr checks returning pending JSON with exit 8 produced ci.status none and ready when Codex had posted (poll-pr-reviews.sh:345-356). Pending JSON with exit 0 correctly stayed pending. The [gh 2.106.1 JSON exporter](https://github.com/cli/cli/blob/v2.106.1/pkg/cmd/pr/checks/checks.go#L171-L178) returns before the normal status handling. The simulation does not establish a live failure. Do not interpret an unexpected nonzero exit as proof of no required checks.
