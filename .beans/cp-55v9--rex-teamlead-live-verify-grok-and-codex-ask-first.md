---
# cp-55v9
title: 'rex-teamlead: live-verify grok and codex ask-first for --safe'
status: todo
type: task
priority: normal
tags:
    - gh-203
created_at: 2026-12-10T05:00:22Z
updated_at: 2026-12-10T05:00:22Z
---

Follow-up for https://github.com/gAmUssA/coding-policy/issues/203. grok and codex `--safe` stay a usage error until a live check shows the flag beats a bypass config. Procedure: `skills/rex-teamlead/references/safe-spawn.md`.

- [ ] live-verify grok and codex ask-first, then add them to safe_flags (a schema bump)
- [ ] Bump `schema_version`, add the kind to `ASK_FIRST_SINCE` at that version and to `safe_flags`, and list it in `skills/rex-teamlead/state-schema.md` Contract
- [ ] Spawn the probe in a scratch git repo with `--safe` under a throwaway `REX_TEAM_HOME`, brief a shell command, and expect `wait` to report `blocked` rather than `done`. The operator answers the trust dialog once
- [ ] On `done`, `down` the probe before removing the kind from `safe_flags` and from `ASK_FIRST_SINCE`. A throwaway `REX_TEAM_HOME` needs no `down`
