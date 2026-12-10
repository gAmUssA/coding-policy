# Safe Spawn

The live check of `--safe` uses a fresh spawn. A repeated `spawn` that reconnects reports `launch` rebuilt from the recorded `allow_all`, not from the argv the live process received.

Supported `--safe` kinds are claude, grok and codex. The operator, never an agent, sets and later restores the bypass value in their own config; an agent edits no config file. The operator then runs `spawn --safe` for a new worker and reads `launch`.

- claude: set `defaultMode` to `bypassPermissions`. `launch` carries `--permission-mode default` and not `bypassPermissions`. A tool action still asks.
- grok: set the permission mode to `bypassPermissions`. `launch` carries `--permission-mode default`. A tool action still asks.
- codex: set approval to `never`. `launch` carries `--ask-for-approval on-request` and `--sandbox workspace-write`, and not `--dangerously-bypass-approvals-and-sandbox`. An action outside the sandbox asks. An edit inside the workspace does not.
- agy, pi and copilot: `spawn --safe` exits 2 `usage_error` before a worker is loaded. The message names the kind. A held worker stays in the mode it started in.

## Recorded CLI contract

Probed on 2026-12-10 with `--help` and `--version` only, no session started. Each row is what the real CLI's own parser did with the flags `--safe` passes:

| CLI | Flags probed with `--version` | Result |
| --- | --- | --- |
| claude 2.1.341 | `--permission-mode default` | exit 0; `--permission-mode bogus` exits 1 and lists the accepted choices |
| grok 1.0.106 | `--permission-mode default` | exit 0; `bogus` is rejected |
| codex-cli 0.174.0 | `--ask-for-approval on-request --sandbox workspace-write` | exit 0 |
| agy 1.5.25, pi 1.8.0, copilot 1.0.123 | none | `--help` lists no ask-first mode |

This proves the flags parse, not that a bypass config loses. Re-record the table when a CLI's major version changes.

`skills/rex-teamlead/SKILL.md` Step 4 is the lead's contract for the flags.
