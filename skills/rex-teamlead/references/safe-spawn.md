# Safe Spawn

The live check of `--safe` uses a fresh spawn. A repeated `spawn` that reconnects reports `launch` rebuilt from the recorded `allow_all`, not from the argv the live process received.

Supported `--safe` kinds are claude, grok and codex. Set the operator config to the bypass value, run `spawn --safe` for a new worker, and read `launch`.

- claude: set `defaultMode` to `bypassPermissions`. `launch` carries `--permission-mode default` and not `bypassPermissions`. A tool action still asks.
- grok: set the permission mode to `bypassPermissions`. `launch` carries `--permission-mode default`. A tool action still asks.
- codex: set approval to `never`. `launch` carries `--ask-for-approval on-request` and `--sandbox workspace-write`, and not `--dangerously-bypass-approvals-and-sandbox`. An action outside the sandbox asks. An edit inside the workspace does not.
- agy, pi and copilot: `spawn --safe` exits 2 `usage_error` before a worker is loaded. The message names the kind. A held worker stays in the mode it started in.

`skills/rex-teamlead/SKILL.md` Step 4 is the lead's contract for the flags.
