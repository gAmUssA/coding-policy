#!/usr/bin/env bash
# Usage: verify-merge-ci.sh OWNER REPO PR HEAD BASE WORKFLOW [WORKFLOW ...]
# Replace the workflow list with --no-push-workflows only after confirming none apply.
# Read-only gh queries and watches. stdout: {base,merge_sha,runs:[database ids]}.
# Exit 0 confirmed, 1 unknown or unsuccessful, 2 misuse. Diagnostics on stderr.
set -euo pipefail

main() {
  if (( $# < 6 )) || [[ ! $3 =~ ^[1-9][0-9]*$ || ! $4 =~ ^[0-9a-f]{40}$ || -z $5 ]]; then
    echo "usage: $0 OWNER REPO PR HEAD BASE WORKFLOW... | --no-push-workflows" >&2
    return 2
  fi
  local owner=$1 repo=$2 pr=$3 head=$4 base=$5 target="github.com/$1/$2"
  shift 5
  if [[ $1 == --no-push-workflows && $# == 1 ]]; then shift; fi
  local workflow dir data sha run id conclusion runs='[]'
  for workflow in "$@"; do
    if [[ -z $workflow || $workflow == -* ]]; then
      echo "error: supply each expected workflow or only --no-push-workflows" >&2
      return 2
    fi
  done
  dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) ||
    { echo "error: cannot locate release scripts — verify the installation" >&2; return 1; }
  data=$(gh pr view "$pr" --repo "$target" --json state,headRefOid,baseRefName,mergeCommit) ||
    { echo "error: cannot read PR $pr from $target — check gh access and retry" >&2; return 1; }
  if ! sha=$(jq -er --arg base "$base" --arg head "$head" '
    select(.state=="MERGED" and .baseRefName==$base and .headRefOid==$head)
    | .mergeCommit.oid | strings | select(test("^[0-9a-f]{40}$"))' <<<"$data"); then
    echo "error: cannot confirm PR $pr merged $head into $base — inspect the PR before cleanup" >&2
    return 1
  fi
  for workflow in "$@"; do
    run=$(bash "$dir/resolve-publish-run.sh" "$owner" "$repo" "$sha" "$workflow" "$base") || return 1
    id=$(jq -er '.database_id | numbers' <<<"$run") ||
      { echo "error: invalid resolver output for $workflow — inspect the run for $sha" >&2; return 1; }
    gh run watch "$id" --repo "$target" >&2 ||
      { echo "error: watch failed for $workflow run $id — retry verification" >&2; return 1; }
    conclusion=$(gh run view "$id" --repo "$target" --json conclusion --jq '.conclusion') ||
      { echo "error: cannot read $workflow run $id — retry verification" >&2; return 1; }
    if [[ $conclusion != success ]]; then
      echo "error: $workflow run $id for $sha on $base ended in ${conclusion:-unknown} — inspect its logs" >&2
      return 1
    fi
    runs=$(jq -c --argjson id "$id" '. + [$id]' <<<"$runs") ||
      { echo "error: failed to record run $id — verify jq and retry" >&2; return 1; }
  done
  jq -cn --arg base "$base" --arg sha "$sha" --argjson runs "$runs" \
    '{base:$base,merge_sha:$sha,runs:$runs}'
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
