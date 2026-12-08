---
bump: minor
---
### Added

- **Session start reports the live Rex team.** `hooks/rex-team-status.sh` restores what the removed Herdr team-status hook did: in a Rex terminal it names each live worker as `<task>/<role> (<agent>) <state>`. It reads task records without writing and reports `unknown` for a state Rex cannot vouch for (ADR 0048).
