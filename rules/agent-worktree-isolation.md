---
alwaysApply: true
---

# Agent Worktree Isolation

## When to Isolate

- Read-only inspection may use the shared checkout.
- Before any concurrent write create a separate Git worktree and branch.
- Use `~/.worktrees/<repo>/<task>` for new task worktrees. Rex appends `-<role>`.
- One writer per worktree.

## Cleanup

- Preserve other edits.
- Never reset, clean or stash the whole tree.
- After confirming the merge and its push runs, sync the actual PR base, remove only the clean merged worktree, then delete its branch.

## Binding detail

- Before branching, editing concurrently or cleaning up, read `skills/release/references/rules/agent-worktree-isolation.md`.
