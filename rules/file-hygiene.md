---
alwaysApply: true
---

# File Hygiene

## Files

- Ignore build output and local state.
- Never commit generated files except qualifying platform-required compiled artifacts.
- Guard script entry points.

## Execution

- Make operations idempotent.
- Send structured output to stdout and diagnostics to stderr.
- Validate inputs and handle cleanup.

## Binding detail

- Before adding files, generators or scripts, read `skills/release/references/rules/file-hygiene.md`.
