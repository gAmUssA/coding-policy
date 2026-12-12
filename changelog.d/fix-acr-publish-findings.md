---
bump: patch
---
### Fixed

- **ACR publish path hardening**. A release with missing or failed assets no longer counts as released, a failed local tag read stops the publish instead of reading as "no tag", the newer-tip guard is a tested script, the workflow gating has a wiring test, and the release skill binds the version `assigned-version.sh` printed before verifying the release.
