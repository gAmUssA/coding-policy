#!/usr/bin/env bash
# Accept only the suite names the rust-checks action knows.
#
# Called by .github/actions/rust-checks/action.yml before any check runs, so a
# misspelt `suite` input fails the job instead of silently running nothing.
#
# Usage: scripts/check-rust-suite.sh <suite>
# Exit:  0 `all`, `crate` or `bootstrap`; 1 any other value (actionable stderr);
#        2 wrong argument count.
set -euo pipefail

main() {
  if [[ $# -ne 1 ]]; then echo "usage: $0 <suite>" >&2; return 2; fi
  case "$1" in
    all|crate|bootstrap) ;;
    *) echo "error: rust-checks suite '${1}' is not all, crate or bootstrap — fix the action's suite input" >&2; return 1 ;;
  esac
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
