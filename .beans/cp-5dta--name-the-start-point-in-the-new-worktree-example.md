---
# cp-5dta
title: Name the start point in the new worktree example
status: completed
type: task
priority: low
created_at: 2026-12-27T01:32:50Z
updated_at: 2026-12-27T04:39:06Z
---

Follow-up from both reviews of PR #278 (cp-1bxt). The example in skills/release/references/rules/agent-worktree-isolation.md assumes the synced default is checked out. The command alone uses HEAD.

In a disposable shop repo with a fresh origin/main, the documented command started fix/login at main when run from main. Running it from feat/unrelated inherited the unrelated commit. Supplying the fetched default as the start point with `--no-track origin/main` used the intended commit from either checkout.

- [x] When next editing this example, name the synced starting ref for the new branch. Keep the existing-branch command and the shared worktree layout.
- [x] From a feature checkout with a different tip, verify the new branch starts at the fetched default and the original checkout stays in place.

## Evidence

In a disposable Git repo, the remote advanced while the checkout was on `feat/unrelated`. After fetching, the old command still based `fix/login` on the feature commit. The new example used the fetched tip with no upstream, preserved a local edit and left the original checkout on its feature branch. Reattaching the existing branch kept its task commit.

The same check passed with `trunk` as the default. A failed fetch exited 128 and created neither a branch nor a worktree.

## Summary of Changes

The new-branch example fetches first and names the default ref with `--no-track`. The worktree path and existing-branch command stay the same. Added a patch release note.
