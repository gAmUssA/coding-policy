# Rex --safe Seats grok and codex

## Status

accepted

## Date

2026-12-11

## Context

[ADR 0054](0054-rex-safe-states-ask-first-flags.md) gave `spawn --safe` ask-first flags for claude alone. grok and codex stayed a usage error until a live check showed their `--help` flags beat a bypass config.

A live check on 2026-12-11 ran on the operator's subscriptions, in a scratch repository, with API keys stripped. Both operator configs default to bypass: codex `approval_policy = "never"` with `sandbox_mode = "danger-full-access"`, grok `permission_mode = "always-approve"`.

- grok 1.0.106: `grok -p` with no flag created the file; with `--permission-mode default` the command was not run ("a headless run cannot ask for approval").
- codex-cli 0.174.0: `codex exec` with no flag created the file; `codex --ask-for-approval on-request --sandbox workspace-write exec` was refused ("permission denied"). `untrusted` is not accepted in this version; `on-request` and `never` are.

The 2026-12-10 note in ADR 0054 that grok with the flag created the file disagrees with this check. What differed is not recorded.

Options considered:

- Keep grok and codex a usage error. The live check no longer supports that.
- Seat both, with codex on `on-request`. codex then asks only for what the model escalates past the `workspace-write` sandbox, not per command.
- Seat grok alone until codex has a per-command mode. The sandbox still stops the bypass config's full access.

## Decision

| Kind | `--safe` |
| --- | --- |
| claude | `--permission-mode default`. Supported since `schema_version` 13 |
| grok | `--permission-mode default`. Supported from `schema_version` 15 |
| codex | `--ask-for-approval on-request --sandbox workspace-write`. Supported from `schema_version` 15. Weaker than per-command ask-first |
| agy, pi, copilot | Usage error, unchanged |

- The flags follow the model and effort flags; the interactive launch has no subcommand, so both CLIs parse them as global options.
- Task records go to `schema_version` 15. `ASK_FIRST_SINCE` admits `grok` and `codex` at 15. A record below 15 naming a grok or codex worker with `launch_mode` `ask-first` is `state_corrupt`. The bump is additive: a record at 14 migrates by its version alone.
- `--safe` on a held allow-all or `legacy` grok or codex worker is exit 1 `tier_mismatch`, as for claude.
- `hooks/stop-handoff-hygiene.sh` raises `LIVE_RECORD_SCHEMA` to 15 with `SCHEMA_VERSION`.
- This supersedes the grok and codex rows and the "claude only" sentence of ADR 0054.

## Carried Forward from ADR 0054

Everything else [ADR 0054](0054-rex-safe-states-ask-first-flags.md) decided still holds: claude's flag, `launch_mode` and its pairing with `allow_all`, the migration of older workers, the rebuilt `launch` on reconnect, and the refusal of agy, pi and copilot. Read that record for each decision.

## Consequences

- A lead can seat grok and codex reviewers or developers with `--safe`.
- A `--safe` codex worker still edits its worktree without asking. A lead that needs per-command approval uses claude or grok.
- The live evidence is headless. The interactive probe in `skills/rex-teamlead/references/safe-spawn.md` runs on the candidate; `wait` reporting `done` removes the kind from `safe_flags` and from `ASK_FIRST_SINCE`.
- The codex refusal was the sandbox denying the write, not an approval prompt. An interactive codex probe may stop at that denial and report `done`. Whether that keeps codex is open for the lead.
