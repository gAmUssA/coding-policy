---
alwaysApply: true
---

# Sync Before Work

## Freshness

- Skip fetching for local lookups.
- Fetch origin before remote claims, investigations, edits or new branches.
- Reuse a confirmed fresh fetch for this task.
- Check the default branch against the remote.
- Preserve dirty or diverged work.
- Never silently treat unknown freshness as current.

## Start

- Branch from the fresh default.
- Check the pinned revision exception.
- Workers report drift and never sync.

## Binding detail

- Before making remote claims, branching or acting on a stale, dirty or diverged checkout, read `skills/release/references/rules/sync-before-work.md`.
