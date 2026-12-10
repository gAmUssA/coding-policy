# Rex Seats Copilot as a Worker Kind

## Status

superseded by 0054

## Date

2026-12-04

## Context

The operator wants the GitHub Copilot CLI as a Rex worker, developer or independent reviewer (issue #101). Rex reports its program status natively (`app: copilot`). Two behaviors needed a decision: its folder-trust dialog blocks startup, and it can drop the Enter that submits a pasted brief while it loads managed-policy state, with Rex already reporting `idle`.

Options considered for the trust dialog:

- **Edit the operator's `trustedFolders` in `~/.copilot/config.json`.** Changes a dotfile (`rules/environment-changes.md`).
- **`--add-dir <worktree>`.** Copilot exited at startup with it in the probe.
- **`COPILOT_ALLOW_ALL=true` in the launch environment.** Documented to approve tools and trust the working directory.

## Decision

- `copilot` joins the launch table: `--model`, and `--effort` as `--reasoning-effort`. It may seat a read-only role and is its own kind for independence.
- Allow-all is `COPILOT_ALLOW_ALL=true` in the `env` prefix plus `--allow-all-tools --allow-all-paths --no-ask-user`. `--safe` drops all of it and the trust dialog surfaces as `not_ready`.
- `assign` to a copilot worker waits for its status to change after the brief and presses Enter again, up to `SUBMIT_RETRIES`, then raises `delivery_unconfirmed`.
- The task record moves to `schema_version` 11, which admits the agent `copilot`.

## Consequences

- A round can seat Copilot as a developer or as an independent reviewer of another kind, unattended.
- Trusting the worktree loads its skills, plugins, MCP servers and hooks, including hooks that run shell commands. The worktree is a checkout of the repository the operator started the round in.
- Allow-all copilot is not sandboxed by Rex; the brief's limits are the only restriction.
- An extra Enter can reach a worker that was slow to react; the worker sees an empty submit.
- The retry list `SUBMIT_VERIFIED_AGENTS` is the place to add another agent with the same startup behavior.
