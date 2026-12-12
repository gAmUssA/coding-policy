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

- Before reading a repository, making remote claims or branching, read `skills/release/references/rules/sync-before-work.md`.
