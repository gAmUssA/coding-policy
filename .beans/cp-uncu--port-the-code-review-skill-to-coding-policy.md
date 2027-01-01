---
# cp-uncu
title: Port the code-review skill to Coding Policy
status: completed
type: feature
priority: normal
created_at: 2027-01-01T15:51:02Z
updated_at: 2027-01-01T16:44:50Z
---

Adapt eamodio/code-review-skill to the plugin, preserve attribution and integrate with existing review and release rules.

- [x] Map the upstream workflow, helper and tests onto the policy.
- [x] Port the review skill and supporting files with the license and provenance.
- [x] Exercise real review scenarios and the failure paths of the port.
- [x] Check registration, packaged skill layouts and project tests.

## Integration

Source [eamodio/code-review-skill](https://github.com/eamodio/code-review-skill/tree/a51bad7dcfd3624a961650e78a0ffd28848f2a12), MIT. Keep review judgment in the invoking agent. The portable helper handles local scope, trusted review instructions and result selection. Review remains separate from the Rex and release gates. Native and ACR indexes distribute the same files. Validate with isolated Git fixtures, the repository runner, ACR installs and the release watcher.

## Evidence

Twenty-three CLI tests passed. Disposable repositories covered net staged, unstaged and untracked changes, direct directory reviews, history, default-branch checks, denied reads, symlinks, protected findings and partial reports. Deliberately failing cases caught a flag abbreviation that enabled fixes, a new repo without HEAD and a remote URL outside a checkout.

Read PR #279 through GitHub and inspected its patch. A synthetic draft pinned to 85448c49 mapped a deletion and addition at line 23 to opposite sides, kept context at line 22 inline and put line 1 in the body. No review was posted. GitLab number and URL handling was exercised with fixtures. glab is unavailable locally.

A regression case caught a comment request that required a head ID too early. Local selection now works without the head. Preparing a GitHub payload still requires it. The installed skill used the default-branch rules in a disposable repo with modified local guidance and left the index, branch and edits untouched.

The skill validator, plugin checks and ACR verification passed. Separate consumers exercised Claude Code, Codex, Copilot, Cursor, Grok and Antigravity layouts. All 61 local suites passed. No settings, CI workflows, review gates or agent profiles changed.

## Summary of Changes

Added the code-review skill, five references, portable plan and selection commands, tests and the MIT notice. Registered it for ACR and native clients. [ADR 0082](../docs/adr/0082-portable-code-review.md) explains the solo execution model. Review defaults to local findings. Fixing and posting require explicit user intent.

## PR #283

- [x] Resolve numeric Git and PR ambiguity, improve selection errors and align the explicit-action wording.

On this repository `6762572` resolved to a Git commit but the original planner picked a GitHub request. The corrected planner stops with disambiguation options. Explicit `#6762572` resolves as a PR and the full object ID with `^0` resolves as a commit. The action flag, JSON diagnostics and numeric-target tests all passed. The helper is executable.

- [x] Honor direct audits of source directories named build or vendor while preserving exclusions below the target.

A fixture reproduced the empty plan for build/ before the correction. The new test covers explicit build/ and vendor/lib/ roots, a named generated file, nested noise, denied paths and the repository-wide exclusion. Finding selection and GitHub draft formatting now live in a separate pure module. The hosted Linux log on the prior head confirmed discovery, and the README declares Python 3.11+.

- [x] Protect numeric file and directory targets and give useful Git errors without exposing raw provider text.

The numeric file and directory fixtures now stop before planning a PR. Explicit paths, PRs and MRs remain distinct. A simulated ownership failure exercises a safe diagnostic that suppresses the private part of Git stderr.
