# Stop Publishing to Tessl

## Status

accepted

## Date

2026-12-11

## Context

Tessl is sunsetting. Every publish run since its credits ran out ends red ("Out of credits") after the version has landed, and `tessl plugin lint` in `tests.yml` and `publish.yml` depends on the same token. The ACR replacement cannot publish yet: `acr publish --dry-run` refuses the 30 rules (about 94 KB) because Antigravity truncates `AGENTS.md` above 24 KB, and ACR renders path-scoped rules into it too ([ADR 0063](0063-acr-replaces-tessl-distribution.md)).

Options considered:

- **Keep failing.** Every merge produces a red run, and the gate says the release failed.
- **Tessl lint and publish stay, failures accepted.** Keeps a dead dependency on a token that will stop working.
- **Stop publishing, keep version assignment.** Releases keep a version, a CHANGELOG entry and a `chore(release)` commit; nothing is published until ACR is unblocked.

## Decision

Stop publishing to Tessl; keep assigning versions.

- `.github/workflows/publish.yml` keeps the Rust gate, diagnostics, unit suites, `scripts/assemble-release.sh` and `scripts/push-release.sh`. It has no Tessl setup, lint, publish or dry-run step.
- `.github/workflows/tests.yml` drops the Tessl lint job.
- `scripts/assemble-release.sh` no longer reads the registry. The next version is the highest manifest version bumped by the highest pending level; its output carries no `registry` or `publish`.
- `scripts/publish-plugin.sh` and its tests are removed. `scripts/bundle-rexlead.sh` stays for a later publish path.
- `rules/ci-safety.md` and `skills/release` keep the Tessl and GitHub-release forms as the contract for any plugin repo that publishes. This repo has no publication channel, so none is owed after a merge here beyond CI on `main`.

## Consequences

- Merges to `main` stop failing on credits. A release is a version, a CHANGELOG entry and a commit, with no artifact.
- Tessl consumers, including a `~/.tessl` install, stay at registry 3.7.0. Rules, skills and hooks changed after 3.7.0 reach nobody until a channel returns.
- The rexlead source bundle ([ADR 0060](0060-rexlead-source-bundle.md)) is no longer written. A future publish path must write it again if its install omits Rust sources.
- The release skill reads this repo as having no channel (Step 3, "Neither"). The workflow is still named `Publish Plugin`; renaming it waits for the ACR publish path.
- Later work must honor: the ACR publish path replaces this decision, and must restore a gate that confirms the published release (`skills/release/verify-github-release.sh`).
