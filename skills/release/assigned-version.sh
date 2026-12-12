#!/usr/bin/env bash
# Find the first-parent release that consumed this merge's changelog fragments.
# Without a changelog.d tree, keep the legacy first-release lookup.
# Read-only Git queries. Missing evidence yields null, conflicting assignments fail.
#
# Usage: assigned-version.sh <merge-sha> <head-ref> [repo-dir]
# Out:   {"version":"x.y.z"} or {"version":null} when no matching release is confirmed
# Exit:  0 answered; 1 unreadable or conflicting history; 2 usage or setup error.
set -euo pipefail

main() {
  if [[ $# -lt 2 || $# -gt 3 ]]; then echo "usage: $0 <merge-sha> <head-ref> [repo-dir]" >&2; return 2; fi
  local merge="$1" head="$2" dir="${3:-.}" history fragments folder path first match=""
  local subject='^([0-9a-f]+) chore\(release\): ([0-9]+\.[0-9]+\.[0-9]+)$'
  command -v jq >/dev/null 2>&1 || { echo "error: jq is not installed" >&2; return 2; }
  if ! folder=$(git -C "$dir" ls-tree --full-tree "$merge" -- changelog.d) ||
     ! git -C "$dir" merge-base --is-ancestor "$merge" "$head"; then
    echo "error: cannot read $merge..$head in $dir — fetch the merged branch and retry" >&2
    return 1
  fi
  if [[ -z "$folder" ]]; then
    history=$(git -C "$dir" log --first-parent --reverse --format='%H %s' "$merge..$head") ||
      { echo "error: cannot read release history — fetch $head and retry" >&2; return 1; }
    while IFS= read -r first; do
      if [[ $first =~ $subject ]]; then match=$first; break; fi
    done <<<"$history"
  else
    fragments=$(git -C "$dir" -c core.quotePath=false diff-tree --no-commit-id --root -r --diff-merges=first-parent \
      --no-renames --diff-filter=AM --name-only "$merge" -- ':(top,glob)changelog.d/*.md' \
      ':(top,exclude)changelog.d/README.md') ||
      { echo "error: cannot read fragments for $merge — fetch its parents and retry" >&2; return 1; }
    while IFS= read -r path; do
      [[ -n "$path" ]] || continue
      if [[ "$path" != changelog.d/* ]]; then
        echo "error: unsupported quoted fragment path — inspect changelog.d in $merge" >&2
        return 1
      fi
      history=$(git -C "$dir" log --first-parent --reverse --no-renames --diff-filter=D \
        --format='%H %s' "$merge..$head" -- ":(top,literal)$path") ||
        { echo "error: cannot read deletions of $path — fetch $head and retry" >&2; return 1; }
      first="${history%%$'\n'*}"
      if [[ ! $first =~ $subject ]]; then match=""; break; fi
      if [[ -n "$match" && "$first" != "$match" ]]; then
        echo "error: conflicting releases for $merge — inspect the fragment history" >&2
        return 1
      fi
      match=$first
    done <<<"$fragments"
  fi
  jq -n --arg v "${match##* }" 'if $v == "" then {version: null} else {version: $v} end'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then main "$@"; fi
