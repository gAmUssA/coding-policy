# 0051 — Caller outputs and closing a task's Rex session

## Status

accepted

## Date

2026-12-08

## Context

A program that drives the team lead, such as a terminal dashboard, needs a worker's pane to jump to and needs to know which Rex session a closed round leaves behind. `status` reported neither and `down` closes only worker tabs. The operator asked that empty team sessions be closed. Nothing proves a remaining shell is idle, and `rex session kill` ends every program in the session.

## Decision

- `status` reports each worker's recorded `block`.
- `down` reports the task's `session` and `workers_left`; it closes no session.
- The lead offers the operator the empty session to close and runs `rex session kill` only on their yes.

## Consequences

- Callers can jump to a worker and close their own sessions.
- These fields are part of the command contract: later changes keep them or version them.
- Automatic closing needs a reliable idle signal first (issue #180).
