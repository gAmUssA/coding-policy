---
# cp-wcz3
title: Give the OpenCode lead structured reader findings and one self-check
status: completed
type: feature
priority: normal
created_at: 2027-01-01T22:19:24Z
updated_at: 2027-01-01T22:52:58Z
---

Use the two existing readers and one lead. Keep solo unchanged. Compare assisted local proposals with the hardened driver from #287. Include the cancellation diagnostic and test follow-ups from both reviewers.

- [x] Preserve the original failure when cancellation races with exit and prove process cleanup.
- [x] Add structured reader evidence with confidence, including a counterexample or the next check.
- [x] Require one bounded lead verification on assisted proposals and keep human review and project checks authoritative.
- [x] Benchmark identical scoped fixtures on both versions and report all outcomes.
- [x] Verify the CLI, plugin and repository gates.

## Local comparison

Compared the v4.6.1 driver with the structured proposal in `a3e4c61` on an M5 Max. OpenCode 2.5.1 used oMLX and Inkling-2-Mini-oQ4e-mtp for both readers and the lead. Each run used `uv run --no-project --no-python-downloads --python '>=3.11' python -B "$TEAM_DIR/scripts/team.py" propose --helpers` and the same selected files and prompt for each task. No Go requests. Sessions ran sequentially with the two readers in parallel.

Used disposable copies of [three Agent Bench fixtures](https://github.com/gAmUssA/agent-bench/tree/6333c10da7ea0340361fc18f65499b09ec3d3a16/agent-bench/tasks), with prompts limited to one source fix each. I inspected the patches, applied them in isolation, ran the offline tests and reversed them. Public and hidden tests stayed outside the prompts. Incident excludes two checks for new files outside this workflow. Each original fixture failed first.

| Fixture | Checks | v4.6.1 passes | Structured passes | Baseline times, s | Structured times, s |
|---|---:|---:|---:|---|---|
| Incident | 8 | 3/3 | 3/3 | 44.32, 23.15, 29.35 | 36.48, 33.24, 38.38 |
| Booking | 14 | 3/3 | 2/3 | 100.72, 86.35, 61.83 | 95.59, 80.00, 84.42 |
| Kafka | 13 | 0/3 | 1/3 | 207.50, 220.82, 247.16 | 138.11, 120.53, 160.36 |

Both variants passed 6/9 attempts. Five matched pairs passed on both. The median paired time increased by 9.03 seconds. Every structured reader labeled its claim about the faulty input CONFIRMED. The label cannot validate a proposed fix. Keep solo as the default. These small samples do not establish a general speed or quality gain.

Two Kafka proposals per variant failed Java compilation due to a lambda capturing a reassigned local. The remaining baseline Kafka trial returned no usable proposal. One structured booking proposal failed concurrent retries and missing-show handling. A separate follow-up tests a Java language reminder in the same lead call. Retain it only for at least two complete passes in three new attempts. Report those outcomes separately.

## Follow-up result

The extra Java prompt passed 1/3 Kafka trials. One compiled but failed nine of thirteen checks on offset handling (191.49 s), one passed all thirteen (135.62 s), and one produced no patch (300.25 s). Kept the original structured prompt. All 21 fixture trees matched their original staged inputs after scoring.

## Summary of Changes

Added one bounded reader claim with confidence and a check, plus a lead prediction tied to an edited file. Kept the original caller as the only writer. Tested one inference for solo and three for assisted work. Preserved the original reader error on a refused group signal and checked cleanup after parent exit. Documented the contract in ADR 0084.

The retained code passed 20 focused tests each on Python 3.11 and 3.13, three shell checks and all 63 repository suites. Diagnostics, Ruff, ACR lint and validation, manifests, budget and fragment checks passed. Installed a clean snapshot into two disposable projects. ACR checks covered Antigravity, Codex and Grok together and Claude Code, Copilot and Cursor together. Local doctor checks found Inkling. Go used simulated sessions only.
