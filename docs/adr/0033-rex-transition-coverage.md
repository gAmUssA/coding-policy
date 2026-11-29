# Rex Transition Coverage

## Status

accepted

## Date

2026-11-30

## Context

ADR 0032 made a due retrospective advice. Herdr's contract also gates the transition: a worker leaves the team only after a retrospective covers its work, so lessons are written while the evidence is still recorded. Closing a Rex worker removes its assignments and fix rounds from the record, which the retrospective digest counts.

Options considered:

- **Advice only.** A lead that skips it loses the evidence silently.
- **Store per-worker coverage in each retrospective.** Needs a schema bump and migration.
- **Compute coverage from timestamps already recorded.** Each retrospective has `at`, each assignment has `sent_at`.

## Decision

- `down` refuses with `retro_required`, closing nothing, when a named worker has an assignment and no intact retrospective was saved at or after its latest `sent_at`.
- Intact means the file exists, hashes to its record, and carries a readable `schema_version`.
- One retrospective covers every worker whose latest assignment predates it. A worker with no assignment is exempt.
- The skill runs Step 21 before each `down` of an assigned worker, mid-round or at the end.
- The record shape is unchanged.

## Consequences

- Easier: the retrospective digest always counts the work of the workers being closed.
- Harder: each reviewer or tester loop needs a retrospective before its `down`, one per transition batch.
- Later work must honor: a retrospective is the only way past `retro_required`; there is no bypass flag.
