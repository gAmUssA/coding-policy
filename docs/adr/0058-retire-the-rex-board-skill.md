# Retire the rex-board Skill and Its Terminal View

## Status

superseded by 0071

## Date

2026-12-10

## Context

[ADR 0046](0046-rex-project-board.md) added `rex-team.sh board`, a read-only JSON snapshot, and two views of it: the `rex-board` skill and the external `watch` view `skills/rex-teamlead/board-view.sh`. Trellis (`gAmUssA/trellis`, 0.1.1) is now the operator's live board: it groups beans by what to do next, follows each agent's Rex status per bean, reads the usage strip from this board's JSON, and starts rounds through `rex-team.sh`.

Options considered:

- Keep both views. Two read-only boards, one of them a pager over text, for one operator.
- Add live status to `board` (#182, scrapped). It would change ADR 0046's records-only rule to duplicate what Trellis shows.
- Retire the skill and the pager; keep the JSON.

## Decision

- `skills/rex-board`, `skills/rex-teamlead/board-view.sh` and their tests are removed, with the Terminal View section of `skills/rex-teamlead/references/board.md`.
- `rex-team.sh board` and its JSON contract stay, as the interface Trellis reads. ADR 0046's board, stage rules, settings and usage section stand.
- The `rules/script-delegation.md` carve-out for `board-view.sh` is removed with its only script.
- This supersedes the part of ADR 0046 that adds the `rex-board` skill and the `watch` terminal view.

## Consequences

- A repository's operator reads rounds in Trellis; `team board` still prints a recorded-stage table for a lead that wants one.
- A consumer that installed the skill loses it: this is a major release, and `tessl update --force` or a reinstall applies it.
- One fewer script, one fewer rule exception, and no `watch` or `less` prerequisite.
