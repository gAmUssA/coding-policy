---
bump: patch
---

### Fixed

- `standup --ask` no longer opens a `delivery_unconfirmed` obligation when only the shared `--timeout` ran out before a copilot worker's status moved; the row reports `no_answer`. Each confirmation wait is at least `SUBMIT_MIN_WAIT_SEC`, so a short timeout or many copilot workers cannot turn a slow status update into a false unconfirmed.
