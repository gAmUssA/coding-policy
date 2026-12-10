---
bump: minor
---
### Fixed

- **A registry install can build the Rex team lead**. The Tessl registry serves an installed plugin without `.rs`, `.toml` and `.lock` files, so the `rexlead` crate never reached a consumer and every `rex-team.sh` command failed with `setup_error` ("the Rust source is missing") while `tessl install` reported the plugin up to date. Found on 2026-12-10 in NapTimer at 2.8.0: a publish dry run lists the crate, a local-path install carries it, a registry install does not. The published plugin now also carries the crate's build inputs as one plain-text bundle, `skills/rex-teamlead/rexlead-source.txt`, written by the publish workflow with `scripts/bundle-rexlead.sh` just before the publish and never committed. `build-rexlead.sh` builds from `rexlead/` when it is there and otherwise unpacks the bundle, checking every file against its digest; `--unpack <dir>` writes the verified source for a by-hand build (ADR 0055). Proven with a fake cargo on a bundle-only plugin (build, locate, five kinds of damaged bundle refused) and by a publish dry run that lists the untracked bundle; a git-ignored bundle is not packed, so the path must stay out of `.gitignore`.
