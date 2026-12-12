---
bump: minor
---
### Added

- **ACR publish path, off by default**. The publish workflow can install a pinned `acr` and tag and publish the release commit, only while the repository variable `ACR_PUBLISH` is `true` (`scripts/install-acr.sh`, `scripts/publish-acr.sh`, `skills/release/github-release-version.sh`). The release skill and `rules/ci-safety.md` read a workflow-tagged GitHub release. ADR 0065 records it. ACR still refuses the 30 rules (24 KB Antigravity `AGENTS.md` limit), so the switch stays off.
