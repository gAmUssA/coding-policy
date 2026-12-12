# 0068 — Track changes and substantial investigations

## Status

accepted

## Date

2026-12-12

## Context

[ADR 0053](0053-track-work-with-beans.md) gives tasks a durable record. Applying it to quick local questions creates files for answers the user can get by reading one source line. Tracking only code changes would lose reproducible diagnoses.

## Decision

This supersedes ADR 0053. Keep its repository setup, CLI ownership of the format, backlog exception, packaging exclusions and GitHub issue links. Keep issue discussion on GitHub and link the issue from its bean with the `gh-<number>` tag.

In a Beans repository, reuse or create a bean for each change and for an investigation that calls for diagnosis, reproduction or durable findings. An ordinary local lookup leaves the tracker untouched. Respect explicit read-only limits. Commit findings alone for a standalone investigation and commit the bean with its code for a change.

## Consequences

Local answers leave no tracker history. An agent that moves from lookup to diagnosis starts tracking at that boundary. The hook supplies the CLI command reference and leaves task scope to the policy. Closing a linked issue still requires completing or scrapping its bean.
