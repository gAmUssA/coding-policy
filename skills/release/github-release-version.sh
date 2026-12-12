#!/usr/bin/env bash
# Print the highest published, non-draft release version of a GitHub repo.
#
# The GitHub-release counterpart of registry-version.sh: scripts/publish-acr.sh
# asks it "what has already been released" so a re-run publishes a version
# whose earlier publish failed and never publishes one twice. Only tags named
# `vMAJOR.MINOR.PATCH` count; drafts and prereleases of other shapes do not.
# A release counts only with at least one asset and every asset `uploaded`: a
# release whose assets are missing or failed is unreleased, so a re-run
# republishes it.
#
# Usage: github-release-version.sh <owner> <repo>
# Out:   {"version":"x.y.z"} or {"version":null} when no such release exists
# Exit:  0 answered; 1 the releases could not be read (gh failed or its output
#        was not a release list; nothing on stdout, never read as "none");
#        2 usage error or a missing tool.
set -euo pipefail

main() {
  if [[ $# -ne 2 ]]; then echo "usage: $0 <owner> <repo>" >&2; return 2; fi
  local owner="$1" repo="$2" raw out
  command -v gh >/dev/null 2>&1 || { echo "error: gh is not installed — install the GitHub CLI and re-run" >&2; return 2; }
  command -v jq >/dev/null 2>&1 || { echo "error: jq is not installed — install it and re-run" >&2; return 2; }
  if ! raw=$(gh api --paginate "repos/${owner}/${repo}/releases?per_page=100" 2>&1); then
    echo "error: could not list releases of ${owner}/${repo}: ${raw} — check gh auth and network, then re-run" >&2
    return 1
  fi
  if ! out=$(jq -s '
      (if (.[0] | type) == "array" then add else error("not a release list") end)
      | map(select(.draft == false
          and ((.assets // []) | length > 0 and all(.state == "uploaded"))
          and (.tag_name | test("^v[0-9]+\\.[0-9]+\\.[0-9]+$"))))
      | map(.tag_name[1:] | split(".") | map(tonumber))
      | sort | (if length == 0 then null else .[-1] | map(tostring) | join(".") end)
      | {version: .}' <<<"$raw" 2>&1); then
    echo "error: the release list of ${owner}/${repo} was not readable: ${out} — re-run" >&2
    return 1
  fi
  printf '%s\n' "$out"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
