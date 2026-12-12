---
alwaysApply: true
---

# Dependency Management

## Choices

- Prefer the standard library.
- Justify additions under `rules/environment-changes.md`.
- Declare dependencies and pin versions or commit lockfiles.
- Never vendor them.

## Execution

- Use uv for Python except qualifying bootstraps and runtime hooks.
- Keep lockfiles and automated updates current.
- Check runtime-managed manifest exceptions.

## Binding detail

- Before adding, updating or running dependencies, read `skills/release/references/rules/dependency-management.md`.
