# Agent Rules

This repository **is** the `gamussa/coding-policy` plugin. The authoritative policy is the
in-tree `rules/*.md`; skills live under `skills/<name>/SKILL.md`; hooks under `hooks/`. Agents
working here read and edit the live rule files directly (see `.claude/CLAUDE.md`).

## Review guidelines

These guide the independent policy reviewer launched by the release watcher through
Rex (`.github/workflows/rex-policy.md`). This repo is the policy, so review every pull request against its
**own in-tree `rules/*.md` on the PR head branch**. Read them fully; they are the
authoritative policy for the review.

- Read every `rules/*.md` and all linked binding references under this plugin’s `skills/`, including CI safety details. Also read any `skills/*/SKILL.md` that governs a changed path and
  check it against `rules/skill-authoring.md`.
- A new or changed `rules/*.md` must satisfy the rules it itself declares. Self-consistency is
  non-negotiable, because this repo is the policy.
- A PR that changes shipped content (`rules/`, `skills/`, `hooks/`, `.native-plugin/`,
  `.codex-plugin/`) must add a `changelog.d/<name>.md` fragment with a `bump` level. It must
  not edit a manifest `version` or add a `## <version>` heading to `CHANGELOG.md`; the publish
  workflow writes both on merge (`rules/context-artifacts.md` Versioning and CHANGELOG).
- Flag secrets, missing error handling, dependency hygiene, and violations of
  `rules/ci-safety.md`, `rules/no-secrets.md`, `rules/code-formatting.md`, and the rest.
- Cite each finding as `rule: <name>` (e.g. `rule: ci-safety`) with the file, the line, the
  clause violated, and the fix. Rules are ground truth; never propose a change that
  contradicts them.
- General code quality (correctness, bugs, security, tests) is the Claude quality reviewer's
  lane (`.github/workflows/review-claude.yml`). Focus these guidelines on policy compliance.

## Proportion

The reviewer's severity decides whether a pull request waits, so keep it small (`rules/review-severity.md`).

- Mark a finding blocking only when fixing it changes what an agent or the pipeline does, or closes a gap in a contract the change itself creates. Everything else is advisory.
- These are advisory unless they change behavior: comment length and wording, parenthetical and connective style in prose, atomic-bullet splits, test-harness shell style, and naming.
- Name the smallest change that clears a finding. Never ask for a new subsystem, an ADR, a schema bump or a live-system check to answer a finding about a small fix.
- Review the diff against the rules once, fully. On a re-review, report only what the new commits introduced or left unfixed; do not raise a new class of objection against unchanged lines.
