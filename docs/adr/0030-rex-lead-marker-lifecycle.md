# Rex Lead Marker Lifecycle and Unreadable Stop Input

## Status

accepted

## Date

2026-11-30

## Context

ADR 0029 made the lead marker `leads/<session id>` the positive proof a failure-path hold requires, and said a marker is never removed. Reviews of #115 raised two things (issue #116): a marker that outlives its round gates later standalone work, and `up` wrote it before it had succeeded and failed outright when the marker could not be written. Codex also asked that an unreadable Stop input produce a structured hold rather than an allow.

Options considered:

- **Keep markers forever.** A stale marker holds a terminal that has since gone back to standalone work whenever the gate itself fails.
- **Expire by age.** A clock decides, and a long round loses its marker.
- **Remove it when the last round the terminal leads has no workers.** `down` of every worker already ends a round.
- **Hold on an unreadable Stop input.** Without the Stop JSON there is no `stop_hook_active` to read, so the hold would repeat on every stop and wedge the handoff.

## Decision

Everything in ADR 0029 stands except its marker lifecycle:

- `up` writes the marker only after it has succeeded. A marker it cannot write is a warning on stderr, never a failure.
- A `down` that leaves a task with no workers removes this terminal's marker, unless another record bound to the terminal still has workers, is of a version this plugin does not read, or cannot be read; `spawn` writes the marker again, so a terminal that leads workers is always marked.
- Writing and removing the marker run under a per-session lock; a removal that fails is a warning on stderr, never a failed `down`; a record of a readable version but of a shape this plugin does not accept keeps the marker.
- An unreadable Stop input still allows the stop, with a warning: holding it would never end. This answers Codex's finding with a stated reason instead of a hold.

## Amendment (2026-11-30, issue #118)

Not a changed decision, a closed gap in how it is applied: before removing the marker `down` validates every other record with the shared validator, keeps the marker for any that is malformed or of an unread version, and keeps it for a record that still lists workers only when Rex confirms one of those blocks is live. Rex unable to answer keeps the marker. The warnings go to the stream `main` hands the team.

## Consequences

- Easier: a lead that closes its round stops being a lead for the gate's failure paths.
- Harder: a lead that never runs `down` keeps its marker, and is held once, at most, when the gate itself fails.
- Later work must honor: the marker stays versioned and read exactly; a new reader of it checks its version.
