---
bump: patch
---
### Fixed

- **New task worktrees use the same parent directory as Rex workers.** The general rule now points agents to `~/.worktrees/<repo>/<task>` even when an older worktree sits beside the repo. Both Git examples ran in a disposable repo and left the older worktree untouched.
