---
# cp-1bxt
title: Align general worktree paths with Rex
status: completed
type: bug
priority: normal
created_at: 2026-12-27T01:08:09Z
updated_at: 2026-12-27T01:13:03Z
---

The general isolation reference sends parallel work beside the checkout. Rex already puts workers under `~/.worktrees/<repo>/`. Use the same parent for new task worktrees and keep active worktrees in place.

- [x] Align the always-on rule and binding examples with the existing Rex layout.
- [x] Exercise new and existing branches and verify the distributed guidance.
- [x] Record the patch and verification results.

## Evidence

The previous examples created a sibling checkout. In a disposable `shop` repository with a space in `$HOME`, the two replacement commands created `fix/login` at `~/.worktrees/shop/login` and reattached it at the same commit. Merging and removing that worktree preserved a local edit in a pre-existing sibling worktree.

`acr validate . --json` included the rule and reference. A clean local install passed `acr realize` and `acr check` for Claude Code, Codex, Copilot and Cursor. Separate installs verified Grok and Antigravity with Codex. The rendered rule and Git commands use the same parent as Rex.

## Summary of Changes

Updated the always-on rule, the manual and delegated worktree instructions, the README and a patch fragment. Rex keeps its role suffix. Existing checkouts and cleanup rules stay in place.
