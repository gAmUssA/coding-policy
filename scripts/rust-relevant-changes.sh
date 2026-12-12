#!/usr/bin/env bash
# Decide whether a change can affect the Rust jobs (tests.yml `rust-macos`
# and `bootstrap-macos`), so a PR that touches none of their inputs skips the
# slow macOS runners.
#
# Relevant paths: everything under skills/rex-teamlead/ (the crate, the
# bootstrap and its tests) and hooks/ (the crate's tests install those hooks),
# scripts/run-cargo-tests.sh, scripts/bundle-rexlead.sh, scripts/check-rust-suite.sh,
# this script, the rust-checks action and tests.yml itself. Any other path is not.
#
# The safe direction is to run: when the diff cannot be read the answer is
# `rust: true` with a warning, never a skip.
#
# Usage:  scripts/rust-relevant-changes.sh <base-ref> <head-ref> [repo-dir]
#         scripts/rust-relevant-changes.sh --always
#   --always  the event is not a pull request (push, dispatch): run the jobs
#   --github-output  as the last argument: print one `rust=true|false` line for $GITHUB_OUTPUT
#            instead of the JSON
# stdout: {"rust": bool, "reason": "...", "files": ["..."]}   (files: the relevant ones)
# stderr: a warning when the diff could not be read.
# Exit:   0 answered; 2 usage error or jq absent.

set -euo pipefail

readonly RELEVANT_RE='^(skills/rex-teamlead/|hooks/|scripts/run-cargo-tests\.sh$|scripts/bundle-rexlead\.sh$|scripts/check-rust-suite\.sh$|scripts/rust-relevant-changes\.sh$|\.github/actions/rust-checks/|\.github/workflows/tests\.yml$)'

emit() { # <bool> <reason> [files...]
  local rust="$1" reason="$2"; shift 2
  local files="[]"
  if (( $# > 0 )); then
    if ! files=$(printf '%s\n' "$@" | jq -R . | jq -s .); then
      echo "error: jq could not write the file list" >&2; return 2
    fi
  fi
  jq -n --argjson r "$rust" --arg why "$reason" --argjson f "$files" '{rust: $r, reason: $why, files: $f}' \
    || { echo "error: jq could not write the answer" >&2; return 2; }
}

main() {
  command -v jq >/dev/null 2>&1 \
    || { echo "error: jq is not installed; install with 'brew install jq' or 'apt install jq' and re-run" >&2; return 2; }
  if [[ "${1:-}" == "--always" && $# -eq 1 ]]; then
    emit true "not a pull request: always run"; return
  fi
  if [[ $# -lt 2 || $# -gt 3 ]]; then
    echo "usage: $0 <base-ref> <head-ref> [repo-dir] | --always" >&2; return 2
  fi
  local base="$1" head="$2" dir="${3:-.}" names f
  local hits=()
  if ! names=$(git -C "$dir" diff --name-only --no-renames "${base}...${head}" 2>/dev/null); then
    echo "warning: cannot diff ${base}...${head} in ${dir} — running the Rust jobs; fetch full history to allow a skip" >&2
    emit true "diff unreadable: run to be safe"; return
  fi
  while IFS= read -r f; do
    [[ -z "$f" ]] && continue
    if [[ "$f" =~ $RELEVANT_RE ]]; then hits+=("$f"); fi
  done <<<"$names"
  if (( ${#hits[@]} > 0 )); then
    emit true "a Rust input changed" "${hits[@]}"
  else
    emit false "no Rust input changed"
  fi
}

# github_output <args...>: run main and print only `rust=<bool>`; the answer must carry a boolean `rust`.
github_output() {
  local answer rust
  answer=$(main "$@") || return $?
  if ! rust=$(jq -r 'if (.rust | type) == "boolean" then (.rust | tostring) else error("rust is not a boolean") end' <<<"$answer"); then
    echo "error: the answer carries no boolean 'rust' — re-run the workflow" >&2; return 1
  fi
  printf 'rust=%s\n' "$rust"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  if [[ $# -gt 0 && "${!#}" == "--github-output" ]]; then
    github_output "${@:1:$#-1}"
  else
    main "$@"
  fi
fi
