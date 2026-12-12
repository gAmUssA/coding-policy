---
alwaysApply: true
---

# Ship on Green

## Approval

- For an authorized fix in an owned repo, verify the fix.
- For an authorized fix in an owned repo, run `Skill(skill: "release")` without another prompt.
- Respect local-only, review-only, no-push and no-merge limits.
- When required checks are green, merge without another permission prompt.
- Higher stakes require stronger verification.

## Exits

- Stop only for a failing or pending gate, an irreversible action, or conflicting task choices without a default.
- Advisory findings alone never block.

## Binding detail

- Before deciding whether to merge, read `skills/release/references/rules/ship-on-green.md`.
