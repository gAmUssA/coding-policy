---
bump: minor
---
### Added

- **`rex-teamlead standup --ask`**. Sends each ready worker the four-line question (DONE, PLAN, BLOCKED, REPORT), reads its nonce-bound answer file, and fills every other worker from the record; each row reports `ask` as `answered`, `no_answer`, `unparseable`, `refused` or `not_asked`. A busy worker is never interrupted, and the command records no dispatch and changes no state. No schema change. See [ADR 0034](docs/adr/0034-rex-standup-question-round.md), the last piece of the Herdr standup left out by ADR 0028.
