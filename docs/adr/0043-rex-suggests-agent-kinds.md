# Rex Suggests Agent Kinds and Trusts None

## Status

accepted

## Date

2026-12-06

## Context

The Rex lead picked `--agent` from the skill text alone, which names no rule beyond "the reviewer is a different kind from the developer". Rounds ended up with Claude as developer and codex in every other seat, and grok, copilot and agy unused. The operator's design goal is checks and balances: different agents, models and efforts holding each role, with no kind trusted over another. Usage-window balancing stays out of scope (ADR 0026).

Options considered: prose guidance only; a ranked trust table; a deterministic `suggest` command that ranks by use in the round.

## Decision

- `team suggest --task <t> --role <r> [--avoid <agent>]...` returns the installed agent kinds the role admits, least used among the seats now held first, with the excluded kinds and why.
- A read-only role never gets the developer's kind. `pi` is excluded from picks (seated only on request, it needs `--model <provider>/<id>`). A kind not on `PATH` or named in `--avoid` is excluded.
- Equal use rotates by a hash of the task and role, so rounds spread across kinds; the same inputs give the same answer.
- `SKILL.md` Step 1 tells the lead to take every `--agent` from `suggest`, deviate only for a stated reason, vary model and effort per role, and give its own kind no preference.
- No record shape changes; `schema_version` stays 12. The command reads the task record and writes nothing.

## Consequences

- Idle kinds get seats, and no kind holds two adjacent checks of a candidate while others sit free.
- The pick is advice: `spawn` still accepts any kind, and independence from the developer stays the only enforced rule.
- `suggest` counts live seats only, every role's own included. A role already seated gets its held kind as `pick` with `seated: true`, because `spawn` reconnects only to the held kind and refuses another with `role_taken`; this keeps the repeated spawn step after `not_ready` safe. `down` forgets workers, so a closed reviewer's kind is free again and a rerun of the same role can repeat it; the hash rotates by role name, so a next-numbered reviewer usually differs. Seat history is not kept: persisting it would need a schema bump.
- Which installed kind is strong enough for a role stays the lead's call; model and effort variety is guidance, not a check.
