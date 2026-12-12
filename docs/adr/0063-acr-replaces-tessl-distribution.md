# ACR Replaces Tessl as the Distribution Channel

## Status

superseded by 0064

## Date

2026-12-11

## Context

The plugin publishes to the Tessl registry (`.tessl-plugin/plugin.json`, `publish.yml`, `rules/ci-safety.md` Tessl publication form). Tessl is sunsetting and its publish runs already fail with "Out of credits" after the version lands. The operator decided no dual publishing is needed.

[ACR](https://github.com/jbaruch/agentic-context-registry) (pre-alpha, Apache-2.0) reads a root `agent-plugin.yaml` plus a GitHub Release at a `v*` tag. A clean `acr migrate tessl-plugin . --acr-only` dry-run refuses with 181 blockers across skills, docs, rules, hooks, scripts and evals, so the move cannot be one change.

Options considered:

- **One converter run.** Refused by the converter, and a pre-alpha manifest would change under a single large diff.
- **Dual publishing.** Not needed once Tessl is gone, and it keeps two version owners.
- **Staged move with `agent-plugin.yaml` as a version owner first.** Each stage ships alone and is reversible by a revert.

## Decision

Distribution moves to ACR in stages. ACR GitHub Releases replace the Tessl registry as the published artifact.

- `agent-plugin.yaml` is a manifest the release assembler bumps with the others (`scripts/assemble-release.sh`, `scripts/check-changelog-fragment.sh`). Its `version` is never edited by a PR.
- The manifest starts with rules only. Skills and hooks join it as each stops assuming Tessl paths, commands and environment.
- `.tessl-plugin/plugin.json` and `publish.yml` stay until the tag-triggered ACR publish replaces them. `rules/ci-safety.md` and `skills/release` change to the GitHub-release form (`skills/release/verify-github-release.sh`) in the PR that lands that publish path, not before.
- `hooks/rex-team-stop.sh` stays claude-code and codex only. ACR hooks are agent-neutral, so it joins the manifest only once widening to cursor is accepted or ACR carries per-agent hooks.

## Consequences

- Rules reach ACR consumers from the first release that carries the manifest. Skills and hooks do not until their stage lands, so ACR consumers see a smaller package than Tessl consumers did.
- Until the publish path moves, the Tessl publication form in `rules/ci-safety.md` and `skills/release` stays authoritative, and a failed or unconfirmed Tessl publication is a failed release. One later PR replaces the publish workflow, the rule and the skill together.
- Later work must honor: no PR edits the `agent-plugin.yaml` `version`; a rule's activation in the manifest matches its frontmatter; ACR pre-alpha means manifest and CLI can move before 1.0.
- Remaining stages are tracked in bean cp-7dfu.
