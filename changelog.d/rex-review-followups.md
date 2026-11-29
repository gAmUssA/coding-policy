---
bump: patch
---
### Fixed

- **`rex-teamlead` follow-ups from #120, #122 and #125**. The lead-marker warnings now say what to do (check permissions or restore or remove an unreadable or malformed record, update coding-policy for a newer schema, check `rex whoami` when Rex cannot confirm workers). The standup budget arithmetic is `budget_left` and is tested directly, and the standup tests no longer replace `Rex.wait_status`; the silent-worker test drives the real wait. SKILL.md Step 21 keeps its directive without the rationale, the `standup --ask` obligation bullet is split in two, and the `standup` row points at `ASK_TIMEOUT_SEC` and `ASK_TIMEOUT_MAX_SEC` instead of restating the bounds. The owner-migration half of #120 stays open. Closes #122 and #125.
