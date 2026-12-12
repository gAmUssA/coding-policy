#!/usr/bin/env bash
# Tag the checked-out commit with the manifest version and publish it to ACR.
#
# The publish path of docs/adr/0065-acr-publish-path-behind-a-switch.md, run by
# .github/workflows/publish.yml only when the repository variable ACR_PUBLISH is
# `true`. `acr publish` needs a clean worktree, exactly one tag at HEAD that
# equals the manifest version, and that tag pushed; this script makes each true,
# then runs it.
#
# HEAD must be the `chore(release): <version>` commit (or already carry the tag),
# so a merge that assigned nothing can never publish under an old version.
#
# Behavior, in order:
#   1. The version is the single top-level `version:` line of agent-plugin.yaml.
#   2. Already released: the highest published release (skills/release/
#      github-release-version.sh) is not below the version -> nothing to do, exit 0.
#   3. The worktree must be clean; HEAD must not already carry another tag.
#   4. The tag `v<version>` is created at HEAD as an annotated tag whose notes are
#      the version's CHANGELOG section, then pushed. A tag that already exists
#      at HEAD (a re-run after a failed publish) is accepted; one at another
#      commit is refused.
#   5. `acr publish` (or `acr validate .` with --dry-run, which tags nothing).
#
# Usage: scripts/publish-acr.sh <owner> <repo> [--dry-run | --check] [remote]
#   remote default origin
#   --check  decide only: print {"publish": bool, "version": "x.y.z", "reason": "..."}
#            (publish is true when the manifest version is above the highest
#            published release); tags and publishes nothing. The workflow runs the
#            Publish step only when it answers true.
# stdout: {"published": bool, "version": "x.y.z", "tag": "vX.Y.Z", "reason": "..."}
#         published is false for a dry run and for an already-released version.
# stderr: everything acr prints, then an actionable diagnostic on failure.
# Exit:   0 published, validated (dry run) or already released; 1 a precondition
#         or the publish failed (the tag may remain; re-run ALL jobs);
#         2 usage error or a missing tool.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
readonly MANIFEST="agent-plugin.yaml"
readonly VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'

# shellcheck source=skills/release/version-compare.sh
source "$REPO_ROOT/skills/release/version-compare.sh"

out() { # <published> <version> <reason>
  jq -n --argjson p "$1" --arg v "$2" --arg r "$3" '{published: $p, version: $v, tag: ("v" + $v), reason: $r}' \
    || { echo "error: jq could not write the result" >&2; return 2; }
}

check_out() { # <publish> <version> <reason>
  jq -n --argjson p "$1" --arg v "$2" --arg r "$3" '{publish: $p, version: $v, reason: $r}' \
    || { echo "error: jq could not write the result" >&2; return 2; }
}

# changelog_notes <version>: the CHANGELOG section body of that version, or nothing
changelog_notes() {
  awk -v h="## $1 " '
    index($0, h) == 1 { on = 1; next }
    on && /^## / { exit }
    on { print }
  ' CHANGELOG.md
}

