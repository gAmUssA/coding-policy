---
bump: patch
---
### Fixed

- **`rex-teamlead` writers in separate processes no longer lose each other's entries**. The task store saved through one shared temporary file and `authority`, `check`, `package`, `verdict`, attention, `resolve`, `stow` and `retro` read, changed and saved with no lock. A save now uses a temporary file of its own, and every command that writes the record runs under a per-task advisory lock (`<task>.lock`, reentrant): whole-command for `up`, `assign`, `diagnose`, `down`, `resolve`, `stow` and `retro`, and a short re-read-and-save section for `check`, `spawn` and the ledger and attention notes, so slow work never holds it. Closes #106.
