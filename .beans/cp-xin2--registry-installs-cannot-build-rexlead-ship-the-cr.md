---
# cp-xin2
title: 'Registry installs cannot build rexlead: ship the crate as a source bundle'
status: in-progress
type: bug
priority: high
created_at: 2026-12-10T06:09:36Z
updated_at: 2026-12-10T06:18:31Z
---

The Tessl registry serves an installed plugin without .rs, .toml and .lock files, so the rexlead crate never reaches a consumer and every rex-team.sh command fails with setup_error. Found in NapTimer at 2.8.0 on 2026-12-10.

- [x] scripts/bundle-rexlead.sh writer; the publish workflow runs it before publishing; the bundle is never committed
- [x] build-rexlead.sh builds from the bundle when rexlead/ is absent; --unpack
- [x] Tests: bundle consumer harness, generator drift gate
- [x] ADR 0055, changelog fragment
- [ ] PR merged, published
- [ ] Registry install of the published version carries the bundle and builds
