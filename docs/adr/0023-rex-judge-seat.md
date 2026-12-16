# Rex Judge Seat and Specialist Roles

## Status

superseded by 0071

## Date

2026-11-28

## Context

ADR 0019 slice 4. Herdr diagnoses an exhausted fix loop through a pinned judge that rules on an investigator's assessment, bounds the next attempts and descends a ladder of remedies. Rex capped the loop and stopped for the operator, with no override.

Options considered:

- **Port Herdr's judge planner, tier pinning and ledger.** Tiers and the ledger are slices 7 and 5; the planner exists to seat a worker by usage headroom.
- **Roles and one recording command.** A judge and an investigator are read-only workers with recognized role names; `diagnose` binds the judge's ruling to the candidate, the cited assessment and the dispatch.
- **Leave specialists to the lead's judgment.** A `spec-<topic>` role is a read-only worker already; only the investigator role gains meaning here.

## Decision

- `judge` and `judge-<n>` rule; `spec-investigator` and `spec-investigator-<n>` assess; any `spec-<topic>` consults. All spawn read-only from an agent kind other than the developer's.
- `team diagnose` records a ruling only at an exhausted allowance. The judge's report carries `reviewed:`, `remedy:`, `bound:` and `assessment:`; the assessment is the current delivered investigator report, assigned after the developer's latest attempt.
- The ladder is continue, restructure, stop; a rung repeats once with `progress:`; `stop` is terminal; a task takes five diagnoses; a bound is 1 to 5 and never clamped.
- A repeated `diagnose` of a recorded report returns the ruling again, so a lost answer is recoverable. The reader refuses a diagnosis sequence that runs the ladder backwards, repeats a rung twice, follows a `stop` or exceeds five.
- A non-stop bound adds to the allowance; `stop` makes `assign --fix` answer `fix_stopped`. The task record is `schema_version` 4 with `diagnoses`.
- `stop` ships nothing by itself: the lead reports to the operator, and any release over a remaining defect follows `rules/review-severity.md` Judge-Accepted Defect Carve-Out.

## Consequences

- Easier: an exhausted loop has a bounded, recorded way forward instead of a dead end.
- Harder: three more workers in a round; the judge holds no usage tier until slice 7.
- Later work must honor: slice 5 records diagnoses in the ledger; adjudication mode and `blocked` rulings are not covered here.
