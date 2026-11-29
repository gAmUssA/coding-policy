# Rex Marker Release Reads Live State

## Status

superseded by 0035

## Date

2026-11-30

## Context

ADR 0030 let `down` remove the lead marker unless another record bound to the terminal still listed workers, judging from the recorded workers and a partial shape check. Issue #118 (Codex's review of #117) found two gaps: a record the check does not fully validate can still permit the removal, and a stored worker list is a last-seen snapshot, so a dead session or a vanished worker keeps the marker for later standalone work.

Options considered:

- **Keep ADR 0030's rule.** Stale and malformed records decide the marker.
- **Load each other record through the owner path.** That migrates older records, which takes the other task's lock while this `down` holds its own task lock and the marker lock; another command that holds that task's lock and wants the marker lock waits on the first: a deadlock.
- **Read other records without migrating them, validate them, and ask Rex.** No second task lock is taken.

## Decision

Everything in ADR 0030 stands except how `down` decides to remove the marker:

- It reads every other task record directly, under the marker lock only, and never migrates one.
- A record that cannot be read, is of a `schema_version` this plugin does not read, is malformed by the shared record validator, or names another task than its file keeps the marker, with a warning that names the file.
- A record of a version before leads existed (below 7) has no `lead_session` and is never this terminal's round.
- A record bound to this terminal that lists workers keeps the marker only when Rex confirms one of those worker blocks is live. Rex unable to answer keeps it, with a warning. A gone session or gone blocks do not keep it.
- Warnings go to the stream `main` hands the team, and the tests assert them.

## Consequences

- Easier: a closed round stops marking the terminal even when its record still lists workers.
- Harder: `down` asks Rex once per other round bound to the terminal.
- Later work must honor: a new reader of other records here stays read-only and keeps the lock order task lock, then marker lock.
