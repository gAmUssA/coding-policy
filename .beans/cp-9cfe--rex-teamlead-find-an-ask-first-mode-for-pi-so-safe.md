---
# cp-9cfe
title: 'rex-teamlead: find an ask-first mode for pi so --safe can support it'
status: todo
type: task
priority: low
created_at: 2026-12-10T05:47:57Z
updated_at: 2026-12-10T05:47:57Z
---

Follow-up for https://github.com/gAmUssA/coding-policy/issues/203. `spawn --safe` is a usage error for pi: pi 1.8.0 --approve and --no-approve trust project-local files, they are not approval prompts.

Checklist:
- [ ] Re-read `pi --help` and its release notes for a per-launch ask-first mode that beats a bypass config
- [ ] Live-check it with the procedure in `skills/rex-teamlead/references/safe-spawn.md`
- [ ] Add the kind to `safe_flags` and `ASK_FIRST_SINCE` as a schema bump (`skills/rex-teamlead/state-schema.md` Contract)
