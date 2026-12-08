#!/usr/bin/env bash
# Commit the files scripts/assemble-release.sh wrote and push them to the
# release branch. Run by .github/workflows/publish.yml after an assembly.
#
# Stages only the assembler's outputs — both manifests, CHANGELOG.md and the
# changelog.d/ deletions — so nothing else in the checkout can ride along.
# Commits as `chore(release): <version>` under the github-actions[bot]
# identity (RELEASE_GIT_NAME / RELEASE_GIT_EMAIL override it), on top of the
# commit the run validated, and pushes it only as a fast-forward
# (docs/adr/0050-publish-only-validated-source.md). It never rebases: when a
# merge landed after checkout, the release would carry that merge's untested
# source, so nothing is pushed and the run is superseded. The publish run
# queued for that merge validates the new tip and assembles every pending
# fragment, this run's included, into one version.
#
# Usage: push-release.sh <version> [remote] [branch]
#   remote default origin; branch default main
# Out:   one JSON object on stdout:
#          {"pushed": true, "superseded": false, "version": "x.y.z", "commit": "<sha>"}
#          {"pushed": false, "superseded": true, "version": "x.y.z", "commit": null}
# Exit:  0 pushed, or superseded (the remote branch moved past the validated
#        commit; nothing pushed); 1 the push was refused while the remote
#        branch still sits at the validated commit (actionable stderr); 2 on
#        usage error, git missing, or nothing staged to commit.

set -euo pipefail

RELEASE_PATHS=(.tessl-plugin/plugin.json .codex-plugin/plugin.json CHANGELOG.md changelog.d)
BOT_NAME="github-actions[bot]"
BOT_EMAIL="41898282+github-actions[bot]@users.noreply.github.com"

main() {
  if [[ $# -lt 1 || $# -gt 3 ]]; then
    echo "usage: $0 <version> [remote] [branch]" >&2
    return 2
  fi
  local version="$1" remote="${2:-origin}" branch="${3:-main}"
  [[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] \
    || { echo "error: version '${version}' is not numeric MAJOR.MINOR.PATCH — pass the .version that assemble-release.sh printed" >&2; return 2; }
  command -v git >/dev/null 2>&1 || { echo "error: git is not installed or not on PATH" >&2; return 2; }
  command -v jq >/dev/null 2>&1 \
    || { echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2; return 2; }

  # Clear the index first: a path staged before this script ran must not ride
  # into the release commit. Working-tree edits are kept.
  git reset -q \
    || { echo "error: git reset of the index failed" >&2; return 2; }
  git add -A -- "${RELEASE_PATHS[@]}" \
    || { echo "error: git add of the release files failed" >&2; return 2; }
  if git diff --cached --quiet; then
    echo "error: nothing staged — run scripts/assemble-release.sh first; push-release.sh runs only after an assembly" >&2
    return 2
  fi
  # Author and committer both, through the environment: it outranks any ambient git config.
  export GIT_AUTHOR_NAME="${RELEASE_GIT_NAME:-$BOT_NAME}" GIT_AUTHOR_EMAIL="${RELEASE_GIT_EMAIL:-$BOT_EMAIL}"
  export GIT_COMMITTER_NAME="$GIT_AUTHOR_NAME" GIT_COMMITTER_EMAIL="$GIT_AUTHOR_EMAIL"
  git commit -q -m "chore(release): ${version}" \
    || { echo "error: git commit failed" >&2; return 2; }

  if ! git push -q "$remote" "HEAD:${branch}"; then
    local validated tip
    if ! validated="$(git rev-parse -q --verify 'HEAD^1^{commit}')" \
      || ! git fetch -q "$remote" "$branch" >&2 || ! tip="$(git rev-parse -q --verify 'FETCH_HEAD^{commit}')"; then
      echo "error: push to ${remote}/${branch} was refused and ${remote}/${branch} could not be read back — check the token's push permission and re-run the publish workflow" >&2
      return 1
    fi
    if [[ "$tip" != "$validated" ]]; then
      # A merge landed after checkout: its own publish run validates and releases the new tip.
      echo "push-release: ${remote}/${branch} moved to ${tip} after this run validated ${validated} — nothing pushed; the publish run queued for ${tip} assembles this release" >&2
      jq -n --arg v "$version" '{pushed: false, superseded: true, version: $v, commit: null}'
      return 0
    fi
    echo "error: push to ${remote}/${branch} was refused although ${remote}/${branch} is still the validated commit ${validated} — check branch protection and the token's push permission, then re-run the publish workflow" >&2
    return 1
  fi

  jq -n --arg v "$version" --arg c "$(git rev-parse HEAD)" \
    '{pushed: true, superseded: false, version: $v, commit: $c}'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
