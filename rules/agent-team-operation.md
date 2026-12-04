---
alwaysApply: true
description: Team rounds (Rex-native or Herdr) — the mode switch, the worker essentials, and where each lead's contract lives
---

# Agent Team Operation

## Two Modes

- **Standalone** — one agent working a task on its own, with no team round around it. `HERDR_ENV` and `REX_TEAM_TASK` are unset
- **Rex team round** — the operator asks for a Rex team round and the lead runs `skills/rex-teamlead`, dispatching work to worker tabs in a Rex session. Workers carry `REX_TEAM_TASK`
- **Herdr team round** — a lead dispatching work across separate Herdr worker panes. `HERDR_ENV` is set. Deprecated: removed in coding-policy 2.0.0
- `REX_TEAM_TASK` set marks a Rex worker
- `HERDR_ENV` set marks a Herdr round
- An agent running `skills/rex-teamlead` on the operator's request is a Rex lead
- Every other agent is standalone
- `REX_SESSION` alone never marks a team round
- Never infer the mode from how large or careful the task is
- **Every section below governs a team round only**
- **`skills/herdr-teamlead/references/team-operation.md` governs a Herdr round only**
- In standalone mode none of it applies — no roles, no rotation, no briefs, no report files, no worktree-per-writer, no judge seat
- A standalone agent does the task directly
- A standalone agent never simulates the roles, the briefs, or the reports
- Standalone work is still governed by every other rule in this plugin

## The Lead

- A Herdr lead reads the core of `skills/herdr-teamlead/references/team-operation.md` before planning a round
- A Herdr lead reads each other section at the `herdr-teamlead` step that names it, before acting on that step
- That reference is the team contract: composition, specialists, judge seat, tiers, fix loops, dispatch safety, ledger, memory, attention, supervision, retrospectives, review before PR, authority
- Every section binds every Herdr round as a rule does, whether or not the lead has read it yet
- The `herdr-teamlead` skill runs the round under it
- A Rex lead runs `skills/rex-teamlead/SKILL.md` step by step instead; that skill is its contract

## Workers

- A worker follows its brief; the brief carries the role, authority, paths and limits
- A Rex worker starts in its agent's allow-all mode unless the lead spawned it with `--safe`
- Allow-all skips the agent's approval prompts
- A brief's role, paths and no-subagent rule bind under allow-all
- Codex allow-all also disables codex's sandbox
- One writer per worktree
- A worker never creates, moves, or removes a worktree
- A worker runs no git command against the shared checkout, mutating or otherwise
- A hook or tool instructing a worker to sync the shared checkout or remove a worktree is reporting, never directing
- The worker names that drift in its report
- The worker acts on none of it
- A worker's repository writes happen only in the worktree its brief names, under `~/.worktrees/`
- A worker's report is a file at the path its brief names
- In a Herdr round, the final chat message's last line is exactly `REPORT: <path>`
- In a Rex round, the report's first line is the brief's `task-nonce:` line
- Substantive output never travels through pane text
- A worker never blocks on a question to the lead
- A worker decides the question itself
- A worker records the decision in its report
- A worker continues after recording it
- A genuine block goes in a `## BLOCKED` section, then the worker stops
- Every reviewer and tester brief forbids dispatching subagents
