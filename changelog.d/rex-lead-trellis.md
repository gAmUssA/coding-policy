---
bump: patch
---
### Added

- **`status` names each worker's Rex `block`, and `down` reports the task's `session` and `workers_left`**. A caller such as a terminal dashboard can map a worker to its pane and close the task's session itself once `down` leaves no worker. Both outputs are additive: no field is renamed or removed, and the record stays at schema version 12. `down` still closes only worker tabs. Proven by `test_status_names_each_workers_block` and `test_down_reports_the_session_and_the_workers_left` in `skills/rex-teamlead/rexlead/tests/session_round.rs`, both shown failing without the change.

### Changed

- **Step 23 of `skills/rex-teamlead/SKILL.md` closes the task's own Rex session at round end** (issue #180, Step 23 part only). The operator asked that finished rounds stop leaving sessions behind. The lead runs `rex session kill <session>` only on the full session id `down` reported, only with no worker left, no open obligation and nothing but the team's `shell` block in the session, and never on its own `REX_SESSION`; otherwise it tells the operator. The Step 2 sweep of older sessions and the do-not-rename delivery line from #180 stay open there.
