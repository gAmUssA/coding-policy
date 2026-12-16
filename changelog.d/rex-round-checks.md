---
bump: minor
---
### Changed

- Rex Team Lead runs quick checks before expensive suites with `check --fail-fast`. Existing callers still run all checks by default. A candidate needs a complete passing run. The lead reports review delays and saves a handoff after two timed-out waits for one reviewer or tester assignment.
- The packaged Rex launcher resolves a resumed terminal's lead session without the hooks directory. The launcher and idle-session scan share the same bounded reads.
