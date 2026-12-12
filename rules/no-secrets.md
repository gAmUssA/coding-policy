---
alwaysApply: true
---

# No Secrets

## Protection

- Never hardcode, commit or log credentials.
- Use a secret manager or environment variables.
- Redact before logging.
- Rotate exposed credentials immediately.

## Prevention

- Block secrets with pre-commit scanning.
- Document required variables and their sources with placeholders and hosted CI settings links.
- Never expose credentials in diagnostics.

## Binding detail

- Before handling secrets or configuration, read `skills/release/references/rules/no-secrets.md`.
