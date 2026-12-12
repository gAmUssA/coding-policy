#!/usr/bin/env bash
# Print the version the first release commit after a merge assigned.
#
# The release skill's workflow-tagged path (Step 7) needs the tag the assigning
# run pushed. That run's release commit is the first `chore(release): <version>`
# commit after the merge commit, because the publish workflow serialises its runs.
#
# Usage: assigned-version.sh <merge-sha> <head-ref> [repo-dir]
# Out:   {"version":"x.y.z"} or {"version":null} when the range holds no release commit
# Exit:  0 answered; 1 the range could not be read; 2 usage error.
set -euo pipefail

main() {
  if [[ $# -lt 2 || $# -gt 3 ]]; then echo "usage: $0 <merge-sha> <head-ref> [repo-dir]" >&2; return 2; fi
  local merge="$1" head="$2" dir="${3:-.}" subjects first
  command -v jq >/dev/null 2>&1 || { echo "error: jq is not installed" >&2; return 2; }
  if ! subjects=$(git -C "$dir" log --reverse --format=%s "${merge}..${head}"); then
    echo "error: cannot read ${merge}..${head} in ${dir} — fetch the branch and re-run" >&2; return 1
  fi
  first=$(printf '%s\n' "$subjects" | sed -n 's/^chore(release): \([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)$/\1/p' | head -n 1) \
    || { echo "error: cannot parse the subjects" >&2; return 1; }
  jq -n --arg v "$first" 'if $v == "" then {version: null} else {version: $v} end'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
