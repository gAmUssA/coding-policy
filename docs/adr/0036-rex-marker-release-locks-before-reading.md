# Rex Marker Release Locks Before Reading

## Status

accepted

## Date

2026-11-30

## Context

ADR 0035 read another task's record raw, classified its version, and only then tried that task's lock to migrate an older one. A busy lock left an already-read, unmigrated record behind. Issue #128 records the reading of the Migration Policy that the owner may retain the marker on a busy lock only when it did not read the record.

Options considered:

- **Read first, lock to migrate (ADR 0035).** Reads a record it may then leave unmigrated.
- **Block on the lock before reading.** Restores the deadlock between two concurrent `down` calls.
- **Try the lock first, then read, validate and migrate under it.** A busy lock means the record was never read.

## Decision

Everything in ADR 0035 stands except the order of lock and read:

- `down` tries each other task's lock without waiting before it opens the record, and holds it through the read, the validation and any migration.
- A busy lock keeps the marker with a warning that names the file and says it was not read.
- The record is migrated by the owner's `Store.load` while the lock is held.

## Consequences

- Easier: no record is ever read and left in an older shape by this path.
- Harder: any command holding another task's lock, of any schema version, keeps the marker for one more `down`.
- Later work must honor: a lock taken while other locks are held is tried, never waited for, and taken before the read it protects.
