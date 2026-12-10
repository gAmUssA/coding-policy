# Rex Workers Start Allow-All

## Status

superseded by 0054

## Date

2026-12-04

## Context

A Rex round stalled on per-tool permission prompts and startup approvals that only an operator could answer in a tab (issue #92). Writers already run in their own worktrees under `~/.worktrees/`, and reviewers get a detached checkout, so the round has its own isolation. Persisting the mode on the worker record is a shape change under `rules/stateful-artifacts.md`.

Options considered:

- **Keep prompts by default, add an opt-in flag.** The round still stalls unless the lead remembers the flag.
- **Allow-all by default, `--safe` opt-out.** Rounds run unattended; the operator opts back into prompts.
- **Codex `--ask-for-approval never` with `--sandbox workspace-write`.** Keeps codex's sandbox, but a worktree's git directory lives in the main repository, outside the workspace, so commits fail.

## Decision

- `spawn` adds each agent's allow-all flag: claude `--permission-mode bypassPermissions`, codex `--dangerously-bypass-approvals-and-sandbox`, grok `--always-approve`.
- `spawn --safe` keeps the prompts. `--safe` on a live allow-all worker exits 1 `tier_mismatch`.
- The worker record carries `allow_all`, a required boolean at `schema_version` 9. The owner migrates older workers to `false`; a reader rejects the field below 9 and any non-boolean at 9.

## Consequences

- Rounds finish without an operator keypress, except the startup trust dialog for a new worktree.
- A codex worker runs without its sandbox, so a codex worker, reviewers and judges included, can write outside its worktree. The brief and the lead's checks are the only limits. Later work that needs a sandboxed codex worker must solve the worktree git-directory access first.
- A reconnect reads `allow_all` from the record, so a malformed value is `state_corrupt` and never enables a bypass flag.
- A worker started before version 9 migrates to `allow_all: false`.
