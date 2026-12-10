# The Stop Hook Reads Rex Team Records and Asks Rex

## Status

accepted

## Date

2026-12-10

## Context

`hooks/stop-handoff-hygiene.sh` told a lead to remove the worktree of a live Rex worker as orphaned (#176): the worker had just been dispatched, so git saw a clean tree holding nothing the default branch lacked.

Options considered:

- Leave the check git-only. A live worker's workspace stays at risk.
- Trust the task records alone. A record outlives its worker, so a stale one hides a real orphan (`rules/stateful-artifacts.md` Hints, Not Authority).
- Read the records as hints and confirm each worker with the live Rex server.

## Decision

- The hook becomes a non-owner reader of `$REX_TEAM_HOME/*.json`. It never locks, migrates or writes them.
- A worker's worktree is protected only while Rex still shows the recorded `block` in the recorded `session` (`rex ls --json`, `rex do ... list_blocks`, each under `hooks/bounded-run.sh`).
- A record that is not the current `schema_version`, a symlinked or malformed record, an unlistable directory, or a Rex that does not answer in time makes liveness unknown. The hook warns and offers no worktree for removal.
- Rex is asked only when the repository has linked worktrees, once per session list and per session.

## Carried Forward from ADR 0052

[ADR 0052](0052-rex-team-session-start-status-in-rust.md) is superseded only for its consequence that one parser and one version constant serve every record reader: the Stop hook is a second, shell reader with its own `LIVE_RECORD_SCHEMA`. Everything else it decided still holds, including the Rust session-start reader, its fallback and its deadlines.

## Consequences

- A live worker's worktree is never offered for removal, and a stale record protects nothing.
- A schema bump must raise `LIVE_RECORD_SCHEMA` in the hook; until then an owner-migrated record makes the check warn and withhold removals. `skills/rex-teamlead/state-schema.md` Worktree Reader is the contract.
- A record left at an older schema, such as a finished task, warns until `team status --task <task>` migrates it.
- The hook now depends on the `rex` CLI's `ls --json` and `do` output shapes, as `rexlead` does.
