---
alwaysApply: true
---

# Agent Team Operation

## Two Modes

- Work solo unless the operator explicitly requests a Rex round.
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

## Installed policy

- Resolve `skills/<id>/` from that skill’s installed SKILL.md directory, including legacy mount paths.
- ACR uses `.codex/skills/acr__gamussa__coding-policy__<id>/` or the same name under `.claude/skills/`, `.grok/skills/`, `.cursor/skills/` or shared `.agents/skills/acr__gamussa__coding-policy__<id>/`.
- In the plugin checkout use its root.
- In rendered instructions, resolve `rules/<name>.md` to the named entry and its linked detail.
- Keep commands in the consumer checkout.
- Follow rule links to their binding detail.
- If a required file is missing, stop that action and report the path.
- Unless all linked exception conditions hold, apply the default.
