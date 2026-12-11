---
# cp-xin2
title: 'Registry installs cannot build rexlead: ship the crate as a source bundle'
status: completed
type: bug
priority: high
created_at: 2026-12-10T06:09:36Z
updated_at: 2026-12-11T01:37:07Z
---

The Tessl registry serves an installed plugin without .rs, .toml and .lock files, so the rexlead crate never reaches a consumer and every rex-team.sh command fails with setup_error. Found in NapTimer at 2.8.0 on 2026-12-10.

- [x] scripts/bundle-rexlead.sh writer; the publish workflow runs it before publishing; the bundle is never committed
- [x] build-rexlead.sh builds from the bundle when rexlead/ is absent; --unpack
- [x] Tests: bundle consumer harness, generator drift gate
- [x] ADR 0060, changelog fragment
- [x] PR merged, published
- [x] Registry install of the published version carries the bundle and builds

## Summary of Changes

- PR #209 merged; the publish workflow released 3.3.0 (run 48689685829, moderation pass).
- The published plugin carries `skills/rex-teamlead/rexlead-source.txt`. `scripts/publish-plugin.sh` writes it into a staging copy of the tracked files and publishes from there; the checkout is never written (ADR 0060).
- Checked on 2026-12-10: a registry install of 3.3.0 into an empty project carries the bundle, `build-rexlead.sh --unpack` writes 38 files identical to the crate's `src/`, `build-rexlead.sh` builds, and `rex-team.sh board` exits 0.