main() {
  local dry=false check=false remote="origin" args=()
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --dry-run) dry=true; shift ;;
      --check) check=true; shift ;;
      *) args+=("$1"); shift ;;
    esac
  done
  if (( ${#args[@]} < 2 || ${#args[@]} > 3 )); then
    echo "usage: $0 <owner> <repo> [--dry-run | --check] [remote]" >&2; return 2
  fi
  local owner="${args[0]}" repo="${args[1]}"
  if (( ${#args[@]} == 3 )); then remote="${args[2]}"; fi
  local t
  for t in git jq acr gh; do
    command -v "$t" >/dev/null 2>&1 || { echo "error: ${t} is not installed — install it (acr: scripts/install-acr.sh) and re-run" >&2; return 2; }
  done
  [[ -f "$MANIFEST" ]] || { echo "error: ${MANIFEST} not found under $(pwd) — run from the repo root" >&2; return 2; }

  local version tag
  if ! version=$(awk '/^version: / { print $2; n++ } END { if (n != 1) exit 1 }' "$MANIFEST"); then
    echo "error: ${MANIFEST} must carry exactly one top-level 'version:' line" >&2; return 1
  fi
  [[ "$version" =~ $VERSION_RE ]] || { echo "error: ${MANIFEST} version '${version}' is not MAJOR.MINOR.PATCH" >&2; return 1; }
  tag="v${version}"

  if [[ "$dry" == true && "$check" == true ]]; then echo "error: --dry-run and --check are exclusive" >&2; return 2; fi
  if [[ "$dry" == true ]]; then
    acr validate . >&2 || { echo "error: acr validate refused the package — fix the manifest it names" >&2; return 1; }
    out false "$version" "dry run: package validated, nothing tagged or published"; return
  fi

  local released_json released
  released_json=$(bash "$REPO_ROOT/skills/release/github-release-version.sh" "$owner" "$repo") \
    || { echo "error: cannot read the published releases — re-run ALL jobs once GitHub answers" >&2; return 1; }
  released=$(jq -r '.version // empty' <<<"$released_json") \
    || { echo "error: cannot read the release lookup answer" >&2; return 1; }
  if [[ -n "$released" ]] && ! version_gt "$version" "$released"; then
    if [[ "$check" == true ]]; then check_out false "$version" "already released: highest published release is ${released}"; return; fi
    out false "$version" "already released: highest published release is ${released}"; return
  fi
  local subject head_tags
  subject=$(git log -1 --format=%s) || { echo "error: cannot read the HEAD subject" >&2; return 1; }
  head_tags=$(git tag --points-at HEAD) || { echo "error: cannot list the tags at HEAD" >&2; return 1; }
  if [[ "$subject" != "chore(release): ${version}" && "$head_tags" != "$tag" ]]; then
    if [[ "$check" == true ]]; then check_out false "$version" "HEAD is not the release commit of ${version}"; return; fi
    echo "error: HEAD is not the 'chore(release): ${version}' commit and carries no ${tag} tag — publishing it would ship unreleased changes under ${version}; wait for the run that assigns the next version" >&2
    return 1
  fi
  if [[ "$check" == true ]]; then check_out true "$version" "version ${version} is above the highest published release (${released:-none})"; return; fi

  local dirty
  dirty=$(git status --porcelain) || { echo "error: git status failed" >&2; return 1; }
  [[ -z "$dirty" ]] || { echo "error: the worktree is not clean — acr publish needs a clean checkout of the release commit:
${dirty}" >&2; return 1; }

  local head tags notes remote_tag
  head=$(git rev-parse HEAD) || { echo "error: cannot read HEAD" >&2; return 1; }
  tags=$(git tag --points-at HEAD) || { echo "error: cannot list the tags at HEAD" >&2; return 1; }
  if [[ -n "$tags" && "$tags" != "$tag" ]]; then
    echo "error: HEAD already carries tag(s) '${tags}' that are not ${tag} — acr publish needs exactly one tag at HEAD; remove the stray tag" >&2; return 1
  fi
  local tag_ref
  tag_ref=$(git for-each-ref --format='%(refname)' "refs/tags/${tag}") \
    || { echo "error: cannot read local tag ${tag} — repair the repository and re-run" >&2; return 1; }
  if [[ -n "$tag_ref" ]]; then
    [[ "$(git rev-parse "${tag}^{commit}")" == "$head" ]] \
      || { echo "error: local tag ${tag} points at another commit — delete it or release a new version" >&2; return 1; }
  else
    notes=$(changelog_notes "$version") || { echo "error: cannot read CHANGELOG.md" >&2; return 1; }
    [[ -n "$notes" ]] || notes="Release ${version}"
    git tag -a --cleanup=verbatim "$tag" -m "$tag" -m "$notes" || { echo "error: cannot create tag ${tag}" >&2; return 1; }
  fi
  remote_tag=$(git ls-remote --tags "$remote" "refs/tags/${tag}^{}" "refs/tags/${tag}") \
    || { echo "error: cannot read the tags of ${remote} — check the network and re-run ALL jobs" >&2; return 1; }
  if [[ -z "$remote_tag" ]]; then
    git push -q "$remote" "refs/tags/${tag}" || { echo "error: cannot push tag ${tag} to ${remote}" >&2; return 1; }
  else
    # the remote tag must name this commit (annotated tags list the peeled commit last)
    [[ "$(printf '%s\n' "$remote_tag" | awk '{ print $1 }' | tail -n 1)" == "$head" ]] \
      || { echo "error: remote tag ${tag} points at another commit — it is immutable once released; release a new version" >&2; return 1; }
  fi

  acr publish . >&2 || { echo "error: acr publish failed — read its output above; the tag ${tag} stays, re-run ALL jobs to retry" >&2; return 1; }
  out true "$version" "published ${tag}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
