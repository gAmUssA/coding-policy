---
bump: patch
---
### Fixed

- **Releasing the lead marker validates other rounds and asks Rex**. `down` kept or removed the marker from a partial check of other task records and trusted their stored workers. It now validates every other record with the shared record validator (without migrating it), keeps the marker for a malformed record, one that names another task than its file, or one of a version it does not read, and keeps it for a record bound to this terminal only when Rex confirms one of its worker blocks is live; Rex unable to answer keeps it with a warning. The marker warnings go to the stream `main` hands the team, and the tests assert them. See [ADR 0031](docs/adr/0031-rex-marker-release-reads-live-state.md), which supersedes ADR 0030's marker lifecycle. Closes #118.
