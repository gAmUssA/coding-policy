# Rex Stall Classification and Fix Allowance

## Status

superseded by 0071

## Date

2026-11-28

## Context

ADR 0019 slice 2. Herdr classifies what a stalled worker left in its checkout and caps a task's fix rounds (default five) before a diagnosis. Rex retried a stall with one correction brief and capped the loop at a prose "three".

Options considered:

- **Port Herdr's `no_work_recovery` and recovery ledgers.** They exist to reconcile unknown pane sends; Rex deliveries are bound to a nonce and a program status, so the machinery has no counterpart.
- **Classify from git, count from dispatches.** Both facts are already in the task record or the checkout.
- **Leave the cap in prose.** The lead can miscount; a script cannot.

## Decision

- `schema_version` 3 adds the optional dispatch `head`, the worktree's `HEAD` at `assign`.
- `wait` adds `stall` when a `done` or `error` worker left no report: `partial_work`, `committed`, `diverged`, `no_work` or `unknown_base` (state-schema.md Stalls and Fix Rounds). A dispatch without `head` establishes nothing.
- `diverged` covers a branch the worker moved off the dispatch's head.
- A writer's fix rounds are the dispatches `assign --fix` marks. `assign --fix` is refused past `FIX_ALLOWANCE` (five, Herdr's default) with `fix_exhausted`; stall resends and check or candidate corrections never spend it. `status` reports `fix_rounds` and `fix_allowance`.

## Consequences

- Easier: the lead routes a stall on evidence, and the allowance cannot be miscounted.
- Harder: the allowance rose from three to five; a lead tuned to three sees more rounds.
- Later work must honor: at an exhausted allowance the lead stops for the operator until slice 4 adds the investigator and judge diagnosis. Retained and fresh developer context at round four, and the correction plan, are not covered here.
