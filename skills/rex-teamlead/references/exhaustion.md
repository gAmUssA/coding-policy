# Exhausted Loop

The sequence behind `skills/rex-teamlead/SKILL.md` Step 21. Every worker here
is read-only: it spawns with `--read-only` and `--ref <candidate>` from an agent
kind other than the developer's. `<cmd>` below is
`bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh`.

## Names

`<cmd> status --task <task>` returns `next_diagnosis`: the `investigator` and
`judge` role names for this diagnosis. Use them verbatim as `<investigator>` and
`<judge>`; never derive them. Each diagnosis uses a fresh pair, and a role is
never reused for a later candidate: its checkout stays at the commit it started at.

- `<investigator>` answers why the loop does not converge: a reproduction, a causal assessment, a discriminating experiment. It gathers evidence and decides nothing
- `<judge>` rules on that assessment and never investigates from scratch
- `spec-<topic>` is any other specialist consultation (security, architecture, documentation, UX); `diagnose` ignores it

## Sequence

1. `<cmd> suggest --task <task> --role <investigator>`; `no_agent` means no installed kind can take the role: report the missing kinds and their install commands to the operator and install nothing, drop an `--avoid`, or tell the operator which windows are at the limit and when they reset
2. `<cmd> spawn --task <task> --role <investigator> --agent <pick> --ref <candidate> --read-only`
3. Fill `skills/rex-teamlead/templates/brief-specialist.md` with the question "why is this loop not converging, and what must change", then `<cmd> assign --task <task> --role <investigator> --brief <file>`
4. `<cmd> wait --task <task> --role <investigator>`; on `delivered: true`, read its report in full, otherwise route the result as `skills/rex-teamlead/SKILL.md` Step 8 routes the developer's
5. `<cmd> suggest --task <task> --role <judge>`, then `<cmd> spawn --task <task> --role <judge> --agent <pick> --ref <candidate> --read-only --model <id> --effort <level>`, where `<id>` names the strongest model on offer, where `<level>` is at or above `JUDGE_EFFORT_FLOOR` on the agent's `EFFORT_LEVELS` scale (in `skills/rex-teamlead/rexlead/src/commands/session/spawn.rs` and `skills/rex-teamlead/rexlead/src/schema.rs`); the spawn refuses a judge below it, and `launch` in its answer is the argv the agent started with
6. Fill `skills/rex-teamlead/templates/brief-judge.md` with the task, the candidate, the investigator report path, the open findings and the `diagnoses` from `status`; then `<cmd> assign --task <task> --role <judge> --brief <file>`
7. `<cmd> wait --task <task> --role <judge>`; on `delivered: true`, read its report in full, otherwise route the result as skills/rex-teamlead/SKILL.md Step 8 routes the developer's
8. `<cmd> diagnose --task <task> --role <judge> --assessment <investigator> --candidate <candidate>`; a repeated call returns the recorded ruling with `replayed: true`

## After a Remedy

Fill `skills/rex-teamlead/templates/brief-remedy.md` with the task, the developer's branch and worktree, the open findings, the judge report path, the `remedy`, the `bound` and, for `restructure`, the structural change from the judge's numbered reasons. Send it through skills/rex-teamlead/SKILL.md Step 7 with `--fix`. After the new candidate passes Step 9 through Step 20 and `assign --fix` answers `fix_exhausted` again, run this sequence again with the pair `status` then names in `next_diagnosis`, never the pair just used: its checkouts stay at the earlier candidate.

## Errors

- `checkout_moved` or `candidate_mismatch` — the pair is tied to a commit that is no longer the candidate
- Leave that pair alone: `status`'s `next_diagnosis` skips every role a worker still holds, and Step 23 closes the pair
- For `candidate_mismatch`, restart SKILL.md at Step 9; for `checkout_moved`, run the sequence again from step 1 with the pair `status` now names
- `review_mismatch`, `no_verdict`, `assessment_mismatch`, `bound_invalid`, `ladder_backwards`, `rung_spent` or `progress_missing` — send `<judge>` one correction brief naming the error through `assign`, `wait`, then `diagnose`
- `not_delivered` — `wait` for the named role, then `diagnose`
- `replay_mismatch` — the ruling is already recorded: run `diagnose` again with the candidate and the investigator role the earlier call used; it re-verifies the judge report before it answers
- `assessment_stale` — assign `<investigator>` a fresh assessment through `assign` and `wait`, read it, send `<judge>` a correction brief citing it through `assign` and `wait`, then `diagnose`
- `not_dispatched` — assign each role the error names through `assign` and `wait`, then `diagnose`
- `not_exhausted` — send the developer its next fix round through skills/rex-teamlead/SKILL.md Step 7 with `--fix`
- `diagnosis_unverified` or `fix_overrun` — a recorded ruling or the fix count is inconsistent: tell the operator and stop
- `fix_stopped` or `diagnoses_spent` — tell the operator the remaining blocking findings
- For those two codes, run skills/rex-teamlead/SKILL.md Step 22, then Step 23, and finish without proceeding to Step 24
