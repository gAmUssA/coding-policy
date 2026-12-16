#!/usr/bin/env bash
# Commit the files scripts/assemble-release.sh wrote and push them to the
# release branch. Run by .github/workflows/publish.yml after an assembly.
#
# Stages only the assembler's outputs — both manifests, CHANGELOG.md and the
# changelog.d/ deletions — so nothing else in the checkout can ride along.
# Commits as `chore(release): <version>` under the github-actions[bot]
# identity (RELEASE_GIT_NAME / RELEASE_GIT_EMAIL override it). A rejected push
# (a merge landed after the checkout the publish workflow gated) is handled in a
# throwaway worktree on the new tip: the release commit is cherry-picked there
# and pushed, and the runner checkout is never moved. The tree the checks ran on
# is the tree the release commit carries; only main's history gains the merge
# beneath the release commit. A cherry-pick conflict fails with nothing pushed.
#
# Usage: push-release.sh <version> [remote] [branch]
#   remote default origin; branch default main
# Out:   one JSON object on stdout:
#          {"pushed": true, "version": "x.y.z", "commit": "<sha>", "landed_on_new_tip": bool}
# Exit:  0 pushed; 1 the release commit conflicts with the new tip, or the push
#        was rejected again (nothing pushed, actionable stderr); 2 on usage
#        error, git missing, or nothing staged to commit.

set -euo pipefail

RELEASE_PATHS=(.native-plugin/plugin.json .codex-plugin/plugin.json CHANGELOG.md changelog.d)
#: Added to RELEASE_PATHS when present; scripts/assemble-release.sh sets its version.
ACR_MANIFEST="agent-plugin.yaml"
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
  local -a paths=("${RELEASE_PATHS[@]}")
  if [[ -f "$ACR_MANIFEST" ]]; then paths+=("$ACR_MANIFEST"); fi
  git add -A -- "${paths[@]}" \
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

  local commit landed=false
  commit="$(git rev-parse HEAD)" \
    || { echo "error: could not read the release commit — the runner checkout is broken; re-run ALL jobs" >&2; return 2; }
  if ! git push -q "$remote" "HEAD:${branch}"; then
    landed=true
    commit="$(land_on_new_tip "$remote" "$branch" "$commit")" || return 1
  fi

  jq -n --arg v "$version" --arg c "$commit" --argjson l "$landed" \
    '{pushed: true, version: $v, commit: $c, landed_on_new_tip: $l}'
}

# land_on_new_tip <remote> <branch> <release commit>: cherry-pick the release commit onto the remote tip in a
# detached throwaway worktree and push it. Prints the pushed commit; the caller's checkout is untouched.
land_on_new_tip() {
  local remote="$1" branch="$2" release="$3" wt tip new rc=0
  echo "push to ${remote}/${branch} rejected — landing the release commit on the new tip from a throwaway worktree; this checkout stays on the gated source" >&2
  git fetch -q "$remote" "$branch" >&2 \
    || { echo "error: could not fetch ${remote}/${branch} — check the network, then re-run ALL jobs" >&2; return 1; }
  tip="$(git rev-parse FETCH_HEAD)" \
    || { echo "error: could not read the fetched ${remote}/${branch} tip — re-run ALL jobs" >&2; return 1; }
  wt="$(mktemp -d)" || { echo "error: could not create a temporary directory — free disk space, then re-run ALL jobs" >&2; return 1; }
  git worktree add -q --detach "$wt" "$tip" >&2 \
    || { echo "error: could not create the throwaway worktree — re-run ALL jobs" >&2; drop_worktree "$wt"; return 1; }
  git -C "$wt" cherry-pick "$release" >&2 || rc=$?
  if (( rc != 0 )); then
    git -C "$wt" cherry-pick --abort >&2 || echo "warning: git cherry-pick --abort failed — the runner checkout is disposable" >&2
    drop_worktree "$wt"
    echo "error: the release commit conflicts with ${remote}/${branch} (a merge touched a release file) — nothing was pushed or published; re-run ALL jobs so the checks and the assembly run on the new tip" >&2
    return 1
  fi
  new="$(git -C "$wt" rev-parse HEAD)" || {
    drop_worktree "$wt"
    echo "error: could not read the cherry-picked commit — nothing was pushed or published; re-run ALL jobs" >&2
    return 1
  }
  if ! git -C "$wt" push -q "$remote" "HEAD:${branch}" >&2; then
    drop_worktree "$wt"
    echo "error: push to ${remote}/${branch} rejected again — nothing was pushed or published; re-run ALL jobs" >&2
    return 1
  fi
  drop_worktree "$wt"
  printf '%s\n' "$new"
}

# drop_worktree <dir>: remove the throwaway worktree; a failure is a warning, the runner checkout is disposable.
drop_worktree() {
  git worktree remove --force "$1" >&2 || echo "warning: could not remove the throwaway worktree ${1} — the runner checkout is disposable" >&2
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
