#!/usr/bin/env bash
# Check that the commit about to be published is the source this publish run
# validated, or that source plus its own release commit. Run by
# .github/workflows/publish.yml just before `tessl plugin publish`.
#
# scripts/push-release.sh rebases the release commit onto main once when a
# merge lands while the run validates. The rebased tree then holds that merge,
# which this run never tested, so publishing it is refused; the publish run
# queued for the new main validates and publishes the same release.
#
# Usage:  scripts/check-publish-source.sh <validated-sha>
#   validated-sha  the commit the run's lint, diagnostics and tests checked
# stdout: one JSON object —
#           {"bound": bool, "validated": "<sha>", "head": "<sha>"}
# stderr: the actionable diagnostic when HEAD is not bound.
# Exit:   0 HEAD is the validated commit or its only child; 1 HEAD is another
#         commit; 2 usage error, or a commit git cannot resolve.

set -euo pipefail

main() {
  if (( $# != 1 )); then
    echo "check-publish-source: usage: check-publish-source.sh <validated-sha>" >&2
    return 2
  fi
  local validated head parent=""
  if ! validated="$(git rev-parse --verify --quiet "$1^{commit}")" || ! head="$(git rev-parse --verify --quiet 'HEAD^{commit}')"; then
    echo "check-publish-source: cannot resolve '$1' or HEAD to a commit — pass the SHA the run checked out, from inside the checkout" >&2
    return 2
  fi
  if [[ "$head" != "$validated" ]]; then
    # A root commit has no parent, and is then not bound.
    if ! parent="$(git rev-parse --verify --quiet 'HEAD^1^{commit}')"; then
      parent=""
    fi
  fi
  local bound=false
  if [[ "$head" == "$validated" || "$parent" == "$validated" ]]; then bound=true; fi
  printf '{"bound":%s,"validated":"%s","head":"%s"}\n' "$bound" "$validated" "$head"
  if [[ "$bound" != true ]]; then
    echo "check-publish-source: HEAD ${head} is not ${validated} or its release commit — main advanced while this run validated, so it publishes nothing; the publish run queued for the new main validates and publishes this release" >&2
    return 1
  fi
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
