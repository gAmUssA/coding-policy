#!/usr/bin/env bash
# Confirm the branch tip is still the commit the Rust checks ran on.
#
# .github/workflows/publish.yml pins the tip of main in its `rust` job and checks that commit out in
# its `publish` job; a merge that lands in between, or a re-run of failed jobs that reuses the pin,
# would publish a tree whose newer source nobody checked, or skip a release commit already pushed.
#
# Usage: check-gated-tip.sh <gated-sha> [remote] [branch]
#   remote default origin; branch default main
# Out:   one JSON object on stdout: {"ok": true, "sha": "<sha>"} when the remote tip is the gated commit.
# Exit:  0 the tip is the gated commit; 1 the branch moved (actionable stderr: re-run ALL jobs or
#        dispatch the workflow, so the checks run on the new tip); 2 usage error, git or jq missing,
#        or the remote tip could not be read.
set -euo pipefail

main() {
  if [[ $# -lt 1 || $# -gt 3 ]]; then
    echo "usage: $0 <gated-sha> [remote] [branch]" >&2
    return 2
  fi
  local gated="$1" remote="${2:-origin}" branch="${3:-main}" tip
  [[ "$gated" =~ ^[0-9a-f]{40}$ ]] \
    || { echo "error: '${gated}' is not a full commit SHA — pass the SHA the rust job recorded" >&2; return 2; }
  command -v git >/dev/null 2>&1 || { echo "error: git is not installed or not on PATH" >&2; return 2; }
  command -v jq >/dev/null 2>&1 \
    || { echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2; return 2; }
  tip="$(git ls-remote "$remote" "refs/heads/${branch}" | cut -f1)" \
    || { echo "error: could not read ${remote}/${branch} — check the network and the remote, then re-run" >&2; return 2; }
  [[ "$tip" =~ ^[0-9a-f]{40}$ ]] \
    || { echo "error: ${remote} has no branch ${branch} — check the branch name" >&2; return 2; }
  if [[ "$tip" != "$gated" ]]; then
    echo "error: ${remote}/${branch} is at ${tip}, not the gated ${gated} — a merge landed or a release commit was pushed since the Rust checks ran; re-run ALL jobs (or dispatch the workflow) so they run on the new tip" >&2
    return 1
  fi
  jq -n --arg s "$tip" '{ok: true, sha: $s}'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
