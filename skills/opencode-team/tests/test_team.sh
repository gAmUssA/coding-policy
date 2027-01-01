#!/usr/bin/env bash
# Exercise the packaged CLI entry point without providers. No inputs or lasting files.
set -euo pipefail

main() {
  local skill script runner err status
  skill=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
  script="$skill/scripts/team.py"
  runner=(uv run --no-project --no-python-downloads --python '>=3.11' python -B "$script")
  "${runner[@]}" --help
  status=0
  err=$("${runner[@]}" unknown 2>&1) || status=$?
  [[ "$status" == 2 && "$err" == *"invalid choice"* ]] || {
    printf 'Expected a usage error for an unknown action\n' >&2
    return 1
  }
  status=0
  err=$(REX_TEAM_TASK=worker "${runner[@]}" doctor 2>&1) || status=$?
  [[ "$status" == 1 && "$err" == *"Rex workers"* ]] || {
    printf 'Expected a nested dispatch refusal\n' >&2
    return 1
  }
  printf 'PASS: help, usage and worker boundary\n'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
