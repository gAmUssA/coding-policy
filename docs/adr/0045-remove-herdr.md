# Remove the Herdr Team Layer

## Status

accepted

## Date

2026-12-07

## Context

Rex has its own team runtime, report delivery, judge diagnoses, ledger, attention,
supervision and standup. The deprecated Herdr skills retain a second team
contract, adapter and hook registrations. The dependency audit found no surviving
runtime importing Herdr code. Keeping compatibility would preserve an unused
team mode and its maintenance cost.

## Decision

Remove the Herdr skills, adapter, hooks, configuration and dedicated evals in a
major release. Keep two modes: standalone and Rex team round. Retarget mixed
evals to Rex and preserve Rex worker protections against shared-checkout sync
and worktree cleanup. Keep the accepted-defect exception tied to Rex's recorded
`diagnose` result; a `stop` still ends that round, and reduced scope requires a
separate operator-authorized plan.

This supersedes ADRs 0004, 0005, 0007, 0009, 0011, 0012, 0013, 0015 and 0019.
Their Herdr decisions retire; ADRs governing surviving cross-agent hooks,
execution, diagnostics and Rex capabilities remain in force.

## Consequences

Consumers use `rex-teamlead` for team work, including standup and saved attention.
Herdr commands, report protocols and the Rex-to-Herdr adapter are unavailable.
Existing Herdr state is not migrated or deleted from consumer machines; a new
Rex round owns a separate record. Future team work extends Rex alone. Historical
ADRs and released changelog entries retain their original text.
