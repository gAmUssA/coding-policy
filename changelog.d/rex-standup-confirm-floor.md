---
bump: patch
---

### Fixed

- `standup --ask` reports `no_answer` (with the budget note) instead of `unconfirmed` when only the shared `--timeout` ran out before a copilot worker's status moved. The `delivery_unconfirmed` obligation stays open, so a later ask never pastes over the unsubmitted question. Each confirmation wait is at least `SUBMIT_MIN_WAIT_SEC`, so a short timeout or many copilot workers cannot turn a slow status update into a false unconfirmed.
