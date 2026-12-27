# Agent Worktree Isolation

## When to Isolate

- Any task that writes to the repo AND may run concurrently with another agent — branch work, file edits, scripted refactors, dependency upgrades, releases
- Read-only inspection on the shared checkout is permitted: `Grep`, `Read`, `Glob`, non-mutating `Bash` like `git status`
- Isolation becomes mandatory the moment the task crosses into mutating tools: `Edit`, `Write`, side-effecting `Bash`, branch creation
- Single-machine single-agent workflows may use worktrees but are not required to

## How to Isolate

A Git worktree gives each writer a separate checkout and branch that share the repository's object store.

- Put each new task worktree at `~/.worktrees/<repo>/<task>`. Use the primary checkout's directory name for `<repo>` and a unique task name without slashes for `<task>`.
- Leave active worktrees in place. Do not copy an older sibling layout for new tasks.
- Rex creates `~/.worktrees/<repo>/<task>-<role>` for each worker. Use the worktree Rex assigns.
- For other subagents, use `isolation: "worktree"` when it honors this layout. Otherwise create the worktree first and start the agent there.

## Manual Setup

For a second session in the `shop` repo on task `login`, choose one command.

- To create a branch, pass the synced default ref explicitly. For `main` on `origin`, run `git fetch origin && git worktree add --no-track -b fix/login "$HOME/.worktrees/shop/login" origin/main`.
- To attach an existing branch that is not checked out elsewhere, run `git worktree add "$HOME/.worktrees/shop/login" fix/login`.

Run `cd "$HOME/.worktrees/shop/login"` before making changes.

## Cleanup

- Undo a change to specific files by restoring those paths, never with a tree-wide git command (`checkout .`, `reset --hard`, `clean -fd`, pathless `stash`)
- Syncing a diverged default branch is not such an undo; it follows `rules/sync-before-work.md`
- A worktree's lifecycle ends when its branch merges or is abandoned — remove it at that point; do not leave orphans in `git worktree list`
- Use `git worktree remove <path>`; never `rm -rf` the directory
- When the worktree's branch lands via `skills/release/SKILL.md` Step 7, the post-merge order is mandatory: `cd` back to the base checkout → confirm the reviewed merge and its push runs → fast-forward the actual PR base → `git worktree remove <worktree-path>` → `git branch -d <branch>`. Teardown precedes branch delete
- `hooks/stop-handoff-hygiene.sh` blocks the handoff once on an orphaned worktree

## Exception — Single-Reader Inspection

- Read-only inspection on the main checkout is permitted even with other agents active
- The exception evaporates the moment the inspection turns into "let me fix this one thing" — isolate first, mutate inside the worktree
