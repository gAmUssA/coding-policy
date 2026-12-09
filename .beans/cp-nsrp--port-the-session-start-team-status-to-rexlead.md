---
# cp-nsrp
title: Port the session-start team status to rexlead
status: completed
type: task
priority: normal
created_at: 2026-12-09T01:21:30Z
updated_at: 2026-12-09T02:16:36Z
---

Port the session-start team status from Python into `rexlead` (ADR 0052, superseding 0048).

- [x] `build-rexlead.sh --locate --path`: JSON answer on stdout, bare path on descriptor 3
- [x] Share the board's no-follow, capped regular-file reader (`src/regular.rs`)
- [x] Share the installed-plugin test fixture in `tests/support`
- [x] `rexlead --session-start-status` (`src/session_status.rs`): non-owner reader, one shared Rex deadline, block-id allowlist
- [x] `hooks/rex-team-status.sh` locates rexlead and never builds it; delete `hooks/rex_team_status.py`
- [x] Cold or failed rexlead: unknown status whenever records may exist (rexlead's home resolution, proven absence)
- [x] Cold probe: stat a symlinked ancestor's target and keep the directory name verbatim
- [x] Cold probe: list entries by name with find, so denied metadata and shell glob options cannot hide a record
- [x] Shell, host and macOS end-to-end tests, each new one shown failing without its fix
- [x] ADR 0052, ADR 0048 superseded, state-schema.md, README and a patch changelog fragment

## Summary of Changes

The session-start team status runs in Rust as `rexlead --session-start-status`, sharing the crate's schema version, JSON and timestamp code; the Python reader is gone. The hook finds the binary through the locator's descriptor-3 path and never builds. With no usable rexlead, a terminal whose records directory may hold task records sees one `state unknown` status instead of nothing. Decision recorded in ADR 0052.
