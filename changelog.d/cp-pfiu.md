---
bump: minor
---
### Changed

- **Install guidance independently of hosted review.** ACR guidance and web-only checks need no Codex credential. Explicit reviewer enrollment verifies the destination and authority before seeding a missing secret. Refresh leaves credentials alone (ADR 0070).
