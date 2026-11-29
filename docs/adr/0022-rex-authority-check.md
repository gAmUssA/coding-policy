# Rex Authority Check

## Status

accepted

## Date

2026-11-28

## Context

ADR 0019 slice 3. Herdr verifies, through `verify-authority.sh`, that the operator owns a repository before a worker writes in it; a repository the operator does not own stays read-only without per-action permission (`rules/external-repo-contributions.md`). A Rex round had no such check.

Options considered:

- **Call Herdr's script.** ADR 0016 forbids code shared with the Herdr skills, which are removed in 2.0.0.
- **Copy the script into `skills/rex-teamlead`.** A second shell implementation of the same verdict, with its own test harness.
- **A `team authority` command in the Rex owner module.** Reads the task's `origin`, calls `gh`, shares the Rex tests' process-boundary fake.

## Decision

- `team authority --task` derives `owner/repo` from the task repository's github.com `origin` push URLs (every configured one; two different repositories answer `authority_failed`) and reports `viewer_login`, `owner_login`, `owner_type`, `viewer_permission`, `namespace_owner` and `authorized`.
- Ownership is the viewer's own namespace, or an organization they administer with an active membership; a pending invitation is not ownership. Write permission is reported and never decides.
- A repository with no github.com `origin` answers `no_remote`; a `gh` that is absent, logged out or unanswering answers `authority_failed`. Neither is a verdict, and neither is permission.
- An owner type other than `User` or `Organization`, or a membership answer without a known state and role, is `authority_failed`.
- A `gh` call that does not answer within `GH_TIMEOUT_SEC` answers `authority_failed`; a git failure other than a missing `origin` keeps `git_failed`.
- A non-member's `HTTP 404` from the membership lookup is the answer `false`; every other failure is `authority_failed`.
- The skill gains Step 3, which stops the round on anything but `authorized: true` unless a permission source `rules/external-repo-contributions.md` recognizes names the repository and the action.

## Consequences

- Easier: a Rex round cannot silently write in a repository the operator does not own.
- Harder: every round needs a logged-in `gh`; the lead is five steps longer by this slice's end and every later step number moved by one.
- Later work must honor: slice 5 records the verdict in the task ledger; this slice records nothing.
