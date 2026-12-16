---
# cp-7dfu
title: migrate coding-policy distribution from Tessl to ACR
status: completed
type: epic
priority: low
created_at: 2026-12-11T16:59:11Z
updated_at: 2026-12-16T14:12:59Z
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
- Ran in a scratch clone only; this checkout was never touched.

- [x] Operator decision: install `acr` (done 2026-12-11, acr 0.14.0 via brew; dual publishing first remains the plan)
- [x] Dry-run in a scratch clone, refusals recorded below
- [x] Manifest `repository` URL lowercased so `acr` accepts the source (PR for 3.4.1)
- [x] Operator decision 2026-12-11: **keep** `hooks/rex-team-stop.sh` in `nativeHooks` for claude-code and codex (a blocking Stop hook must not widen to cursor). ACR dual mode refuses `agent_widening` on it, so conversion waits for ACR to carry per-agent hooks or for a hand-written `agent-plugin.yaml`; parked, not abandoned
- [x] Map hooks (SessionStart, Stop, Codex) onto ACR's adapters and the per-agent limits
- [x] Decide the publish path (keep `changelog.d/` assembler plus a tag, or ACR `publish-from-branch.yml`)
- [x] ADR: Tessl registry replaced by ACR GitHub Releases; update `rules/ci-safety.md`, `skills/release`, `rules/dependency-management.md`
- [x] Consumer migration: `skills/onboard-repo`, the freshness hooks, `docs/consumer-setup.md`
- [x] Rust crate build under an ACR realization

## Dry-run findings (acr 0.14.0, 2026-12-11, scratch clone of main at 98c623e)
- `--acr-only` refuses: `unsupported_semantic_conversion`, 177 files block. Counts by reason: 99 owned references that are not a complete declared file path (ADRs, beans, CHANGELOG, skill docs, tests), 18 Tessl configuration or manifest access with an unresolved state dependency, 15 literal Tessl commands with an unresolved execution context, 13 `tessl install` leaving identity or version unresolved (README), 12 owned references in an unsupported context, 5 Tessl hosted publication with no local validation equivalent, 5 retired `.tessl-plugin` directory accesses, 4 Tessl environment accesses. By area: `docs/adr` 31, `skills/release` 24, `skills/rex-teamlead` 22, `skills/onboard-repo` 10, `scripts/tests` 10, `hooks/tests` 8.
- `.github/workflows/publish.yml` and `tests.yml` are "not the recognized standalone publisher": reviewed input cannot edit workflows, so the publish path is a manual migration.
- Default dual mode refuses on two checks, in this order: `invalid_source` (the manifest repository `https://github.com/gAmUssA/coding-policy` must equal `https://github.com/gamussa/coding-policy`, a case-sensitive compare against the Tessl name; lowercasing it in the scratch copy passed that check), then `agent_widening`: `nativeHooks` for `hooks/rex-team-stop.sh` run on claude-code and codex, and converting would also fire on cursor. The entry must move into consensus `hooks` before conversion.
- Reading: the cheapest first PR is manifest-only (lowercase repository, move `rex-team-stop.sh` into consensus hooks or accept widening), then dual-publish. The 99 owned-reference blockers are mostly historical prose (ADRs, CHANGELOG, beans) and need reviewed conversion input or archiving.

