---
bump: minor
---
### Changed

- **Releases no longer publish to Tessl**. The publish workflow keeps its Rust gate, diagnostics, suites, version assignment and release commit, and drops the Tessl lint, publish and dry-run steps. `scripts/assemble-release.sh` stops reading the registry. `tests.yml` drops the Tessl lint job. Tessl consumers stay at 3.7.0 until the ACR publish path lands (ADR 0064).

### Removed

- **`scripts/publish-plugin.sh`** and its two test suites. `scripts/bundle-rexlead.sh` stays.
