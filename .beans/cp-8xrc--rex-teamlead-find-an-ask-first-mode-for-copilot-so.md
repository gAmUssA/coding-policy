---
# cp-8xrc
title: 'rex-teamlead: find an ask-first mode for copilot so --safe can support it'
status: scrapped
type: task
priority: low
created_at: 2026-12-10T05:47:57Z
updated_at: 2026-12-17T21:08:16Z
---

Follow-up for https://github.com/gAmUssA/coding-policy/issues/203. `spawn --safe` is a usage error for copilot: copilot 1.0.123 has no flag that forces prompts, and defaultPermissionMode allow-all in its config or an inherited COPILOT_ALLOW_ALL bypasses them.

Checklist:
- [ ] Re-read `copilot --help` and its release notes for a per-launch ask-first mode that beats a bypass config
- [ ] Live-check it with the procedure in `skills/rex-teamlead/references/safe-spawn.md`
- [ ] Add the kind to `safe_flags` and `ASK_FIRST_SINCE` as a schema bump (`skills/rex-teamlead/state-schema.md` Contract)

## Reasons for Scrapping

Copilot CLI 1.0.127 has assisted approval and tool denial. Neither guarantees a human prompt over an allow-all default. Retain the existing fail-closed --safe refusal. Revisit only if a supported override can be verified using references/safe-spawn.md. No schema change.
