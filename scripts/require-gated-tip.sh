#!/usr/bin/env bash
# Refuse to publish when the release commit landed on a newer tip than the
# source the gates checked.
#
# Usage: require-gated-tip.sh <landed>   (<landed> is `true`, `false` or empty:
#        the release step's landed_on_new_tip output, empty when that step
#        assembled nothing — a retry of an already-assigned version)
# Out:   nothing on stdout
# Exit:  0 `false` or empty (publish may proceed); 1 `true` or anything else, with an
#        actionable message on stderr (a value that is not a boolean is never
#        read as "safe"); 2 usage error.
set -euo pipefail

main() {
  if [[ $# -ne 1 ]]; then echo "usage: $0 <landed: true|false>" >&2; return 2; fi
  case "$1" in
    false|'') return 0 ;;
    true) echo "error: the release commit landed on a newer tip than the gated source — re-run ALL jobs of this run so the new tip is checked and published" >&2; return 1 ;;
    *) echo "error: landed value '$1' is not true or false — re-run ALL jobs of this run" >&2; return 1 ;;
  esac
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
