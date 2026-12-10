---
bump: major
---
### Removed

- **The `rex-board` skill and `skills/rex-teamlead/board-view.sh` are retired** (ADR 0058). [Trellis](https://github.com/gAmUssA/trellis) is the live board: it follows each agent's status per bean, and reads `rex-team.sh board`. That command and its JSON contract stay, so the operator's own tools and Trellis keep working. The `watch` terminal view, its tests, the `board_terminal` Rust test and the `rules/script-delegation.md` carve-out for `board-view.sh` go with it. A consumer that installed the skill loses it; update with `tessl update --force` or reinstall.

### Changed

- **The README names Trellis as the live board.** A request for a board of every task is `rex-team.sh board` (`skills/rex-teamlead/references/board.md`), or Trellis.
