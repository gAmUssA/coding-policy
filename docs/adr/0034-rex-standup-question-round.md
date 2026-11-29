# Rex Standup Question Round

## Status

accepted

## Date

2026-11-30

## Context

Herdr's standup asks each idle worker for four lines (DONE, PLAN, BLOCKED, REPORT) and fills busy workers from the round log. Rex's `standup` printed a table from the record only; ADR 0028 left the question round out.

Options considered:

- **Send the question as an assignment.** Reuses `assign`, but adds a dispatch: it changes fix-round counts, transition coverage and stall classification.
- **Record each question in the task record.** Needs a schema bump for a read-only report.
- **Send a question that records nothing, bound to a nonce file.** The file is the proof of the answer, as for a report.

## Decision

- `standup --ask [--timeout S]` pastes the four-line question to each worker whose live state is `idle` or `done` and waits for each to finish its turn.
- The answer is read from a file named in the question, accepted only with that question's `task-nonce` first line, parsed by label.
- Workers that are busy are never interrupted; they, and any worker whose answer is absent or unparseable, are answered from the record.
- All waits share one `--timeout` budget, a finite number of seconds from 1 to 3600, because the workers answer concurrently.
- Each paste happens under the task lock after a fresh live-state check, so a worker that became busy is not asked.
- A paste or Enter whose delivery cannot be confirmed opens a `delivery_unconfirmed` obligation, as `assign` does; a question that ends the turn `blocked` or in `error` opens that obligation.
- Otherwise nothing is written to the task record: no dispatch, ledger entry or other change.

## Consequences

- Easier: the operator sees what each ready worker says it did and plans, not only counters.
- Harder: `standup --ask` can take up to the timeout for a worker that does not answer.
- Later work must honor: the question is never a dispatch; anything that needs a recorded assignment uses `assign`.
