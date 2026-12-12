---
alwaysApply: true
---

# Stateful Artifacts

## Contract

- Define ownership, schema version, lifetime, validation and compatibility for persisted state.
- Treat unverified hints as hints only.

## Migration

- Coordinate migration and test upgrades.
- Check exceptions for third-party state, operator configuration and breaking bumps without dual readers.

## Binding detail

- Before creating or changing persisted artifacts, read `skills/release/references/rules/stateful-artifacts.md`.
