# Rex Suggest Keeps a Seated Role on Its Held Kind

## Status

accepted

## Date

2026-12-06

## Context

ADR 0043 made `suggest` rank kinds by the live seats held, leaving the queried role's own worker out of the count. Wiring `suggest` before every `spawn` step exposed two gaps. A seated role's rerun reported its own kind as unused. Counting that seat instead moved the rerun's pick to another kind, and `spawn` reconnects only to the held kind and refuses another with `role_taken`, so the repeated step after `not_ready` failed. PR #155 first recorded the own-seat clause by editing ADR 0043 in place; this record replaces that edit, and ADR 0043 is back to its original text with only its status changed. Options: drop the own seat from the count; have the step reuse the held agent without `suggest`; make `suggest` itself return the held kind for a seated role.

## Decision

- Every live worker counts as a seat, the queried role's own included.
- A role already seated gets its held kind as `pick`, with `seated: true` and a `note`. The note names `team down --task <t> --role <r>` as the only way to change the kind.
- `--avoid` and eligibility never move the pick of a seated role. A held kind that is avoided or no longer eligible stays the pick, its reason is in the `note`, and it is not listed in `excluded`.
- `candidates` keep the least-used-first order; the held kind is added last when it is not otherwise eligible.
- Everything else in ADR 0043 stands: exclusions, rotation, advice only, live seats only.

## Consequences

- The repeated spawn step after `not_ready` reconnects instead of failing.
- A lead who wants a different kind for a seated role must `down` it first, which needs a saved retrospective.
- Seat history is still not kept; a schema bump would be needed to persist it.
