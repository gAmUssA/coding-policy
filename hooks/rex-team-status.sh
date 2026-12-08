#!/usr/bin/env bash
# SessionStart: name the live Rex team workers and their state.
#
# Silent outside a Rex terminal, in a worker's terminal, and when no recorded
# worker's tab is live. Informative only; stdin/stdout/env contract:
# hooks/rex_team_status.py.
#
#   exit  : always 0. A failure warns on stderr and reports nothing.
set -euo pipefail

warn() { printf 'rex-team-status: %s\n' "$1" >&2; }

main() {
  local here rc=0 out
  [[ -n "${REX_BLOCK:-}${REX_SESSION:-}" ]] || return 0
  [[ -z "${REX_TEAM_TASK:-}${REX_TEAM_ROLE:-}" ]] || return 0
  command -v python3 >/dev/null 2>&1 || { warn "python3 not found — install Python 3.11+ to report the team status"; return 0; }
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || { warn "cannot enter the hooks directory — reinstall the plugin"; return 0; }
  out="$(python3 -B "${here}/rex_team_status.py")" || rc=$?
  if (( rc != 0 )); then
    warn "could not read the team status (exit ${rc}) — run \`python3 ${here}/rex_team_status.py\` to see why"
    return 0
  fi
  [[ -z "$out" ]] || printf '%s\n' "$out"
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
