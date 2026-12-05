---
bump: patch
---

### Fixed

- The Rex standup short-timeout test runs the real `Rex.wait_status` under an injected Rex clock instead of wall-clock time. The floor on confirmation waits and a distinct label for a spent budget were considered and dropped: a floor runs confirmations past `--timeout` and starves the retries, and a new label hides the open `delivery_unconfirmed` obligation from the lead's `unconfirmed` handling.
