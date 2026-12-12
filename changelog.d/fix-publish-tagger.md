---
bump: patch
---
### Fixed

- **ACR publish tags as the workflow bot**. The first live publish failed with "Committer identity unknown" when creating the annotated release tag; the Publish step now carries the github-actions[bot] identity, and the wiring test requires it.
