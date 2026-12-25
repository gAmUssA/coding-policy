---
# cp-p0p9
title: Add opt-in live coding presenter, rehearsal and rescue workflows
status: completed
type: feature
priority: normal
created_at: 2026-12-25T02:44:32Z
updated_at: 2026-12-25T04:45:17Z
---

Build the approved live-code skill in a single Rex round.

- [x] C1 Keep presenter mode paced, discreet and local.
- [x] C2 Rehearse in a clean checkout with timed, verified steps and reset.
- [x] C3 Prepare and rescue verified named steps without overwriting work.
- [x] C4 Ship and document the skill with a runnable example and focused tests.

## Boundaries

| Boundary | Writer | Reader | Verification |
|---|---|---|---|
| `demo.yaml` schema 1, JSON syntax | presenter | `live_code.py` | `uv run --no-project --no-python-downloads --python '>=3.11' skills/live-code/tests/test_live_code.py` |
| Helper arguments, JSON and exit codes | `live_code.py` | `SKILL.md` | same suite and an offline example run |
| `refs/live-code/<hash>/<number>-<name>`, where `<hash>` is the first 12 hex digits of the SHA-256 of the demo folder path | `checkpoint` | `rescue` | same suite, including a dirty source tree |
| Manifests, README, ADR 0079, fragment | developer | ACR, Codex, repo checks | `scripts/check-plugin-structure.sh`, `acr validate . --json`, `scripts/tests/test_source_index.py`, `hooks/tests/test_codex_session_start.sh` |

## Summary of Changes

Added the opt-in `live-code` skill with present, end, rehearse, checkpoint and rescue actions. One standard-library helper replays a trusted commit in a new repository with no remote. Rehearsal runs the demo twice around its reset and reports measured times. Checkpoints are local refs saved only after a passing replay, and rescue opens one by name or number in a new folder. The offline hello example, guide, manifests, README and changelog fragment ship with it. The decision is in docs/adr/0079-live-code-replays-trusted-commits.md. Presenter mode is guidance for the agent and has no automated test.

Review repair: agents confirm the exact commit, manifest, action and step they previewed, while `--trust` stays available for direct use and rescue. The helper also refuses slots that overflow, malformed drafts and temporary folders inside the source without leaving anything behind. The example uses strict Bash, and its quick start needs no Git identity.

Release repair: when a command ends, times out or is interrupted, its whole process group gets SIGTERM and up to 2 seconds to clean up before SIGKILL, so background processes can finish before reset. Normal steps do not wait.

The example scripts can be sourced without running, and every README command can be pasted into an interactive zsh.
