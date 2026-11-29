# Rex Retrospectives and Standup

## Status

accepted

## Date

2026-11-29

## Context

ADR 0019 slice 9, the last. The Herdr lead saves retrospectives as dated notes with their coverage and path, on a cadence it computes, and `herdr-standup` asks each idle worker for four lines and prints a table. A Rex round kept its evidence in the record but had no saved retrospective and no one-command status for the operator.

Options considered:

- **Port the cadence, transition coverage and the worker question round.** Daily and per-transition coverage and per-worker questions exist because Herdr sessions run unattended for days and workers answer through pane text; Rex rounds are bounded and report through files.
- **A computed digest plus the lead's conclusions, saved once; a standup derived from the record and Rex's live status.**
- **Leave both to the lead's chat.** Nothing survives the conversation.

## Decision

- The task record is `schema_version` 8 with a required `retros` list.
- `team retro --task --note` writes `<id>.md` under the task's retros directory: a digest `team.py` computes from the record, then the lead's conclusions. The file is written once, never overwritten, and recorded with its hash and what the digest counted.
- `team retros` lists them and shows one after checking its hash.
- `team standup` prints one row per worker from the record and Rex's live status, and a fixed-width table; it dispatches, clears and interrupts nothing.
- Rex has no retrospective cadence and no transition coverage: the lead writes one when the round ends, and the skill's Step 22 says so.
- The Stop gate reads every schema version from 7 to the current one, so a bump no longer silences it.

## Consequences

- Easier: the pull request body cites a retrospective whose numbers the lead did not type, and the operator can ask where everyone stands in one command.
- Harder: no scheduled nudge: a round the lead forgets to close has no retrospective.
- With this slice every ADR 0019 slice has landed. The Herdr skills stay frozen and deprecated for removal in 2.0.0; the operator decides that date.
