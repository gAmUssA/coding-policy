---
alwaysApply: true
---

# Hook Action Reporting

## Session

- Relay session-start status first under its placement exception.
- Distinguish failure from silence.
- Relay each `Session-start status — ` block verbatim once.
- Stop before `Agent context, not a session-start status — do not relay it to the user`.
- Keep internal context private.

## Recovery

- Act on the reported condition.
- Preserve local work.
- Where native hooks are unavailable, perform the equivalent sync, work tracking, review and cleanup checks directly.

## Binding detail

- Before handling hook results or missing lifecycle support, read `skills/release/references/rules/hook-action-reporting.md`.
