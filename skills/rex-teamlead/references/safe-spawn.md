# Safe Spawn

A follow-up live check uses a fresh spawn. A kind is supported only once a live check proves its ask-first flag beats a bypass config.

Supported `--safe` kind: claude. grok, codex, agy, pi and copilot: `spawn --safe` exits 2 `usage_error` before a worker is loaded. The message names the kind. A held worker stays in the mode it started in.

## Claude live check

Recorded 2026-12-10 on the operator's subscription, no API keys, a scratch directory, no config edits. The operator's `~/.claude/settings.json` has `defaultMode: bypassPermissions`.

- `claude -p "touch ctl.txt via Bash"` with no flag: the file was created. 0 permission denials.
- `claude -p` with `--permission-mode default`: the file was not created. 1 permission denial ("needs your approval"). The flag beats a bypass default.

`spawn --safe` for claude passes `--permission-mode default`. `launch` carries that flag and not `bypassPermissions`.

## Recorded CLI contract

Probed on 2026-12-10 with `--help` and `--version` only, no session started, except the claude live check above and the grok and codex notes below. Each row is what the real CLI's own parser did with the flags then under consideration:

| CLI | Flags probed | Result |
| --- | --- | --- |
| claude 2.1.341 | `--permission-mode default` | `--version` exit 0; `bogus` exits 1 and lists the accepted choices. `default` parses but is not in `--help` choices (`manual` is). The live check above shows the flag beats a bypass default |
| grok 1.0.106 | `--permission-mode default` | `--version` exit 0; `bogus` is rejected. A headless `grok -p` with the flag created the file, the same as with no flag. Headless mode may auto-approve. Not support |
| codex-cli 0.174.0 | `--ask-for-approval on-request --sandbox workspace-write` | `--version` exit 0. `codex exec --ask-for-approval` is rejected (`exec` has no `-a`). The interactive flag is unverified. Not support |
| agy 1.5.25, pi 1.8.0, copilot 1.0.123 | none | `--help` lists no ask-first mode |

Re-record the table when a CLI's major version changes.

## Follow-up: grok and codex

Once a flag is believed to ask, adding the kind is a `schema_version` bump that adds it to `ASK_FIRST_SINCE` at that version and to `safe_flags`. `skills/rex-teamlead/state-schema.md` Contract lists it.

Spawn a probe worker in a scratch git repo with `--safe`, under a throwaway `REX_TEAM_HOME`. Give it a brief to run a shell command. Expect `wait` to report `blocked` rather than `done`. The operator answers the agent's trust dialog once.

`wait` reporting `blocked` keeps the kind. `wait` reporting `done` means the flag did not ask: `down` the probe before removing the kind from `safe_flags` and from `ASK_FIRST_SINCE`. A throwaway `REX_TEAM_HOME` needs no `down`.

`skills/rex-teamlead/SKILL.md` Step 4 is the lead's contract for the flags.
