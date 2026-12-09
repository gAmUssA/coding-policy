# Rex Team Status at Session Start

## Status

superseded by 0052

## Date

2026-12-07

## Context

The removed Herdr layer (ADR 0045) named every live team worker and its state at
session start. Rex has `status` and `standup` per task and a records-only `board`
(ADR 0046), so a new lead session learned nothing about running rounds until it
asked. `rexlead` is being rewritten, and its state read migrates records.

## Decision

Add a SessionStart child, `hooks/rex-team-status.sh`, that reads every task
record as a non-owner and asks Rex which workers' tabs are live and their program
status. It lives beside the hooks, outside `rexlead`, and writes nothing. A state
older than the latest assignment, or one Rex does not answer for, is `unknown`.
All `rex` calls share the child's session-start deadline. Worker terminals and
portable sessions, which carry no Rex variables, get nothing.

## Consequences

A session in any Rex terminal sees every live worker, whichever repo or lead
started it. The reader reads the current record version only, so a record
schema bump must update it; its test fails until then. ADR 0046's board still
reads records only.
