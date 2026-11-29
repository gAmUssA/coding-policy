# Exhausted Loop

The sequence behind `skills/rex-teamlead/SKILL.md` Step 20. Every worker here
is read-only: it spawns with `--read-only` and `--ref <candidate>` from an agent
kind other than the developer's. `<cmd>` below is
`bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh`.

## Names

`<n>` is the number of recorded `diagnoses` in `<cmd> status --task <task>`,
plus one. Each diagnosis uses a fresh pair: `spec-investigator-<n>` assesses,
`judge-<n>` rules. A role is never reused for a later candidate; its checkout
stays at the commit it started at.

- `spec-investigator-<n>` answers why the loop does not converge: a reproduction, a causal assessment, a discriminating experiment. It gathers evidence and decides nothing
- `judge-<n>` rules on that assessment and never investigates from scratch
- `spec-<topic>` is any other specialist consultation (security, architecture, documentation, UX); `diagnose` ignores it

## Sequence

1. `<cmd> spawn --task <task> --role spec-investigator-<n> --agent <other-kind> --ref <candidate> --read-only`
2. Fill `skills/rex-teamlead/templates/brief-specialist.md` with the question "why is this loop not converging, and what must change", then `<cmd> assign --task <task> --role spec-investigator-<n> --brief <file>`
3. `<cmd> wait --task <task> --role spec-investigator-<n>`; once `delivered`, read its report in full
4. `<cmd> spawn --task <task> --role judge-<n> --agent <other-kind> --ref <candidate> --read-only`
5. Fill `skills/rex-teamlead/templates/brief-judge.md` with the task, the candidate, the investigator report path, the open findings and the `diagnoses` from `status`; then `<cmd> assign --task <task> --role judge-<n> --brief <file>`
6. `<cmd> wait --task <task> --role judge-<n>`; once `delivered`, read its report in full
7. `<cmd> diagnose --task <task> --role judge-<n> --assessment spec-investigator-<n> --candidate <candidate>`; a repeated call returns the recorded ruling with `replayed: true`

## After a Remedy

Fill `skills/rex-teamlead/templates/brief-remedy.md` with the open findings, the judge report path, the `remedy`, the `bound` and, for `restructure`, the structural change from the judge's numbered reasons. Send it through SKILL.md Step 6 with `--fix`. After the new candidate passes Step 8 through Step 19 and `assign --fix` answers `fix_exhausted` again, run this sequence again with the next `<n>`.

## Errors

- `checkout_moved` or `candidate_mismatch` — both workers are tied to a commit that is no longer the candidate
- Run `<cmd> down --task <task> --role judge-<n>` and `<cmd> down --task <task> --role spec-investigator-<n>`
- For `candidate_mismatch`, restart SKILL.md at Step 8; for `checkout_moved`, run the sequence again from step 1 with the same `<n>`
- `review_mismatch`, `no_verdict`, `assessment_mismatch`, `bound_invalid`, `ladder_backwards`, `rung_spent` or `progress_missing` — send `judge-<n>` one correction brief naming the error through `assign`, `wait`, then `diagnose`
- `replay_mismatch` — the ruling is already recorded: act on `status`'s `diagnoses` instead of running `diagnose` again
- `not_delivered` — `wait` for the named role, then `diagnose`
- `assessment_stale` — assign `spec-investigator-<n>` a fresh assessment through `assign` and `wait`, read it, send `judge-<n>` a correction brief citing it through `assign` and `wait`, then `diagnose`
- `not_dispatched` — assign each role the error names through `assign` and `wait`, then `diagnose`
- `not_exhausted` — send the developer its next fix round through SKILL.md Step 6 with `--fix`
- `fix_stopped` or `diagnoses_spent` — tell the operator the remaining blocking findings
- For those two codes, run the SKILL.md Step 21 closure command and finish without proceeding to Step 22
