---
bump: patch
---
### Fixed

- **`rex-teamlead` marker release migrates the older records it reads**. `down` read other tasks' records of an older schema without migrating them, against the owner-migrates policy. It now loads a record of version 7 up to the current one through the owner's migration before deciding, with the other task's lock only tried (`Store.locked(wait=False)`): a busy lock keeps the marker with a warning and leaves the record alone, which keeps two concurrent `down` calls from deadlocking. See [ADR 0035](docs/adr/0035-rex-marker-release-migrates-by-try-lock.md), which supersedes ADR 0031. Closes #120.
