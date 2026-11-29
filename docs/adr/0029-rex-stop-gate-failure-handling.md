# Rex Stop Gate Failure Handling

## Status

superseded by 0030

## Date

2026-11-30

## Context

ADR 0027 let the shell wrapper of `hooks/rex-team-stop.sh` warn and allow the stop when `python3` was missing or the evaluator exited non-zero, and held a Rex terminal once only for failures the evaluator itself caught. Codex's review of #110 read the wrapper paths as a check that cannot reach a verdict passing, and Claude's noted that the once-hold applied to workers too, which carry `REX_SESSION` but are never leads (issue #111).

Options considered:

- **Keep the wrapper allow-only.** A lead whose gate cannot run stops freely.
- **Hold every failing stop.** A wedged handoff on every machine without Python.
- **Hold a Rex lead once, from the wrapper too.** The next stop in the chain is allowed, so it cannot wedge.

## Decision

Everything in ADR 0027 stands except its wrapper clause:

- `team up` writes a marker `leads/<session id>` (the line `schema_version: 1`) beside the task records when it runs in a Rex terminal. `REX_SESSION` alone marks nothing (`rules/agent-team-operation.md`), so every failure-path hold requires the marker.
- When `python3` is missing or exits non-zero, the wrapper holds a terminal that has the marker once, with a structured block naming the failure, built without Python. `stop_hook_active` allows the next stop, and any other terminal is allowed with a warning.
- A terminal with `REX_TEAM_ROLE` set is a Rex worker and is never held, by the wrapper or the gate.
- The evaluator's unreadable-record hold and its catch-all follow the same rule: a marked lead only.

## Consequences

- Easier: a lead whose gate is broken is told once instead of finishing a round unattended; workers never receive lead instructions.
- Harder: a lead whose `up` ran before this change has no marker until it runs `up` again, so its failure paths allow the stop as before.
- Still open by design: the gate reads stored state and does not ask Rex whether a worker has since recovered, so a recovered worker still holds the lead until its report is delivered or a newer note is stowed.
