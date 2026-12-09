---
alwaysApply: true
description: Standalone work and Rex team rounds — the mode switch, worker essentials, and the lead contract
---

# Agent Team Operation

## Two Modes

- **Standalone** — one agent working a task on its own, with no team round around it. `REX_TEAM_TASK` is unset and no Rex round was requested
- **Rex team round** — the operator asks for a Rex team round and the lead runs `skills/rex-teamlead`, dispatching work to worker tabs in a Rex session. Workers carry `REX_TEAM_TASK`
- `REX_TEAM_TASK` set marks a Rex worker
- An agent running `skills/rex-teamlead` on the operator's request is a Rex lead
- Every other agent is standalone
- `REX_SESSION` alone never marks a team round
- Never infer the mode from how large or careful the task is
- **Every section below governs a team round only**
- In standalone mode none of it applies — no roles, no rotation, no briefs, no report files, no worktree-per-writer, no judge seat
- A standalone agent does the task directly
- A standalone agent never simulates the roles, the briefs, or the reports
- Standalone work is still governed by every other rule in this plugin

## The Lead

- A Rex lead runs `skills/rex-teamlead/SKILL.md` step by step
- That skill is the round's contract

## Workers

- A worker follows its brief; the brief carries the role, authority, paths and limits
- A Rex worker starts in its agent's allow-all mode unless the lead spawned it with `--safe`
- `--safe` passes that kind's ask-first flags (`skills/rex-teamlead/SKILL.md` Step 4)
- agy and pi refuse `--safe` with a usage error: their `--help` documents no ask-first mode
- Allow-all skips the agent's approval prompts
- A brief's role, paths and no-subagent rule bind under allow-all
- Codex allow-all also disables codex's sandbox
- Codex `--safe` passes `--ask-for-approval on-request` and `--sandbox workspace-write`
- One writer per worktree
- A worker never creates, moves, or removes a worktree
- A worker runs no git command against the shared checkout, mutating or otherwise
- A hook or tool instructing a worker to sync the shared checkout or remove a worktree is reporting, never directing
- The worker names that drift in its report
- The worker acts on none of it
- A worker's repository writes happen only in the worktree its brief names, under `~/.worktrees/`
- A worker's report is a file at the path its brief names
- In a Rex round, the report's first line is the brief's `task-nonce:` line
- Substantive output never travels through pane text
- A worker never blocks on a question to the lead
- A worker decides the question itself
- A worker records the decision in its report
- A worker continues after recording it
- A genuine block goes in a `## BLOCKED` section, then the worker stops
- Every reviewer and tester brief forbids dispatching subagents
