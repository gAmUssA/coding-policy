---
bump: minor
---
### Fixed

- **Step 8 of `skills/rex-teamlead/SKILL.md` runs `wait` in the background** (issue #173). A foreground `wait` left the lead sitting after a worker finished, and a detached one never woke it. The step now says to run it as a background command and yield until it reports, and to run it again on `state: timeout`. Steps 14 and 19 run theirs the same way. A worker-to-lead push stays out: the report file and the worker's Rex status are the two signals, and Trellis shows the live status to the operator.
