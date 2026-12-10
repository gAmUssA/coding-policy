# Rex Project Board

## Status

superseded by 0058

## Date

2026-12-07

## Context

Issue #164 asks for one board per project over every Rex team round, first as a terminal
view in a Rex tab and later as a local web page from the same data. Task records keep no
current stage, no live worker state and, after `down`, no workers at all; only the ledger,
attention and retrospectives survive. A record's `repo` may be a linked worktree. Projects
differ in how they name and group stages. Options considered: persisting a stage in the
record, deriving it from live Rex queries, a full-screen TUI, and a derived read-only
snapshot with a plain-text projection.

## Decision

Add `board`, a read-only command that derives each task's stage from its record alone,
never migrating, locking or writing, and groups tasks by the main checkout that
`git worktree list` names. As a non-owner reader it reads only the current record
`schema_version`; an older record is `unknown` until its owner migrates it. One unusable
record or settings file degrades only its own row or project. The board emits versioned
JSON with a plain-text `markdown` projection no wider than `--width`; the terminal view is
external `watch` running `skills/rex-teamlead/board-view.sh`, which renders that projection
at the pane's width and pages it, not a TUI. The operator reaches the board through its own
read-only `rex-board` skill, an action router kept apart from the sequential `rex-teamlead`
round workflow; the code and its references stay under `skills/rex-teamlead`.
Each repository's operator-authored `.rex-team/board.json`, read from the main checkout's
working copy, renames, reorders and combines the six fixed stages into display columns and
defines nothing else. Unknown stays unknown. Contracts: `skills/rex-teamlead/state-schema.md`
Board and `skills/rex-teamlead/references/board-settings.md`. This complements ADRs 0016,
0024 and 0028.

## Consequences

The board adds no record field and no ledger event, so it cannot drift from a stored stage.
Every record schema bump turns older records into `unknown` rows until the owner runs on
them (`team status --task <task>`), and the board never derives a stage from an older shape. Its stages are last recorded activity, not live state: a
closed round shows as unknown, and `gate` reports recorded evidence, not a release decision.
A web page later consumes the same JSON and escapes for HTML itself. New semantic stages,
per-command checks, release evidence and backlog need a later settings version, which must
keep reading version 1. Board tabs live in the operator's project session, outside
`team-<task>` sessions, and the board never manages them.
