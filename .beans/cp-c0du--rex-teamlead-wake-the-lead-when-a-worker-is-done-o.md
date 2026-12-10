---
# cp-c0du
title: 'rex-teamlead: wake the lead when a worker is done or blocked (#173)'
status: completed
type: bug
priority: high
tags:
    - gh-173
created_at: 2026-12-08T23:52:23Z
updated_at: 2026-12-09T01:08:13Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/173 — the issue holds the detail and discussion.

- [x] Run `wait` in the background in the skill's wait steps
- [x] Confirm a blocked or finished worker wakes the lead

## Summary of Changes

Step 8 of `skills/rex-teamlead/SKILL.md` runs `wait` as a background command and yields; Steps 14 and 19 run theirs the same way. The wake-up was confirmed in the 2026-12-10 `safe-prompts` round, where a background `wait` returned to the lead on `done`. Option 2 (a worker push) is dropped: it would add a second signal beside the report file.
