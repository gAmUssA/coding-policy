---
alwaysApply: false
applyTo: ".tessl-plugin/plugin.json, .codex-plugin/plugin.json, agent-plugin.yaml, rules/**, skills/**, hooks/**, .tesslignore, CHANGELOG.md, changelog.d/**, README.md — when authoring or modifying plugin artifacts"
---

# Context Artifacts

## Policy files

- Use one concept per rule.
- Scope rules in frontmatter.
- Use an H1 matching the filename.
- Keep auto-loaded directives compact.
- Put binding detail in linked skill references.
- Preserve every requirement and exception condition.

## Changes

- Align manifests, docs, scopes and tests.
- Add a fragment for shipped changes.
- Never edit assigned versions or the assembled changelog by hand except qualifying plugins without assembly.

## Binding detail

- Before editing policy content or applying any versioning exception, read `skills/onboard-repo/references/rules/context-artifacts.md`.
