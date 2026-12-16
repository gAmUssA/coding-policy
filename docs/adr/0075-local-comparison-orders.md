# Compare ambiguous findings locally in both orders

## Status

accepted

## Date

2026-12-16

## Context

The four-way prompt from ADR 0072 rarely recognizes duplicates on historical reports. On 25 labeled pairs, the yes/no prompt identified five duplicates with Liquid and seven with Decider in both orders. Decider also grouped a distinct pair in one order. This is exploratory evidence from related examples.

## Decision

Extend ADR 0072 with explicit local duplicate modes. Ask the same question in each order and defer unless both agree at the confidence threshold. Prefer Liquid for the first opt-in comparison. Use Decider only as a separately requested second opinion. For hosted visual comparisons require scoped approval of both screenshots and both orders.

## Consequences

A comparison costs two requests. Keep existing four-way modes compatible. No automatic provider fallback, gate changes or new repair attempts. If the runner is absent or the two results disagree, the lead proceeds with separate findings.
