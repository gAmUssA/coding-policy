#!/usr/bin/env bash
# Confirm no release commit landed on the branch since the commit the Rust checks ran on.
#
# .github/workflows/publish.yml pins the tip of main in its `rust` job and checks that commit out in
# its `publish` job. A merge that lands meanwhile is fine: push-release.sh lands the release commit
# on the new tip without moving the checkout. A release commit pushed since the pin is not: a re-run
# of failed jobs reuses the pin, would assemble the fragments a release commit already consumed,
# and could never push.
#
# Usage: check-gated-tip.sh <gated-sha> [remote] [branch]
#   remote default origin; branch default main
# Out:   one JSON object on stdout: {"ok": true, "sha": "<gated>", "tip": "<remote tip>"}.
# Exit:  0 no `chore(release):` commit sits between the gated commit and the remote tip; 1 one does
#        (actionable stderr: re-run ALL jobs or dispatch the workflow); 2 usage error, git or jq
#        missing, or the remote tip could not be read or is not a descendant of the gated commit.
set -euo pipefail

main() {
  if [[ $# -lt 1 || $# -gt 3 ]]; then
    echo "usage: $0 <gated-sha> [remote] [branch]" >&2
    return 2
  fi
  local gated="$1" remote="${2:-origin}" branch="${3:-main}" tip
  [[ "$gated" =~ ^[0-9a-f]{40}$ ]] \
    || { echo "error: '${gated}' is not a full commit SHA — pass the SHA the rust job recorded" >&2; return 2; }
  command -v git >/dev/null 2>&1 || { echo "error: git is not installed or not on PATH — install git or add it to PATH, then re-run" >&2; return 2; }
  command -v jq >/dev/null 2>&1 \
    || { echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2; return 2; }
  git fetch -q "$remote" "$branch" \
    || { echo "error: could not fetch ${remote}/${branch} — check the network and the remote, then re-run ALL jobs" >&2; return 2; }
  tip="$(git rev-parse FETCH_HEAD)" \
    || { echo "error: could not read the fetched ${remote}/${branch} tip — re-run ALL jobs; if it repeats, check that the runner checkout is intact" >&2; return 2; }
  local mrc=0
  git merge-base --is-ancestor "$gated" "$tip" || mrc=$?
  if (( mrc == 1 )); then
    echo "error: ${gated} is not an ancestor of ${remote}/${branch} (${tip}) — the branch was rewritten; re-run ALL jobs" >&2
    return 2
  elif (( mrc != 0 )); then
    echo "error: git merge-base failed (exit ${mrc}) — fetch the full history (fetch-depth 0) and re-run ALL jobs" >&2
    return 2
  fi
  local subjects grc=0
  subjects="$(git log --format=%s "${gated}..${tip}")" \
    || { echo "error: could not list the commits after ${gated} — fetch the full history (fetch-depth 0) and re-run ALL jobs" >&2; return 2; }
  grep -q '^chore(release): ' <<<"$subjects" || grc=$?
  if (( grc > 1 )); then
    echo "error: grep failed (exit ${grc}) reading the commit subjects — re-run ALL jobs" >&2
    return 2
  fi
  if (( grc == 0 )); then
    echo "error: a release commit landed on ${remote}/${branch} after the gated ${gated} — an earlier attempt already pushed it; re-run ALL jobs (or dispatch the workflow) so the checks and the assembly run on the new tip" >&2
    return 1
  fi
  jq -n --arg s "$gated" --arg t "$tip" '{ok: true, sha: $s, tip: $t}'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
