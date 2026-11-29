# Rex Marker Release Migrates By Try-Lock

## Status

accepted

## Date

2026-11-30

## Context

ADR 0031 let `down` read other task records without migrating them, because a blocking second task lock risks a deadlock: two concurrent `down` calls on different tasks each hold their own task lock and the marker lock, then each wants the other's. The stateful-artifacts Migration Policy says the owner upgrades and rewrites an older record it reads, and `_release_lead` is part of the owner. Issue #120 records the conflict.

Options considered:

- **Keep reading without migrating.** Leaves the policy gap.
- **Block on the other task's lock.** Restores the deadlock.
- **Try the other task's lock without waiting.** Migrates when free, and does nothing unsafe when busy.

## Decision

Everything in ADR 0031 and ADR 0030 stands except how `down` reads an older record:

- A record of schema version 7 up to the current one is loaded through the owner's migration (`Store.load` with `wait=False`) before it decides the marker, then used as migrated.
- The other task's lock is only tried. A busy lock keeps the marker with a warning telling the operator to run `team down` again once the other command finishes, and leaves the record untouched.
- A migration that fails keeps the marker with a warning.
- A record from before leads existed (below 7) is never this terminal's round and is skipped without migrating.

## Consequences

- Easier: every record the owner reads for a decision is current, so later code reads one shape.
- Harder: `down` can keep a marker for one more command when another command holds the older record.
- Later work must honor: a lock taken while another lock is held is tried, never waited for.
