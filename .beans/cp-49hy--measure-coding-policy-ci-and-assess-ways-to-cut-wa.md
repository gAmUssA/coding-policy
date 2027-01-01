---
# cp-49hy
title: Measure Coding Policy CI and assess ways to cut wait time
status: completed
type: task
priority: normal
created_at: 2027-01-01T04:05:09Z
updated_at: 2027-01-01T04:23:53Z
---

Assess the gBasin CI guide against Coding Policy. Record measurements, coverage constraints and priorities. Investigation only. Leave code, workflows and settings unchanged.

- [x] Measure recent PR and release workflows, separating queues from execution and repeated work.
- [x] Map the actual checks, failures and coverage risks to the guide.
- [x] Rank the first three improvements and identify how to reuse the method in other repos.

## Sample

Read [the guide](https://gist.github.com/gbasin/14e1ca2d909ba4bfd388e09a7a9b11fe) and the stack notes against b4e0cbd. No open issues or PRs at the start. The sample covers Dec 12–27, 2026 UTC. GitHub Actions returned 100 Tests runs (67 PR updates, 33 main pushes), 33 publish workflows and 123 review workflows. Read all 256 job lists and the timing or failure markers from 362 logs. There were 745 executed jobs using 1,577.6 runner minutes. These are wall times summed across jobs, without billing multipliers.

The 11 PR updates without a hosted Codex lane took a median 4m22s and p90 4m41s from workflow creation to the last successful hosted check. Linux tests finished last on 9. The eight merged heads had a further median 40s to merge. This gap includes any outstanding local review. No formal GitHub approvals or merge queue events were recorded over 33 merges.

18 runs published releases. Merge to workflow completion took a median 10m12s and p90 11m05s. Rust took a median 5m57s, then Linux setup through unit tests took 3m42s. The tail after tests took 18s. Publisher startup took 3s at the median and 5s at p90. Percentiles use the nearest rank for p90. Individual medians do not necessarily add up.

## Overlap and gaps

- The 32 matching main and publisher commits had the same Linux suite names and Rust test counts per binary. The three main test jobs used 298.1 runner minutes across those pairs. This is an upper bound on overlapping work, not money saved. On [PR #250](https://github.com/gAmUssA/coding-policy/pull/250) the [main tests](https://github.com/gAmUssA/coding-policy/actions/runs/48945554723) checked b19d659 and the [publisher](https://github.com/gAmUssA/coding-policy/actions/runs/48945554724) checked 7bf6e00. A release commit landed in between. Keep separate checks until exact source, permissions, caches and all coverage agree.
- Seven workflows failed. ShellCheck caught SC2016 after 30s. A publication failed to tag after 576s. Five failures were expired authentication in the retired hosted Codex workflow. One Codex run was cancelled. No second attempts were recorded. This cannot establish a flake rate.
- The PR split and Cargo cache from cp-tjuj are already live. There were 92 cache hits out of 95 split crate jobs. The real timeout tests and the 162-command concurrency case cover behavior that static checks do not prove.
- In a clean disposable export I introduced a type error into each of four Python files under .github/claude-review. The three DiagnosticsScope tests still passed. Local Homebrew Pyright 1.1.414 saw seven files and exited 0. The CI pin 1.1.413 on the same Mac saw all eleven, rejected all four defects and passed on a clean copy. Before upgrading, verify actual file discovery alongside the configuration checks in scripts/tests/test_source_index.py. No hosted mutation run or production edits.

## Ranked experiments

1. **Local release checks.** On Apple Silicon, `bash scripts/run-diagnostics.sh` passed in 13.1s. `uv run --no-project --no-python-downloads --python '>=3.11' bash scripts/run-tests.sh` passed all 59 suites in 586.0s. The guard harness at `scripts/tests/test_run_cargo_tests.sh:132` took 106.2s and the full Rex crate took 106.2s separately. Keep all 760 real tests and replace only the guard fixture after proving the same failures are caught. A temporary, offline Cargo project with unit and integration tests took a median 1.2s across five trials, each exercising passing, all ignored, mixed and failing cases through the real guard. All 20 outcomes matched. Estimate about 100s saved per local run. A hosted timing gain is unlikely because the Linux harness skips this case.
2. **Release time.** In `.github/workflows/publish.yml`, pin the source once within the release concurrency group. Run the cold Rust crate, bootstrap and Linux checks independently at that commit. Only the final job can write, after all three succeed. Keep the tip checks, dispatch rehearsal and release verification. Retain the old path until a queued merge, a failed job and a changed tip are all covered. Replaying the 18 releases with 30–60s added for new jobs gives a modeled 4m40s–5m10s median. Expect some additional setup minutes. This is the largest elapsed-time opportunity.
3. **PR time.** `scripts/run-tests.sh:334` dispatches every suite in sequence. Test two groups after diagnostics, `skills/` and everything else. The historical medians for the longest Linux files were 43.4s for test_watch_pr_reviews.sh and 24.7s for test_bounded_run.sh. Use one inventory and keep all checks for setup errors, missing suites, duplicates, failed tests and zero tests. Keep serial mode. A replay with 30s added and other jobs held fixed gives a 3m31s median for hosted checks and a 48s median paired saving. Compare actual wall time and runner minutes on the same source before rollout.

## Reuse

Make this an optional `ci-audit` skill if a second repository needs it. Read GitHub job and suite timings, separate current and retired review setups, surface existing Rex command times when present and rank three experiments in one Bean. Keep the audit out of normal releases. Require equivalent checks on the same source and explicit approval for CI edits. No extra agent round, blanket file skipping or nightly-only safety checks.

## Summary of Changes

Completed the survey and local probes. Recorded the timing data, interactive comparison and two-page report under `~/.local/share/coding-policy/benchmarks/ci-audit-2027-01-01/`. No code, CI, release rules, test suites or agent settings changed. No CI speedup has been deployed.
