# Rex Attention and Working Memory

## Status

accepted

## Date

2026-11-29

## Context

ADR 0019 slice 6. The Herdr lead keeps a durable queue of user-facing obligations and a store of lessons and handoff notes, so a replaced lead resumes a round without its conversation. A Rex round surfaced blocked workers, stalls, exhausted allowances, unconfirmed deliveries and `stop` rulings only in command output, which a lead that lost its conversation no longer had.

Options considered:

- **Port Herdr's queue, lifecycle events and lessons store.** An append-only event log with revisions, priorities and evidence kinds, built for several writers and many tasks.
- **Obligations the commands open themselves, plus one stowed note per handoff, in the task record.** The record already is the one store per task.
- **Leave it to the lead's own notes.** Nothing guarantees a lead writes them.

## Decision

- The task record is `schema_version` 6 with required `attention` and `stows` lists.
- `wait`, `assign` and `diagnose` open an obligation when they meet a blocked or errored worker, a stall, an exhausted allowance, an unconfirmed delivery or a `stop` ruling, with a fixed sentence and never a tool's text. An open obligation of the same kind and role is not opened twice.
- `attention` lists the open ones; `resolve` closes one with the lead's words. A resolved obligation never reopens.
- `stow` copies a handoff note into the task's memory directory with its hash; `resume` returns it as a hint and refuses with `memory_unverified` when it changed. The skill tells a reused session to read both first.

## Consequences

- Easier: a replaced lead sees what the operator still owes an answer, and what the last lead meant to do next.
- Harder: `wait`, `assign` and `diagnose` write the record on these outcomes; a priority, a lesson store and obligations the lead opens by hand are not covered here.
- Later work must honor: slice 9's retrospectives read the ledger and attention; a new kind adds to `ATTENTION_KINDS` with a schema bump.
