---
bump: patch
---
### Fixed

- **New worktrees start from the fetched default branch in the manual example.** Running the old command from a feature checkout carried its commits into the new task. Tests with local remotes confirmed the new branch starts at the fetched tip and a failed fetch creates no worktree.
