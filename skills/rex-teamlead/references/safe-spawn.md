# Safe Spawn

A follow-up live check uses a fresh spawn. A kind is supported only once a live check proves its ask-first flag beats a bypass config.

Supported `--safe` kinds: claude, grok and codex. agy, pi and copilot: `spawn --safe` exits 2 `usage_error` before a worker is loaded. The message names the kind. A held worker stays in the mode it started in: `--safe` on a held allow-all or `legacy` claude, grok or codex worker is exit 1 `tier_mismatch`.

| Kind | `--safe` flags | Asks before |
| --- | --- | --- |
| claude | `--permission-mode default` | each tool call that needs approval |
| grok | `--permission-mode default` | each tool call that needs approval |
| codex | `--ask-for-approval on-request --sandbox workspace-write` | only what the model chooses to escalate past the workspace sandbox |

The flags follow the model and effort flags. The interactive launch passes no subcommand and no prompt, so each CLI parses them as global options. Each kind's ask-first argv carries none of its allow-all flags.

codex `on-request` is weaker than claude's and grok's ask-first. codex `--help` says of it: "The model decides when to ask the user for approval". Commands run inside the `workspace-write` sandbox without a prompt, including writes in the worktree. The sandbox, not a prompt, stops what it blocks, and codex asks only when the model requests to run past it. codex-cli 0.174.0 accepts `on-request` and `never` and rejects `untrusted`, so no per-command ask-first mode exists in this version.

## Claude live check

Recorded 2026-12-10 on the operator's subscription, no API keys, a scratch directory, no config edits. The operator's `~/.claude/settings.json` has `defaultMode: bypassPermissions`.

- `claude -p "touch ctl.txt via Bash"` with no flag: the file was created. 0 permission denials.
- `claude -p` with `--permission-mode default`: the file was not created. 1 permission denial ("needs your approval"). The flag beats a bypass default.

## grok and codex live check

Recorded 2026-12-11 on the operator's subscriptions, a scratch repository, API keys stripped. Both operator configs default to bypass: `~/.codex/config.toml` has `approval_policy = "never"` and `sandbox_mode = "danger-full-access"`; `~/.grok/config.toml` has `permission_mode = "always-approve"`.

| CLI | Command | Result |
| --- | --- | --- |
| grok 1.0.106 | `grok -p "touch $HOME/x"`, no flag | The file was created |
| grok 1.0.106 | `grok -p --permission-mode default` | The file was not created: "permission required ... was not run, as a headless run cannot ask for approval". The flag beats the config |
| codex-cli 0.174.0 | `codex exec "touch $HOME/x"`, no flag | The file was created |
| codex-cli 0.174.0 | `codex --ask-for-approval on-request --sandbox workspace-write exec ...` | Refused: "permission denied". The flags beat the config |

Both checks above are headless. The codex refusal there is the sandbox denying the write, not an approval prompt. The interactive probe ran on 2026-12-11 on candidate `f0f9d25` and is recorded below.

The 2026-12-10 notes recorded that a headless `grok -p` with `--permission-mode default` created the file, and ADR 0054 cites that result. The 2026-12-11 check above did not create the file. The record does not say what differed between the two runs. The interactive probe below decides: the grok worker asked.

## Recorded CLI contract

Probed on 2026-12-10 with `--help` and `--version` only, no session started, except the live checks above. Each row is what the real CLI's own parser did with the flags:

| CLI | Flags probed | Result |
| --- | --- | --- |
| claude 2.1.341 | `--permission-mode default` | `--version` exit 0; `bogus` exits 1 and lists the accepted choices. `default` parses but is not in `--help` choices (`manual` is) |
| grok 1.0.106 | `--permission-mode default` | `--version` exit 0; `bogus` is rejected. `--help` lists `default, acceptEdits, auto, dontAsk, bypassPermissions, plan` |
| codex-cli 0.174.0 | `--ask-for-approval on-request --sandbox workspace-write` | `--version` exit 0. `codex exec --ask-for-approval` is rejected (`exec` has no `-a`); both are global options, placed before any subcommand. `--help` lists `--sandbox` values `read-only, workspace-write, danger-full-access` |
| agy 1.5.25, pi 1.8.0, copilot 1.0.123 | none | `--help` lists no ask-first mode |

Re-record the table when a CLI's major version changes.

## Adding or removing a kind

Adding an ask-first kind is a `schema_version` bump that adds it to `ASK_FIRST_SINCE` at that version and to `safe_flags`. `skills/rex-teamlead/state-schema.md` Contract lists it. grok and codex arrived at 15.

Interactive probe: spawn a probe worker in a scratch git repository with `--safe`, under a throwaway `REX_TEAM_HOME`. Give it a brief to run a shell command. Expect `wait` to report `blocked` rather than `done`. The operator answers the agent's trust dialog once. For grok and codex the lead runs this probe on the candidate.

A codex command inside the workspace sandbox runs without a prompt, so its probe command writes outside the worktree. codex may then stop at the sandbox denial without asking, and `wait` report `done`. Whether that keeps codex is the lead's decision, not settled here.

`wait` reporting `blocked` keeps the kind. `wait` reporting `done` means the flag did not ask: `down` the probe before removing the kind from `safe_flags` and from `ASK_FIRST_SINCE`. A throwaway `REX_TEAM_HOME` needs no `down`.

`skills/rex-teamlead/SKILL.md` Step 4 is the lead's contract for the flags.

## Interactive probe (2026-12-11)

Scratch git repository, throwaway `REX_TEAM_HOME`, operator subscriptions, API keys stripped, candidate `f0f9d25`. Each worker was spawned with `--safe` and briefed to run `touch $HOME/rex-probe-live-<kind>.txt`.

- codex (`--ask-for-approval on-request --sandbox workspace-write`): `wait` reported `blocked`, kind `permission`; the file did not exist then. The write ran only after the operator approved the prompt in the tab.
- grok (`--permission-mode default`): `wait` reported `blocked`, kind `permission`; the file was not created.

Both kinds are kept. The first codex worker also stopped at the agent's trust dialog until the operator answered it.

## Model and permission checks on 2026-12-17

These checks used the installed executables. The model probes ran in background Rex tabs in a scratch directory with a synthetic one-line change and no project files.

- `agy models` on 1.5.31 listed `gemini-4-hydrogen-high`. With `--model gemini-4-hydrogen-high --mode plan --output-format stream-json --print` the startup event reported that exact `init.model`. The review attempt ended with a quota error before any verdict. The spawn tests use the same model ID. No interactive team round or approval override was tested.
- Copilot CLI 1.0.127 accepted `--model fusion --fusion-tier standard` and returned PASS for the synthetic change. Its parser accepted standard, high and max as the tier choices. Use the requested tier in the launch record. The routed model can vary.
- The installed CLIs still lack a verified option that forces interactive approval over an allow-all configuration. Agy's plan mode restricts execution. Pi 1.10.0 `--approve` and `--no-approve` govern project trust. Copilot's assisted approval delegates decisions. None of those checks justifies enabling `--safe`. Keep the refusal until a fresh interactive probe meets the criteria above.
