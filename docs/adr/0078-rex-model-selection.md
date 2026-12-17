# Match Rex effort flags and oversight to the selected model

## Status

accepted

## Date

2026-12-17

## Context

Copilot Fusion selects a tier with a different flag and scale from individual models. Local Pi developers need independent scrutiny without another round of dispatches. Passing all existing effort levels through unchanged can send unsupported options. Adding another reviewer increases the number of handoffs for each fix.

## Decision

Keep the existing model and effort fields. For Copilot model `fusion` map an explicit effort to `--fusion-tier` and accept only `standard`, `high` or `max`. Require high or max for judge and architect roles. Other models keep their existing flags.

For a local Pi developer use the existing independent reviewer and tester. Select named frontier models at high effort or above for both on every candidate. Keep the existing attempt limit. Pi remains developer-only under [ADR 0038](0038-rex-seats-pi-as-developer-only.md).

## Consequences

There is no extra worker or change to the task record. A Pi candidate waits when suitable reviewers are unavailable. A CLI startup event can establish which model was selected. A quota refusal still leaves the review incomplete.
