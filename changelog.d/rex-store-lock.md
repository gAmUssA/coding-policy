---
bump: patch
---
### Fixed

- **`rex-teamlead` writers in separate processes no longer lose each other's entries**. The task store saved through one shared temporary file and `authority`, `check`, `package`, `verdict`, attention, `resolve`, `stow` and `retro` read, changed and saved with no lock. A save now uses a temporary file of its own, and those commands run under a per-task advisory lock (`<task>.lock`). Commands that load once and save once (`assign`, `spawn`, `wait`, `down`) stay unlocked, and the schema doc says so. Closes #106.
