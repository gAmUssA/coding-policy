---
bump: minor
---
### Added

- **`rex-teamlead` retrospective cadence (advisory)**. `status` and `standup` report `retro: {due, reason, last_at}`: due when any worker has an assignment and the latest retrospective is 24 hours old or older, or none exists; a team with no assignment is not due. The standup table ends with a `retrospective:` line, and the skill tells the lead to run Step 21 when it is due. Nothing is scheduled and no command refuses. No schema change. See [ADR 0032](docs/adr/0032-rex-retrospective-cadence.md), the cadence half of Herdr's retrospective contract that ADR 0028 left out.
