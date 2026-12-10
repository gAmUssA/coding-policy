# Rex Seats agy as a Worker Kind

## Status

superseded by 0054

## Date

2026-12-04

## Context

The operator wants the Antigravity CLI (`agy`) as a Rex worker, developer or independent reviewer (issue #100). Rex reports its program status natively (`app: antigravity`, `blocked` with `kind: permission` on its trust dialog). A live round in a scratch repo showed it takes a pasted brief on the first Enter, so no submit retry is needed.

`--dangerously-skip-permissions` auto-approves tool requests but does not skip the folder-trust dialog. No documented switch skips it, and trusting a folder by editing `~/.gemini` would change the operator's dotfiles (`rules/environment-changes.md`).

## Decision

- `agy` joins the launch table: `--model`, and `--effort` as `--effort` (`low` to `max`). It may seat a read-only role and is its own kind for independence.
- Allow-all is `--dangerously-skip-permissions`; `--safe` drops it.
- The trust dialog surfaces as `not_ready`, as it does for claude and codex; the operator answers it once in the worker's tab.
- The task record moves to `schema_version` 12, which admits the agent `agy`.

## Consequences

- A round can seat `agy` as a developer or as an independent reviewer of another kind.
- Allow-all `agy` is not sandboxed by Rex; the brief's limits are the only restriction.
- Each new worktree asks for trust once, so an unattended `agy` spawn needs the operator at the first spawn.
- Not exercised live: `agy` as a reviewer, and a `--model` value (the default model was used).
