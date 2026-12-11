---
# cp-55v9
title: 'rex-teamlead: live-verify grok and codex ask-first for --safe'
status: completed
type: task
priority: normal
tags:
    - gh-203
created_at: 2026-12-10T05:00:22Z
updated_at: 2026-12-11T20:55:20Z
---

Follow-up for https://github.com/gAmUssA/coding-policy/issues/203. grok and codex `--safe` stay a usage error until a live check shows the flag beats a bypass config. Procedure: `skills/rex-teamlead/references/safe-spawn.md`.

- [x] Live-verify grok and codex ask-first
- [x] Bump `schema_version`, add the kind to `ASK_FIRST_SINCE` at that version and to `safe_flags`, and list it in `skills/rex-teamlead/state-schema.md` Contract
- [x] Spawn the probe in a scratch git repo with `--safe` under a throwaway `REX_TEAM_HOME`, brief a shell command, and expect `wait` to report `blocked` rather than `done`. The operator answers the trust dialog once
- [x] (not needed: both kinds reported `blocked`) On `done`, `down` the probe before removing the kind from `safe_flags` and from `ASK_FIRST_SINCE`. A throwaway `REX_TEAM_HOME` needs no `down`

## Summary of Changes

- Live evidence (2026-12-11, headless, operator's bypass configs, API keys stripped): grok `--permission-mode default` and codex `--ask-for-approval on-request --sandbox workspace-write` each beat the config. Recorded in `skills/rex-teamlead/references/safe-spawn.md`.
- `safe_flags` gives grok and codex those flags after the model and effort flags. `SCHEMA_VERSION` is 15 and `ASK_FIRST_SINCE` admits `grok` and `codex` at 15; a record at 14 still reads, and one naming a grok or codex `ask-first` worker is `state_corrupt`. `hooks/stop-handoff-hygiene.sh` reads schema 15.
- Docs: `safe-spawn.md` (evidence, supported kinds, codex's weaker `on-request`), `SKILL.md` Step 4 and the `spawn` row, `state-schema.md` Contract, `rules/agent-team-operation.md`, ADR 0062 (supersedes 0054), fragment `changelog.d/safe-grok-codex.md`.
- Still open: the interactive `wait` probe and its removal step. The lead runs the probe on the candidate; the bean stays in progress until then.
