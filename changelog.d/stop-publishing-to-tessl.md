---
bump: minor
---
### Changed

- **Releases no longer publish to Tessl**. The publish workflow keeps its Rust gate, diagnostics, suites, version assignment and release commit, and drops the Tessl lint, publish and dry-run steps. `scripts/assemble-release.sh` stops reading the registry. `tests.yml` replaces the Tessl lint job with `scripts/check-plugin-structure.sh`, which checks the manifests, declared rules and skills, skill front matter and version agreement. The release skill names a Tessl channel only for a publish path that calls `tessl plugin publish`, so this repo reads as having no channel. `rules/context-artifacts.md` Versioning and CHANGELOG defines that mode: versions are assigned and nothing is published. ADR 0064 supersedes ADRs 0057, 0060 and 0063. README.md, changelog.d/README.md and the script headers that described registry-based versions and publication now match. Tessl consumers stay at 3.7.0 until the ACR publish path lands (ADR 0064).

### Removed

- **`scripts/publish-plugin.sh`** and its two test suites. `scripts/bundle-rexlead.sh` stays.
