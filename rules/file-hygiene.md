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

## Installed policy files

- Resolve `skills/<id>/` from that skill’s installed SKILL.md directory, including legacy mount paths.
- ACR uses `.codex/skills/acr__gamussa__coding-policy__<id>/` or the same name under `.claude/skills/`, `.grok/skills/`, `.cursor/skills/` or shared `.agents/skills/acr__gamussa__coding-policy__<id>/`.
- In the plugin checkout use its root.
- In rendered instructions, resolve `rules/<name>.md` to the named entry and its linked detail.
- Keep commands in the consumer checkout.
- Follow rule links to their binding detail.
- If a required file is missing, stop that action and report the path.
- Unless all linked exception conditions hold, apply the default.
