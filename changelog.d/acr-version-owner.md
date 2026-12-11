---
bump: minor
---
### Changed

- **The release assembler and the changelog guard know the ACR manifest**. When a root `agent-plugin.yaml` exists, `scripts/assemble-release.sh` sets its single top-level `version:` line to the release version (exit 2 before any write when it has none or several), `scripts/push-release.sh` adds it to the release commit when present, and `scripts/check-changelog-fragment.sh` treats it as shipped content and refuses a PR that edits its `version:`. `rules/context-artifacts.md` applies to it. No manifest exists yet, so nothing changes until the ACR manifest lands (bean `cp-7dfu`, step 1). A new or edited manifest whose `version:` is not exactly one `version: X.Y.Z` line fails the guard, with the same predicate the assembler uses. Tests: four checks fail against the old scripts, all pass now.
