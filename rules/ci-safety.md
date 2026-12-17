---
alwaysApply: true
---

# CI Safety

## Branches

- Use lowercase type/description branches and PRs.
- Ask before unplanned CI edits.
- Never skip tests or CI.
- Never push to main or master except qualifying workflow release commits.
- Never dismiss change requests except qualifying superseded bot reviews.

## Checks

- Watch every push to completion.
- Gate on posted verdicts.
- Require a fresh Rex verdict when `.github/workflows/rex-policy.md` exists on the PR base or head.
- Require Codex review only when enrolled on the PR base or head.
- Use the release watcher.
- Only accept local proof on the exact head with no hosted gates.
- Verify each expected push run against the actual PR base and merge SHA.
- Verify each publication.

## Binding detail

- Before branching, pushing, editing CI, reviewing or shipping, read `skills/release/references/rules/ci-safety.md`.
- For issue branches, superseded bot requests and workflow release commits, require every applicable condition in `skills/release/references/ci-safety-details.md`.
