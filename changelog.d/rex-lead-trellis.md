---
bump: minor
---
### Added

- **`status` names each worker's Rex `block`, and `down` reports the task's `session` and `workers_left`**. A caller such as a terminal dashboard can map a worker to its pane and close the task's session itself once `down` leaves no worker. Both outputs are additive: no field is renamed or removed, and the record stays at schema version 12. `down` still closes only worker tabs. Proven by `test_status_names_each_workers_block` and `test_down_reports_the_session_and_the_workers_left` in `skills/rex-teamlead/rexlead/tests/session_round.rs`, both shown failing without the change.

### Changed

- **Step 23 of `skills/rex-teamlead/SKILL.md` offers the operator the task's own Rex session to close at round end** (issue #180, Step 23 part only). The operator asked that finished rounds stop leaving sessions behind. Once `down` reports `workers_left: 0` and `attention` reports no open obligation, the lead reports the full session id `down` named as ready to close, with `rex session kill <session>`, and runs it only on the operator's yes. It never closes another session or its own `REX_SESSION`. The lead never kills on its own judgment: a lone tab or its label does not prove the shell is idle, and `rex session kill` ends every program in the session. See [ADR 0051](docs/adr/0051-rex-caller-outputs-and-session-closing.md). This is a process change, hence `minor`. The Step 2 sweep of older sessions and the do-not-rename delivery line from #180 stay open there.
