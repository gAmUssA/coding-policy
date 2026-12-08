# Designer and Architect

The sequence behind `skills/rex-teamlead/SKILL.md` Steps 5 and 15. Both roles are
read-only advisers: each spawns with `--read-only` and `--ref <sha>` from an agent kind other than the developer's,
and never edits a file. `<cmd>` below is
`bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh`.

## Roles

- Designer (`design`, `design-<n>`): UI and UX against the platform's standards. Web work is judged on accessibility, responsive layout, states and the project's design system; iOS and other Apple work on the Human Interface Guidelines
- Architect (`architect`, `architect-<n>`): structure, integration contracts, ADRs and documentation, and security implications
- Seat a designer only for a task that changes a UI
- Seat an architect for a task that changes a shared contract, adds a dependency, draws a boundary, or has a security surface (`rules/architecture-decisions.md` What Gets a Record)
- A role is never reused for a later candidate: its checkout stays at the commit it started at. Use the next number

## Tier

- `spawn` refuses an architect without `--model`, or with `--effort` below `ARCHITECT_EFFORT_FLOOR` on the agent's `EFFORT_LEVELS` scale (in `skills/rex-teamlead/rexlead/src/commands/session/spawn.rs` and `skills/rex-teamlead/rexlead/src/schema.rs`); `launch` in its answer is the argv the agent started with
- Name the strongest model the operator has: `claude-fable-5-2` on `claude`, or the model the operator names
- The designer takes the agent's default tier unless the operator names one

## Spec Consult

Runs at Step 5, after the developer is spawned, with the checkout at the base from Step 2.

1. `<cmd> suggest --task <task> --role <design|architect>`; `no_agent` means no installed kind can take the role: report the missing kinds and their install commands to the operator and install nothing, drop an `--avoid`, or tell the operator which windows are at the limit and when they reset
2. `<cmd> spawn --task <task> --role <design|architect> --agent <pick> --ref <base> --read-only` (an architect adds `--model <id> --effort <level>`)
3. Fill `skills/rex-teamlead/templates/brief-designer.md` or `brief-architect.md` with mode `spec`, then `<cmd> assign --task <task> --role <role> --brief <file>`
4. `<cmd> wait --task <task> --role <role>`; on `delivered: true`, read its report in full, otherwise route it as Step 8 routes the developer's, with the correction brief going to the adviser through `<cmd> assign --task <task> --role <role> --brief <file>` and never to the developer
5. Cite the report's path in the Step 6 developer brief, and restate each requirement the developer must meet

The spec adviser stays seated until Step 23 closes the round; `down --role` before then needs a saved retrospective (Step 22).

A spec report carries no verdict and no `reviewed:` line; the lead reads it and decides.

## Review

Runs beside Steps 11 to 15, on the same candidate and the same checks.

1. Run `suggest`, then spawn `design-<n>` or `architect-<n>` as above with `--ref <candidate>`; handle `not_ready`, `agent_failed` and `not_independent` as Step 11 does
2. Fill the brief with mode `review`, the candidate and the base from Step 2, then `<cmd> assign --task <task> --role <role> --brief <file>`; a failed `assign` is routed as Step 7 routes it, minus `--fix` and `fix_exhausted`
3. `<cmd> wait --task <task> --role <role>`; `blocked`, `timeout`, `error` and an undelivered report are routed as Step 8 routes the developer's, with the correction brief going to the adviser through `assign --role <role>`
4. `<cmd> verdict --task <task> --role <role> --candidate <candidate>`; `review_mismatch` or `no_verdict` sends the adviser one correction brief through step 2, and `candidate_mismatch` means the developer's branch moved: seat the next role number on the new tip
5. Step 15 decides only once every seated adviser and the reviewer have a recorded verdict

The verdict is `approve` or `changes-requested`, and Step 15 gates it. Every adviser's
`changes-requested` with a blocking finding sends the developer the findings verbatim, with the reviewer's, through
Step 7 with `--fix`. The next candidate is reviewed by every seated adviser under its next role number.
Advisory findings go into the release. The adviser's classification binds under `rules/review-severity.md` Two Tiers.
