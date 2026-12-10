---
bump: minor
---

### Added

- **A Rex round can carry a title in its tab names** (ADR 0059). `up --title` stores `title` on the task record at `schema_version` 14, and `spawn` and `assign` prefix the worker tab with it. A record below 14 migrates to `title: null`. `board` tasks include `title`.
