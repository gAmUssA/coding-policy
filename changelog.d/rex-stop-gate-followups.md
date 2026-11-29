---
bump: patch
---
### Fixed

- **The Rex Stop gate holds a lead once when it cannot run, and never a worker**. A missing or failing `python3` made `hooks/rex-team-stop.sh` allow the stop silently; it now holds a lead once with a structured block, and every failure-path hold (the wrapper's and the gate's own) requires the marker `team up` leaves in a lead's terminal (`leads/<session id>`, a versioned one-line file), because `REX_SESSION` alone marks nothing; a terminal with `REX_TEAM_ROLE` (a Rex worker) is never held. The gate's docstring now matches its behavior, its shell test has an entry-point guard and needs no interpreter of its own, and its failure test drives a real bad input instead of replacing the evaluator. See [ADR 0029](docs/adr/0029-rex-stop-gate-failure-handling.md), which supersedes the wrapper clause of ADR 0027. Closes #111.
