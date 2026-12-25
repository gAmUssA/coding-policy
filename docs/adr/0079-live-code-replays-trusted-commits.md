# Replay trusted commits for live-code rehearsal and rescue

## Status

accepted

## Date

2026-12-24

## Context

A solo presenter needs to rehearse a demo from a clean checkout and recover on stage without losing uncommitted work. The skill has to run commands from the demo, so it needs a configuration format, a place to keep checkpoints and a trust boundary.

Options considered:

- **Configuration.** PyYAML adds a dependency that a first offline run cannot download. A hand-written YAML reader is code to get wrong. JSON is valid YAML and the standard library reads it.
- **Workspace.** `git worktree add` runs the source repository's hooks and records state in it. `git clone` applies template hooks and keeps the source as a remote. A new repository with a local fetch does neither.
- **Checkpoints.** Tags are visible and easy to push by accident. A state file can drift from the commit. A snapshot of data can capture credentials.
- **Trust.** A stored approval needs its own format and expiry. A plain flag alone lets a demo change between an agent's listing and the run the presenter approved.

## Decision

Ship one opt-in `live-code` skill with one standard-library helper. Its three actions share a single replay: check out a commit in a new repository, run setup, run each step under a time limit and look for its expected text.

- `demo.yaml` uses JSON syntax and carries `schema_version`. The presenter owns it. Unknown fields are refused.
- Checkpoints are refs under `refs/live-code/`. They hold a commit only, after a passing replay. Rescue recreates data by replaying.
- Commands run only when that call carries `--confirm` or `--trust`. Without them the helper lists the commands with a digest of the commit, manifest, action and step. `--confirm` takes that digest and refuses anything else before a demo command runs. Agents use it for rehearsals and checkpoints. `--trust` accepts the demo as it is now, for a person at the terminal and for rescuing a prepared checkpoint. Nothing is stored.
- Command output is matched and discarded. Reports carry names, status and measured time.
- The helper writes to the source repository only through its own refs. It never contacts a remote.

## Consequences

Presenters get the same check in rehearsal and rescue, offline, with Git, uv and Python 3.11. A step without expected text cannot be rehearsed. Rescue takes as long as setup and the earlier steps. Diagnosing a failure means running the command again off-screen.

The new checkout protects local files. It is not a sandbox: commands keep the user's access, and ports, containers and accounts are shared. Long-running services must detach themselves. `git push --mirror` publishes checkpoint refs.

Later work must keep reading schema version 1, keep checkpoints free of data and keep command output out of reports.
