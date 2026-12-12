#!/usr/bin/env bash
# Refuse to publish when the release commit landed on a newer tip than the
# source the gates checked.
#
# Usage: require-gated-tip.sh <assembled> <landed>
#        <assembled>  `true` or `false`: the assemble step's output
#        <landed>     the release step's landed_on_new_tip output; it exists
#                     only when <assembled> is `true`
# Out:   {"proceed":true} when publishing may continue; nothing on stdout otherwise
# Exit:  0 nothing was assembled (a retry of an already-assigned version,
#        <landed> must then be empty) or the release commit did not land on a
#        newer tip; 1 `landed` true, missing or not a boolean after an
#        assembly, or any other value, with an actionable message on stderr —
#        absence of evidence is never read as safe; 2 usage error.
set -euo pipefail

ok() { echo '{"proceed":true}'; }
refuse() { echo "error: $1 — re-run ALL jobs of this run so the new tip is checked and published" >&2; return 1; }

main() {
  if [[ $# -ne 2 ]]; then echo "usage: $0 <assembled: true|false> <landed>" >&2; return 2; fi
  case "$1:$2" in
    false:) ok ;;
    false:*) refuse "nothing was assembled but landed is '$2'" ;;
    true:false) ok ;;
    true:true) refuse "the release commit landed on a newer tip than the gated source" ;;
    true:*) refuse "a release was assembled but landed is '$2', not true or false" ;;
    *) refuse "assembled value '$1' is not true or false" ;;
  esac
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
