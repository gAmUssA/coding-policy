---
bump: patch
---

### Fixed

- A Rex standup test pins the confirmation waits to their shares of `--timeout` (a quarter, a third, a half, then the rest) by recording the budget handed to the real `Rex.wait_status`.
