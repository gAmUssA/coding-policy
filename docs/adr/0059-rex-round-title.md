# A Rex Round Carries a Title in Its Worker Tabs

## Status

accepted

## Date

2026-12-10

## Context

A worker tab is named `<role> · <agent>[ · <suffix>]`. Trellis shows a bean's title on that worker's tab, and the label has no field for it. The session name stays `team-<task>`. The shell tab `up` creates stays `shell · <repo>`.

Options considered:

- Put the title in the session name. Trellis reads the worker tab.
- Encode the title in the role. A role is an identifier (`dev`, `review`).
- Store `title` on the task record and prefix the worker tab when it is set.

## Decision

- `up --task <id> --repo <path> [--title <text>]` stores `title` on the task record. The field is a string or null. Schema goes from 13 to 14. The bump is additive.
- `--title` is optional. After trimming it is one line of 1 to 80 characters with no control characters. Anything else is exit 2 `usage_error`, and the message names that limit. The stored value is the trimmed string.
- A repeated `up --title` replaces `title`. A repeated `up` without `--title` leaves it. The first `up` with none stores null.
- `spawn`, `assign`, `wait` and `check` name the tab `<title> · <role> · <agent>[ · <suffix>]` when `title` is a non-empty string, and keep the old label when it is null.
- `board` adds `title` (string or null) on each `tasks[]` entry. The board's own `schema_version` stays 1. A row the board cannot use carries `title` null.
- The owner gives a record below 14 `title: null`. A `title` field on a record below 14 is `state_corrupt`.
- `hooks/stop-handoff-hygiene.sh` raises `LIVE_RECORD_SCHEMA` to 14 with `SCHEMA_VERSION`.

## Consequences

- Trellis can pass a bean title to `up --title` and read it back on the worker tab.
- A round opened before this version migrates to a null title and keeps its old tab labels.
- A record at 13 that already carries `title` is refused until that field is removed.
- The Stop gate still accepts schema 7 through 14 and does not require `title`. The session-start reader still accepts only the current version. Markers still accept 1 through the current version.
- Board readers gain one field and no new board schema.
