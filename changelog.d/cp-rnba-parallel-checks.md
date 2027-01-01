---
bump: patch
---
### Changed

- **Independent CI checks now run in parallel.** Rust, bootstrap and Linux checks use one pinned release commit. Linux runs two groups from a single suite inventory. The serial command is unchanged. See [ADR 0080](docs/adr/0080-parallel-release-checks.md).
- **Local verification checks Pyright discovery.** Contributors need Pyright on PATH for the test suite. The Cargo guard now uses a small offline project while the full Rex suite still runs in place.
