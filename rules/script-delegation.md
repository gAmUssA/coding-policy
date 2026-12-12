---
alwaysApply: false
applyTo: "skills/**, scripts/**, hooks/** — when authoring deterministic scripts that skills or hooks invoke"
---

# Script Delegation

## Scope

- Put repeatable mechanical work in tested scripts.
- Keep judgment in the skill.
- Use parsers for structured inputs.

## Contract

- Document inputs, outputs, exits, effects and errors.
- Use structured results except transparent bounded-run stdout.
- Treat scripts as black boxes.

## Binding detail

- Before writing or invoking skill automation, read `skills/release/references/rules/script-delegation.md`.
