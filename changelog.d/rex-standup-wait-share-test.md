---
bump: patch
---

### Fixed

- A Rex standup test pins the confirmation waits to their shares of `--timeout` (a quarter of what is left, then nothing once it is spent) by recording the budget handed to the real `Rex.wait_status`.
