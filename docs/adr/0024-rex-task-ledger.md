# Rex Task Ledger

## Status

accepted

## Date

2026-11-29

## Context

ADR 0019 slice 5. The Herdr lead keeps a task ledger as round evidence owned by the lead, so the pull request can state what was verified. A Rex round recorded each answer in a different place or nowhere: `authority` recorded nothing, `verdict` and `package` were read-only, and only the latest `check` per worker survived.

Options considered:

- **Port Herdr's ledger with acceptance tracking and recovery rows.** Those rows reconcile unknown pane sends; Rex deliveries are nonce-bound.
- **Reconstruct the evidence from reports and the record at release time.** The lead derives it again each round and a missing report loses it.
- **One list in the task record, appended as each command answers.**

## Decision

- The task record is `schema_version` 5 with a required `ledger` list.
- `authority`, `check`, `package` and `verdict` append one entry each when they reach an answer; a refused or unanswered command appends nothing, and a fact already in the ledger is not added again.
- Each entry names its event and exactly that event's fields, validated by the reader.
- `team ledger` prints the entries and the recorded diagnoses; the release step puts them in the pull request body.

## Consequences

- Easier: the pull request body states the round's evidence from one command, and the record survives a `down` of the workers.
- Harder: `authority`, `verdict` and `package` now write the record.
- Later work must honor: slice 6 builds working memory and attention on this ledger; a new event adds a `LEDGER_EVENTS` shape and a schema bump.
