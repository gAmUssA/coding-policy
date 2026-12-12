# Stop Publishing to Tessl

## Status

superseded by 0065

## Date

2026-12-11

## Context

Tessl is sunsetting. Every publish run since its credits ran out ends red ("Out of credits") after the version has landed, and `tessl plugin lint` in `tests.yml` and `publish.yml` depends on the same token. [ADR 0063](0063-acr-replaces-tessl-distribution.md) moved distribution to ACR in stages and kept the Tessl publication gate until one change replaced the publish workflow, the rule and the skill together. ACR cannot publish yet: `acr publish --dry-run` refuses the 30 rules (about 94 KB) because Antigravity truncates `AGENTS.md` above 24 KB, and ACR renders path-scoped rules into it too. [ADR 0060](0060-rexlead-source-bundle.md) wrote the rexlead source bundle inside the Tessl publish script. [ADR 0057](0057-publish-gates-the-exact-rust-source.md) bound publication to the Rust-checked source.

Options considered:

- **Keep failing.** Every merge produces a red run, and the gate says the release failed.
- **Keep Tessl lint and publish, accept the failures.** Keeps a dependency on a token that will stop working.
- **Stop publishing, keep version assignment.** Releases keep a version, a CHANGELOG entry and a `chore(release)` commit; nothing is published until ACR is unblocked.

## Decision

Stop publishing to Tessl and keep assigning versions. This supersedes ADR 0063, ADR 0060 and ADR 0057.

- Carried forward from ADR 0063: distribution moves to ACR in stages; `agent-plugin.yaml` is a manifest the release assembler bumps and no PR edits; its rules-only form is the first stage; skills and hooks join as each stops assuming Tessl; `hooks/rex-team-stop.sh` stays claude-code and codex only.
- Carried forward from ADR 0057: the `rust` job gates the release on one pinned SHA and the `publish` job checks out exactly that SHA. A future publish path publishes that SHA.
- `.github/workflows/publish.yml` keeps the Rust gate, diagnostics, unit suites, `scripts/assemble-release.sh` and `scripts/push-release.sh`. It has no Tessl setup, lint, publish or dry-run step.
- `.github/workflows/tests.yml` replaces the Tessl lint job with `scripts/check-plugin-structure.sh` in the diagnostics job: manifest fields, declared rules and skills, skill front matter, version agreement across the manifests.
- `scripts/assemble-release.sh` no longer reads the registry. The next version is the highest manifest version bumped by the highest pending level; its output carries no `registry` or `publish`.
- `scripts/publish-plugin.sh` and its tests are removed. `scripts/bundle-rexlead.sh` stays for a later publish path.
- `skills/release` Step 3 names a Tessl channel only for a publish path that calls `tessl plugin publish`, and gives an assign-on-merge repo with no channel a Step 7 confirmation of the assigning run (resolved by workflow and merge SHA, concluded `success`, release commit on `main`). `rules/ci-safety.md` keeps the Tessl and GitHub-release forms for any plugin repo that publishes. `rules/context-artifacts.md` Versioning and CHANGELOG defines a repo with no publication channel: it assigns versions and publishes nothing.

## Consequences

- Merges to `main` stop failing on credits. A release is a version, a CHANGELOG entry and a commit, with no artifact.
- Tessl consumers, including a `~/.tessl` install, stay at registry 3.7.0. Rules, skills and hooks changed after 3.7.0 reach nobody until a channel returns.
- The rexlead source bundle is not written. A future publish path must write it again if its install omits Rust sources.
- The workflow is still named `Publish Plugin`; renaming it waits for the ACR publish path.
- Later work must honor: the ACR publish path replaces this decision and restores a gate that confirms the published release (`skills/release/verify-github-release.sh`); it first resolves the 24 KB `AGENTS.md` limit (bean cp-7dfu).
