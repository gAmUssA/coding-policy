---
# cp-5dta
title: Name the start point in the new worktree example
status: todo
type: task
priority: low
created_at: 2026-12-27T01:32:50Z
updated_at: 2026-12-27T01:32:50Z
---

Follow-up from both reviews of PR #278 (cp-1bxt). The example in skills/release/references/rules/agent-worktree-isolation.md assumes the synced default is checked out. The command alone uses HEAD.

In a disposable shop repo with a fresh origin/main, the documented command started fix/login at main when run from main. Running it from feat/unrelated inherited the unrelated commit. Supplying the fetched default as the start point with `--no-track origin/main` used the intended commit from either checkout.

- [ ] When next editing this example, name the synced starting ref for the new branch. Keep the existing-branch command and the shared worktree layout.
- [ ] From a feature checkout with a different tip, verify the new branch starts at the fetched default and the original checkout stays in place.
