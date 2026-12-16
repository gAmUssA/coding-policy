---
bump: minor
---
### Changed

- Rex Team Lead runs quick checks before expensive suites with `check --fail-fast`. Existing callers still run all checks by default. A candidate needs a complete passing run. The lead reports review delays and saves a handoff after two timed-out waits for one reviewer or tester assignment.
- The packaged Rex launcher resolves a resumed terminal's lead session without the hooks directory. The launcher and idle-session scan share the same bounded reads.
- An earlier session can look idle between assignments. The lead now warns about concurrent rounds and requires confirmation that the named round has finished before closing it.

### Added

- Rex Team Lead can ask local Clef or Perplexity Decider for a second opinion on overlapping findings. Hosted TypeSafe Jev requires explicit permission for each pair. Advice is off by default and cannot clear a blocker or grant a repair.
