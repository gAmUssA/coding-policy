---
# cp-7dfu
title: migrate coding-policy distribution from Tessl to ACR
status: draft
type: epic
priority: low
created_at: 2026-12-11T16:59:11Z
updated_at: 2026-12-11T16:59:11Z
---

Prep for moving distribution from Tessl to [ACR](https://github.com/jbaruch/agentic-context-registry) (pre-alpha, Apache-2.0, `acr` CLI; reads `agent-plugin.yaml` plus a GitHub Release; agents: claude-code, codex, cursor, grok). Read-only research so far; nothing installed, nothing published to or from ACR. Sources: ACR README, `docs/migration-producer.md`, `docs/package-manifest.md`.

## What ACR's converter does for us
- `acr migrate tessl-plugin . --acr-only --repository https://github.com/gAmUssA/coding-policy --dry-run --json` plans a clean conversion: root `agent-plugin.yaml`, retires `.tessl-plugin/plugin.json` and `.tesslignore`, rewrites `.tessl/plugins/<id>/...` references to repo-relative paths, keeps rule activation globs, writes a tag-triggered `acr-publish.yml`. The default (non `--acr-only`) mode adds `agent-plugin.yaml` and keeps Tessl: dual publishing, the safe first step because consumers are still on Tessl.
- A fleet caller of `jbaruch/coding-policy/.github/workflows/publish-plugin.yml` is translated to ACR's `publish-from-branch.yml`, which bumps from the highest `vX.Y.Z` tag and stamps the CHANGELOG.

## Our surfaces that need an explicit answer
- `.tessl-plugin/plugin.json`: 30 rules, 3 skills, `hooks` (SessionStart `session-start.sh`) and `nativeHooks.codex.Stop`. Check ACR's hook model against `${TESSL_PLUGIN_DIR}`, per-agent Stop hooks (Grok skips `Stop`), and `session-start-hooks.txt`.
- `.codex-plugin/plugin.json` and `hooks/hooks.json` (Codex marketplace path): decide whether ACR's codex adapter replaces them or they stay.
- Publish: `.github/workflows/publish.yml` assigns the version on push to `main` from `changelog.d/` and commits `chore(release)`. ACR publishes on a `v*` tag. Either keep our assembler and add a tag step, or adopt `publish-from-branch.yml`. `scripts/publish-plugin.sh` and `TESSL_TOKEN` go away.
- Release verification: `skills/release` Step 7 and `rules/ci-safety.md` name the Tessl registry form (`capture-registry-baseline.sh`, `verify-publish-landed.sh`, `verify-moderation-cleared.sh`). The GitHub tag/asset form (`verify-github-release.sh`) already exists; the rule and skill need an ACR form or reuse it. This is an ADR (`rules/architecture-decisions.md`).
- Consumer side: `skills/onboard-repo` installs via `tessl.json`; `check-tessl-latest.sh` and `check-policy-freshness.sh` run `tessl update` and `tessl outdated`. ACR's equivalents are `acr install`, `acr freshness run`, `acr outdated`. `rules/dependency-management.md` has a `tessl.json` carve-out that would need an `agents.yaml` counterpart.
- `.tessl/plugins/gamussa/coding-policy` paths appear in skills, rules and `docs/`; the converter rewrites only references to existing files in declared skill trees.
- `skills/rex-teamlead` ships a Rust crate built on first use (`build-rexlead.sh`, ADR 0060). ACR packages carry scripts; confirm a cargo build from the realized path works and the bundle layout survives realization.
- Size: ACR/Tessl lint warns `skills/rex-teamlead/SKILL.md` is about 10500 tokens (recommended maximum 5000).
- Risk: ACR is pre-alpha ("expect breaking changes before 1.0"); the manifest and CLI can move.

## Not done, needs the operator
- `acr` is not installed (`brew install jbaruch/agentic-context-registry/acr` is a machine-level install). Run the dry-run in a scratch clone, never in this checkout.

- [ ] Operator decision: install `acr` (brew) and confirm dual publishing first
- [ ] Dry-run `acr migrate tessl-plugin . --acr-only --dry-run --json` in a scratch clone and record the refusals
- [ ] Map hooks (SessionStart, Stop, Codex) onto ACR's adapters and the per-agent limits
- [ ] Decide the publish path (keep `changelog.d/` assembler plus a tag, or ACR `publish-from-branch.yml`)
- [ ] ADR: Tessl registry replaced by ACR GitHub Releases; update `rules/ci-safety.md`, `skills/release`, `rules/dependency-management.md`
- [ ] Consumer migration: `skills/onboard-repo`, the freshness hooks, `docs/consumer-setup.md`
- [ ] Rust crate build under an ACR realization
