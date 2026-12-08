#!/usr/bin/env bash
# Bind a publish run's checkout to the commit the run validated. Run by
# .github/workflows/publish.yml before it assembles a release
# (docs/adr/0050-publish-only-validated-source.md).
#
# Usage: bind-publish-source.sh <validated-sha>
#   validated-sha  the commit the run's Rust, lint, diagnostics and tests checked
# stdout: one JSON object —
#           {"binding": "validated"|"released"|"moved", "validated": "<sha>", "head": "<sha>"}
#         validated  HEAD is the validated commit: assemble and release it.
#         released   HEAD is one release commit on top of it, changing only the
#                    release paths scripts/push-release.sh stages: a re-run
#                    after this run's push, which publishes that version.
#         moved      anything else: a later merge holds source this run never
#                    checked; the run queued for it releases every fragment.
# Exit:   0 any binding; 2 usage error, or a commit git cannot resolve.

set -euo pipefail

# RELEASE_PATHS has one definition, in push-release.sh; its entry guard keeps it from running here.
# shellcheck source=scripts/push-release.sh
source "$(dirname "${BASH_SOURCE[0]}")/push-release.sh"

# True when <path> is one of the release paths or inside changelog.d/.
release_path() { # <path>
  local p
  for p in "${RELEASE_PATHS[@]}"; do
    if [[ "$1" == "$p" || "$1" == "$p"/* ]]; then
      return 0
    fi
  done
  return 1
}

main() {
  if (( $# != 1 )); then
    echo "bind-publish-source: usage: bind-publish-source.sh <validated-sha>" >&2
    return 2
  fi
  local validated head
  if ! validated="$(git rev-parse --verify --quiet "$1^{commit}")" || ! head="$(git rev-parse --verify --quiet 'HEAD^{commit}')"; then
    echo "bind-publish-source: cannot resolve '$1' or HEAD to a commit — pass the SHA the run validated, from inside the checkout" >&2
    return 2
  fi
  local binding=moved parents changed path
  if [[ "$head" == "$validated" ]]; then
    binding=validated
  elif ! parents="$(git rev-list --parents -n 1 "$head")"; then
    echo "bind-publish-source: cannot read the parents of ${head} — check the checkout's history depth" >&2
    return 2
  elif [[ "$parents" == "$head $validated" ]]; then
    if ! changed="$(git diff --name-only "$validated" "$head")"; then
      echo "bind-publish-source: cannot diff ${validated}..${head} — check the checkout's history depth" >&2
      return 2
    fi
    binding=released
    while IFS= read -r path; do
      if [[ -n "$path" ]] && ! release_path "$path"; then
        binding=moved
      fi
    done <<< "$changed"
  fi
  printf '{"binding":"%s","validated":"%s","head":"%s"}\n' "$binding" "$validated" "$head"
  if [[ "$binding" == moved ]]; then
    echo "bind-publish-source: main is at ${head}, which holds source this run did not validate (${validated}) — nothing is released here; the publish run queued for ${head} releases every pending fragment" >&2
  fi
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
