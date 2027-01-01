---
# cp-dewl
title: Package an on-demand CI audit for GitHub Actions
status: completed
type: feature
priority: normal
created_at: 2027-01-01T04:45:07Z
updated_at: 2027-01-01T05:15:15Z
---

Apply the approach measured in cp-49hy on request without adding work to routine releases. The skill should read timing evidence, identify repeated checks and coverage risks, and rank up to three changes with clearly marked estimates.

- [x] Build a metadata-only GitHub collector with explicit scope, job timings and failure accounting.
- [x] Verify the collector against fixtures and live read-only data, including incomplete responses.
- [x] Write the skill, register it and verify installed copies.
- [x] Run it on the delivered CI changes and check the numbers against Actions.

## Evidence

The same metadata-only command on a 50-run pull request sample returned 49 timed successes. An independent calculation from the saved audit and GitHub run 53089954514 matched count, median (238s), p90 (273s) and median runner minutes (10.15). On 33 push runs of publish.yml it found 32 successes and one failed Publish step. No workflow was triggered by the command.

The collector and documentation passed quick_validate, both Pyright versions and eleven command-line tests. Separate ACR consumers verified native skill layouts for Codex, Claude Code, Copilot, Cursor, Grok and Antigravity. A realized helper reported the same 273s for #280 as its GitHub Actions record.

[ADR 0081](../docs/adr/0081-on-demand-ci-audit.md) records the opt-in scope and timing assumptions.

On PR #281 the collector measured the 180s Tests run and the 201s publish rehearsal. After merge, the detailed report for [run 53092633272](https://github.com/gAmUssA/coding-policy/actions/runs/53092633272) matched all five job IDs and durations, with 220s for the workflow and 8.95 unweighted runner minutes. The earlier 18-run baseline was 612s from merge. This individual release took 223s from merge. No repeatability claim rests on one observation.

## Summary of Changes

Added the on-demand ci-audit skill, a bounded GitHub metadata reader and command tests. Detailed mode provides the job intervals needed for comparisons. The normal release path does not invoke this skill. Registered the skill in the native and ACR indexes and linked the guide from the README.
