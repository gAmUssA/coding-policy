---
# cp-f9vh
title: 'rex-teamlead: find an ask-first mode for agy so --safe can support it'
status: todo
type: task
priority: low
created_at: 2026-12-10T05:47:57Z
updated_at: 2026-12-10T05:47:57Z
---

Follow-up for https://github.com/gAmUssA/coding-policy/issues/203. `spawn --safe` is a usage error for agy: agy 1.5.25 --help lists --dangerously-skip-permissions and --mode accept-edits, auto, plan, and no ask-first mode.

Checklist:
- [ ] Re-read `agy --help` and its release notes for a per-launch ask-first mode that beats a bypass config
- [ ] Live-check it with the procedure in `skills/rex-teamlead/references/safe-spawn.md`
- [ ] Add the kind to `safe_flags` and `ASK_FIRST_SINCE` as a schema bump (`skills/rex-teamlead/state-schema.md` Contract)
