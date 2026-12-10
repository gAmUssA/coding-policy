---
# cp-m8ng
title: retire the rex-board skill and its terminal view (ADR 0058)
status: completed
type: task
priority: normal
created_at: 2026-12-10T13:09:19Z
updated_at: 2026-12-10T13:09:19Z
---

Trellis is the live board. Operator decision 2026-12-10: retire now, major bump.

- [x] Remove skills/rex-board, board-view.sh and their tests
- [x] Keep rex-team.sh board and its JSON for Trellis
- [x] ADR 0058, manifest, README and rule carve-out updated

## Summary of Changes

Removed the rex-board skill, board-view.sh, test_board_view.sh, the board_terminal Rust test, the Terminal View section of references/board.md, the manifest entry, the README row and the script-delegation carve-out. rex-team.sh board and its JSON stay. ADR 0058 supersedes the skill and view part of ADR 0046.
