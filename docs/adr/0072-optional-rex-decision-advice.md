# Optional advice on overlapping Rex findings

## Status

accepted

## Date

2026-12-16

## Context

A reviewer and tester sometimes describe one defect differently. Calling a judge for every report adds latency and risks widening the repair. Grouping by ID alone misses new descriptions. Sending full worker reports outside the machine would disclose project details.

## Decision

Retain the lead's evidence check in ADR 0071. Offer one optional System One choice for an ambiguous pair on one candidate. Use a separate stateless script with a redacted criterion and two symptoms. Clef and Decider use loopback. Hosted Jev needs explicit per-pair authorization. Leave the integration off by default. Never fail over automatically.

## Consequences

All three models share one request format. The lead must redact input and verify any proposed grouping. Uncertain or unavailable answers leave findings separate. No model controls the record, verdicts, repair allowance or release. Measure false matches, abstentions and latency on labeled examples before considering a default.
