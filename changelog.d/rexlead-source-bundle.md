---
bump: patch
---
### Fixed

- **A registry install can build the Rex team lead**. The Tessl registry serves an installed plugin without `.rs`, `.toml` and `.lock` files, so the `rexlead` crate never reached a consumer and every `rex-team.sh` command failed with `setup_error` ("the Rust source is missing") while `tessl install` reported the plugin up to date. Found on 2026-12-10 in NapTimer at 2.8.0: a publish dry run lists the crate, a local-path install carries it, a registry install does not. The plugin now also carries the crate's build inputs as one plain-text bundle, `skills/rex-teamlead/rexlead-source.txt`; `build-rexlead.sh` builds from `rexlead/` when it is there and otherwise unpacks the bundle, checking every file against its digest (ADR 0055). `scripts/bundle-rexlead.sh` writes the bundle and its test fails CI when the bundle is stale. Proven with a fake cargo on a bundle-only plugin (build, locate, five kinds of damaged bundle refused); a real cargo build from the bundle was not run on the authoring machine, whose cargo is older than the crate's `rust-version`.
