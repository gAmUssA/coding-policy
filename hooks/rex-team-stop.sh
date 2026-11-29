#!/usr/bin/env bash
# Native Claude/Codex Stop gate for a Rex team lead; only a task record bound to
# this terminal's REX_SESSION activates it. stdin/stdout/exit contract:
# skills/rex-teamlead/rexlead/supervision_hook.py.
#
# When the gate cannot run (python3 missing, or the evaluator exits non-zero) it
# cannot tell whether this terminal is bound, so a terminal that `team up`
# marked as a lead (leads/<session id> beside the task records; REX_SESSION
# alone marks nothing) and that is not a worker is held once with a structured
# block naming the failure, and the next stop in the chain is allowed. Any other
# terminal is allowed with a warning.
set -euo pipefail

# marker_ok <file>: the file is exactly the line `schema_version: 1` and a newline (`cmp` exits 1 on a
# difference and 2 when it cannot read, which is a warning and no marker).
marker_ok() {
  local rc=0
  printf 'schema_version: 1\n' | cmp -s - "$1" || rc=$?
  if (( rc == 2 )); then
    echo "rex-team-stop: could not read the lead marker $1" >&2
  fi
  return $(( rc != 0 ))
}

# hold_once <stop-json> <why>: block once in a Rex lead's terminal, else warn and allow.
hold_once() {
  local input="$1" why="$2"
  echo "rex-team-stop: ${why}" >&2
  if [[ "$input" =~ \"stop_hook_active\"[[:space:]]*:[[:space:]]*true ]]; then
    return 0
  fi
  # A lead is positive: `team up` ran in this terminal and left leads/<session id>. REX_SESSION alone marks nothing.
  local bare="${REX_SESSION:-}"
  bare="${bare#session:}"
  if [[ -n "$bare" && -z "${REX_TEAM_ROLE:-}" && "$bare" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ \
        && -f "${REX_TEAM_HOME:-${HOME:-}/.rex-team}/leads/${bare}" ]] \
     && marker_ok "${REX_TEAM_HOME:-${HOME:-}/.rex-team}/leads/${bare}"; then
    printf '{"decision": "block", "reason": "The Rex team Stop gate could not run (%s) — run team status --task <task> for each task of this round, then stop; the next stop is allowed."}\n' "$why"
  fi
  return 0
}

main() {
  local plugin_root input out rc=0
  plugin_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  if ! input="$(cat)"; then
    # No Stop JSON means no stop_hook_active to read: holding would repeat on every stop and wedge the handoff.
    echo 'rex-team-stop: the Stop input could not be read — the stop is allowed' >&2
    return 0
  fi
  if ! command -v python3 >/dev/null 2>&1; then
    hold_once "$input" 'python3 is missing'
    return 0
  fi
  # -P: the agent runs Stop hooks in the project directory, which `-m` would
  # otherwise put first on sys.path, so a repo file named like a module the
  # gate imports would run on every stop.
  # PYTHONDONTWRITEBYTECODE: the gate only reads, and importing it would drop
  # __pycache__ into the installed plugin tree, which the read-only contract
  # does not allow.
  out="$(printf '%s' "$input" | PYTHONPATH="${plugin_root}/skills/rex-teamlead${PYTHONPATH:+:${PYTHONPATH}}" \
    PYTHONDONTWRITEBYTECODE=1 python3 -P -m rexlead.supervision_hook)" || rc=$?
  if (( rc != 0 )); then
    hold_once "$input" "the Python hook failed (exit ${rc})"
    return 0
  fi
  if [[ -n "$out" ]]; then
    printf '%s\n' "$out"
  fi
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
