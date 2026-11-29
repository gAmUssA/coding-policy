---
bump: minor
---
### Added

- **`rex-teamlead standup --ask`**. Sends each ready worker the four-line question (DONE, PLAN, BLOCKED, REPORT), reads its nonce-bound answer file, and fills every other worker from the record; each row reports `ask` (`answered`, `no_answer`, `unparseable`, `refused`, `unconfirmed`, `rex_failed`, `blocked`, `error` or `not_asked`) and the worker's state as observed after the wait. A busy worker is never interrupted. The command records no dispatch; it opens an obligation only for a paste it cannot confirm or a question that ends the turn blocked or in error, and its waits share one `--timeout` budget. No schema change. See [ADR 0034](docs/adr/0034-rex-standup-question-round.md), the last piece of the Herdr standup left out by ADR 0028.
