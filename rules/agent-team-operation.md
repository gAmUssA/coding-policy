---
alwaysApply: true
---

# Agent Team Operation

## Two Modes

- Work solo unless the operator explicitly requests a Rex round.
- For explicit OpenCode assistance, follow the bounded consultation in `Skill(skill: "opencode-team")` as a solo writer.
- Explicit local review enrollment permits one independent release reviewer without a team round.
- A Rex terminal alone grants no authority.

## When to suggest Rex

- For risky contract or security changes, suggest Rex once per task and name the concrete risk.
- Explain the extra developer, independent review, testing, retrospective and release within scope.
- Skip ordinary fixes, workers, solo requests and unavailable hosts.
- Continue authorized solo work and checks without waiting for a reply.
- Never dispatch on a suggestion.

## Team

- REX_TEAM_TASK marks a worker.
- Leads run `Skill(skill: "rex-teamlead")` in order.
- Workers follow their brief and write only in their assigned worktree.
- Never nest dispatch.

## Binding detail

- Before suggesting, leading or joining a round, read `skills/rex-teamlead/references/rules/agent-team-operation.md`.
