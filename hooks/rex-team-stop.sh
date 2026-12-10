#!/usr/bin/env bash
# Native Claude/Codex Stop gate for a Rex team lead; only a task record bound to
# this terminal's REX_SESSION activates it. The gate is the `rexlead-stop`
# binary skills/rex-teamlead/build-rexlead.sh built on first use
# (docs/adr/0049-rexlead-cutover-to-rust.md); its stdin/stdout/exit contract is
# skills/rex-teamlead/rexlead/src/hook.rs. This hook only locates the binary
# (`build-rexlead.sh --locate`): it never builds, fetches or waits on a lock.
#
# A worker (REX_TEAM_ROLE non-empty, or REX_TEAM_TASK set at all) is never a lead and is allowed at once.
# Any other terminal first resolves its session: REX_SESSION, else, when REX_BLOCK is set and some lead
# marker exists, the session_id of `rex whoami --json` (skills/rex-teamlead/rex-session.sh). With no
# session it is allowed at once. When the gate cannot run (no ready binary, or it
# exits non-zero) it cannot tell whether this terminal is bound, so a terminal
# that `team up` marked as a lead (leads/<session id> beside the task records;
# REX_SESSION alone marks nothing) and that is not a worker is held once with a
# structured block naming the failure, and the next stop in the chain is
# allowed. Any other terminal is allowed with a warning.
set -euo pipefail

# marker_ok <file>: the file is exactly the line `schema_version: 1` and a newline (`cmp` exits 1 on a
# difference). A marker that exists but cannot be read (exit 2) counts, with a warning: hold once, never guess.
marker_ok() {
  local rc=0
  printf 'schema_version: 1\n' | cmp -s - "$1" || rc=$?
  if (( rc == 2 )); then
    echo "rex-team-stop: could not read the lead marker $1 — holding as for a lead" >&2
    return 0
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

# any_lead_marker: 0 when `team up` left a lead marker, or when the directory cannot be listed (resolve rather
# than guess); 1 when there is no marker directory or it is empty.
any_lead_marker() {
  local leads="${REX_TEAM_HOME:-${HOME:-}/.rex-team}/leads" listing rc=0
  [[ -d "$leads" ]] || return 1
  listing="$(ls -A "$leads" 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    echo "rex-team-stop: could not list ${leads} — restore access to it; resolving the lead session anyway" >&2
    return 0
  fi
  [[ -n "$listing" ]]
}

main() {
  local plugin_root input located stop out rc=0
  # Only a Rex terminal that is not a worker can be a lead (rexlead/src/hook.rs evaluate).
  # A resumed terminal may export REX_BLOCK but no REX_SESSION: rex-session.sh names the session,
  # but only when some lead marker exists.
  if [[ -n "${REX_TEAM_ROLE:-}" || -n "${REX_TEAM_TASK+x}" ]]; then
    return 0
  fi
  local bare="${REX_SESSION:-}" resolved here
  if [[ -z "$bare" && -n "${REX_BLOCK:-}" ]] && any_lead_marker; then
    here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || { echo 'rex-team-stop: the hook cannot resolve its own directory — the stop is allowed' >&2; return 0; }
    if resolved="$(bash "${here}/../skills/rex-teamlead/rex-session.sh" 2>/dev/null)" \
       && [[ "$resolved" =~ \"session\":\"([^\"\\]*)\" ]]; then
      export REX_SESSION="${BASH_REMATCH[1]}"
    else
      echo 'rex-team-stop: REX_SESSION is not exported and rex whoami --json named no session, so lead supervision is off for this stop — export REX_SESSION from its session_id' >&2
    fi
  fi
  bare="${REX_SESSION:-}"
  bare="${bare#session:}"
  if [[ -z "$bare" || -n "${REX_TEAM_ROLE:-}" ]]; then
    return 0
  fi
  if ! input="$(cat)"; then
    # No Stop JSON means no stop_hook_active to read: holding would repeat on every stop and wedge the handoff.
    echo 'rex-team-stop: the Stop input could not be read — the stop is allowed' >&2
    return 0
  fi
  if ! plugin_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; then
    hold_once "$input" 'the hook cannot resolve its own plugin directory'
    return 0
  fi
  # The bootstrap's own diagnostic is replaced by the reason below.
  if ! located="$(bash "${plugin_root}/skills/rex-teamlead/build-rexlead.sh" --locate 2>/dev/null)"; then
    hold_once "$input" 'no ready rexlead could be located for this plugin version — run any rex-team.sh command once: it builds rexlead or names what stops it'
    return 0
  fi
  if [[ ! "$located" =~ \"stop\":\"([^\"\\]*)\" ]]; then
    hold_once "$input" 'build-rexlead.sh --locate named no usable rexlead-stop path'
    return 0
  fi
  stop="${BASH_REMATCH[1]}"
  out="$(printf '%s' "$input" | "$stop")" || rc=$?
  if (( rc != 0 )); then
    hold_once "$input" "rexlead-stop failed (exit ${rc})"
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
