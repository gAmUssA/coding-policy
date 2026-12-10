# Rex --safe States Ask-First Flags

## Status

accepted

## Date

2026-12-10

## Context

`spawn --safe` omitted each kind's allow-all flags (ADR 0037, ADR 0039, ADR 0040). A bypass value in the operator's own config stayed in force: claude and grok permission mode, codex approval and sandbox, copilot `defaultPermissionMode` set to `allow-all`, and an inherited `COPILOT_ALLOW_ALL` (issue #203).

A live check on 2026-12-10 (subscription, no API keys, a scratch directory, no config edits; the operator's `~/.claude/settings.json` has `defaultMode: bypassPermissions`) showed claude `--permission-mode default` beats that bypass: no flag created the file with 0 denials, and the flag left the file uncreated with 1 denial ("needs your approval"). grok with the same flag created the file. `codex exec --ask-for-approval` is rejected (`exec` has no `-a`).

Options considered:

- Keep omitting the flags. The operator's config still decides.
- Unset `COPILOT_ALLOW_ALL` for a copilot worker. A `defaultPermissionMode` of `allow-all` in config still bypasses prompts.
- Pass each kind's documented ask-first flags, and refuse `--safe` for a kind whose `--help` lists none.
- Support a kind only once a live check proves its flag beats a bypass config.
- Rebuild `launch` from `allow_all` alone. A `false` bit cannot tell a 2.8.0 `--safe` launch from an ask-first one.

## Decision

| Kind | `--safe` |
| --- | --- |
| claude | `--permission-mode default`. Supported |
| grok, codex | Deferred until a live check shows the `--help` flag beats a bypass config. Usage error until then |
| agy, pi, copilot | Usage error. `--help` lists no ask-first flag |

- `--safe` passes ask-first flags for claude only.
- grok, codex, agy, pi and copilot refuse `--safe` with exit 2 `usage_error` before a worker is loaded. The message names the kind. No worker environment is changed to clear an inherited bypass.
- `--safe` on a live allow-all claude worker stays exit 1 `tier_mismatch`. A refused kind exits 2 before that check.
- Task records go to `schema_version` 13 with worker `launch_mode` (`allow-all`, `ask-first`, `legacy`). An older worker migrates to `allow-all` when `allow_all` is true, otherwise `legacy`. At 13, `launch_mode` `allow-all` if and only if `allow_all` is true; `ask-first` and `legacy` require `allow_all` false; `ask-first` is admitted by `ASK_FIRST_SINCE` (`claude` at 13). Every mismatch is `state_corrupt` naming `launch_mode`.
- This supersedes the `--safe` sentences of [ADR 0037](0037-rex-workers-start-allow-all.md), [ADR 0039](0039-rex-seats-copilot.md) and [ADR 0040](0040-rex-seats-agy.md).

## Carried Forward from ADR 0037

Everything else [ADR 0037](0037-rex-workers-start-allow-all.md) decided still holds: allow-all by default, the allow-all flags, the `allow_all` boolean at `schema_version` 9, migration of older workers to `false`, and `tier_mismatch` when `--safe` meets a live allow-all worker. Read that record for each decision.

## Carried Forward from ADR 0039

Everything else [ADR 0039](0039-rex-seats-copilot.md) decided still holds: copilot on the launch table, allow-all as `COPILOT_ALLOW_ALL=true` plus `--allow-all-tools --allow-all-paths --no-ask-user`, the Enter retry, and `schema_version` 11. Read that record for each decision.

## Carried Forward from ADR 0040

Everything else [ADR 0040](0040-rex-seats-agy.md) decided still holds: agy on the launch table, allow-all as `--dangerously-skip-permissions`, the trust dialog as `not_ready`, and `schema_version` 12. Read that record for each decision.

[ADR 0038](0038-rex-seats-pi-as-developer-only.md) is unchanged. Pi's `--approve` stays allow-all.

## Consequences

- A user-level `defaultMode: bypassPermissions` loses to `--permission-mode default` in headless `claude -p`.
- grok and codex stay allow-all until the follow-up in `skills/rex-teamlead/references/safe-spawn.md`.
- agy, pi and copilot cannot be seated with `--safe`.
- A reconnected `launch` follows the recorded `launch_mode`: `ask-first` reports claude's flags, `allow-all` reports the allow-all flags, and `legacy` reports the agent argv with no permission flags. `--safe` on a `legacy` claude worker is `tier_mismatch`.
- A follow-up live check uses a fresh spawn.
- Adding an `ask-first` kind is a `schema_version` bump that adds it to `ASK_FIRST_SINCE`, and `skills/rex-teamlead/state-schema.md` Contract lists it; run the probe under a throwaway `REX_TEAM_HOME`, or `down` it before removing the kind from `safe_flags`.
