---
bump: patch
---
### Fixed

- **`rex-teamlead` marker release locks another task before reading it**. `down` read another task's record, classified its version, and tried that task's lock only to migrate an older one, so a busy lock left a read record unmigrated. It now tries the lock first (never waits for it), holds it through the read, validation and migration, and keeps the marker with a warning that the record was not read when the lock is busy. See [ADR 0036](docs/adr/0036-rex-marker-release-locks-before-reading.md), which supersedes ADR 0035. The launcher drops stderr when a command succeeds, so every warning also rides in the JSON result as `warnings` (present only when non-empty), and Step 22 tells the lead to relay it. Closes #128.
