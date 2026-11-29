# Exhausted Loop

The sequence behind SKILL.md Step 20. Every worker here is read-only: it
spawns with `--read-only` from `<other-kind>`, an agent kind other than the
developer's, and a role the commands below recognize.

## Roles

- `spec-investigator` or `spec-investigator-<n>` — answers why the loop does not converge: a reproduction, a causal assessment, a discriminating experiment. It gathers evidence and decides nothing
- `judge` or `judge-<n>` — rules on the investigator's assessment; it never investigates from scratch
- `spec-<topic>` — any other specialist consultation (security, architecture, documentation, UX); `diagnose` ignores it

## Sequence

1. Spawn `spec-investigator` with `spawn --read-only --ref <candidate>`; fill `templates/brief-specialist.md` and send it with `assign`
2. `wait` for it; read its report in full
3. Spawn `judge` the same way; fill `templates/brief-judge.md` with the task, the candidate, the investigator's report path and the open findings, and send it with `assign`
4. `wait` for it; read its report in full
5. Run `diagnose`; its JSON gives `remedy`, `bound`, `allowance`, `diagnoses`

## Contract

`rex-team.sh diagnose` is the script's contract; `skills/rex-teamlead/rexlead/team.py` carries the named constants (`LADDER`, `BOUND_CEILING`, `MAX_DIAGNOSES`) and `skills/rex-teamlead/state-schema.md` Diagnoses the record.
The judge's report carries one line each of `reviewed:`, `remedy:`, `bound:` and `assessment:`, and `progress:` when it repeats a rung.
A refused `diagnose` names its fix in the error message; send the judge one correction brief and run it again.
