---
bump: patch
---
### Fixed

- **`spawn --ref` on a kept writer worktree no longer reports a commit the worktree is not at.** An adopted writer worktree reports its real `HEAD`. A `--ref` ahead of it fast-forwards a clean tree; a dirty tree, or a `--ref` that is not ahead of the kept work (the branch counts even when its worktree was removed), is refused with `worktree_conflict` and nothing is moved.
- **A fresh worker's first `assign` waits for its startup `working` blip to settle.** Codex reports `idle`, then briefly `working`, at startup, so the first `assign` could fail with `worker_busy`. A worker with no earlier dispatch now gets `ASSIGN_SETTLE_SEC` to return to a ready prompt; a worker that already has a dispatch is still refused at once.

Closes #89.