## Update 2026-12-11: Tessl is sunset, no dual mode
- Operator: Tessl is sunsetting today; dual publishing is not needed. The plan is the clean `--acr-only` conversion. Tessl publish failures ("Out of credits") stop mattering; releases 3.4.2 and earlier are already on the registry.
- Clean dry-run on `main` at e68fd12 (acr 0.14.0): `unsupported_semantic_conversion`, 181 blockers. By area: skills 56, docs 33, rules 26, hooks 20, scripts 18, evals 16, `.beans` 6, `.github` 2.
- Stop-hook decision revisited: `agent_widening` on `hooks/rex-team-stop.sh` is also a blocker in clean mode, so "keep" (claude-code and codex only) cannot convert. With Tessl gone the cost of widening is that the hook is registered for cursor too; it exits silently outside a Rex lead's terminal. Needs the operator's call: widen, or hand-write the manifest.
- Work breakdown for the clean path (each its own PR):
  - [x] Confirm GitHub release assignment through the existing ACR publication workflow (ADR 0065).
  - [x] Rewrite or retire the Tessl hooks: `check-tessl-latest.sh`, `check-policy-freshness.sh`, the Tessl-environment reads in `session-start.sh`, `check-git-sync.sh`, `codex-session-start.sh`; ACR equivalent is `acr freshness run`
  - [x] Replace `.codex-plugin/RULES.md` and the Tessl wording in `README.md`, `docs/consumer-setup.md`, `skills/onboard-repo`
  - [x] Release skill and `rules/ci-safety.md`: the GitHub-release form (`verify-github-release.sh`) replaces the Tessl registry steps; ADR superseding the Tessl publication contract
  - [x] Keep historical ADRs, changelogs and beans as records of the original deployment.
  - [x] Preserve native Stop scope. Use a hand-authored ACR manifest because automatic conversion widens the blocking hook.


## Manifest attempt 2026-12-11 (PR #234, closed unmerged)
- A hand-written `agent-plugin.yaml` (30 rules with activation from frontmatter, 3 skills, 5 hooks) passes `acr validate .` (167 files; `hooks/beans-prime.sh` needs mode 0755). Review blocked it as premature; the findings order the work:
- [x] 1. Version owner first (done: assembler, guard, tests, context-artifacts rule): `scripts/assemble-release.sh` bumps `agent-plugin.yaml` with the other manifests (atomic stage and move), `scripts/check-changelog-fragment.sh` adds it to `MANIFESTS` and `SHIPPED_PREFIXES`, `rules/context-artifacts.md` applyTo names it, tests for each
- [x] 2. ADR superseding the Tessl publication contract (ACR GitHub Releases), named in the fragment
- [x] 3a. Rules-only `agent-plugin.yaml` (acr validate green)
- [x] 3b. Ship the four skill trees and verify the installed Rust launcher.
- [x] 4. Keep hooks separate from the shared package under ADR 0073.

## Consumer enrollment (cp-pfiu, ADR 0070)

ACR guidance installs and updates independently. The hosted reviewer is an explicit opt-in, web-only setup needs no reviewer, and refresh preserves secrets. Keep Beans adoption and historical ADR work in cp-l3pv separate. Verified repeat installs and installed web scaffolding on all five ACR adapter layouts.

Local ACR 0.14 installs can pick up ignored Rust target files from a developer checkout. Use a clean source checkout without build output for local onboarding. Confirmed the published package file set stays at 202 files under acr validate .

## Release wording for the planned publication migration

When revisiting the release skill, split its description into shorter sentences and separate the hand-bump manifest and CHANGELOG directives. Codex advisories on #255, no behavior change. The readiness cross-reference is corrected in cp-pfiu.

## Verified on 2026-12-16

ADR 0064 retired Tessl publication. ADR 0065 and the 3.9.0 fragment record the assigning workflow publishing a tag and GitHub release. The v3.19.0 release archive includes rules and skills, and the packaged Rust helper builds on macOS. A package build alone does not establish a complete ACR installation. Per-agent hooks, freshness, dependency guidance and launcher binding (cp-9cz2) remain open.

## Summary of Changes

Retired the remaining Tessl install and publication code. ACR 0.18.0 owns guidance and consumer freshness. Native hook registration stays explicit under ADR 0073. ADRs 0064 and 0065 cover publication. In disposable consumers, acr check passed for Codex, Claude Code, Cursor, Grok, Antigravity with Codex and Copilot. The realized Codex launcher built and returned an empty version 1 board from isolated storage. cp-9cz2 resolved the binding gap. Kept the historical investigation above.
