#!/usr/bin/env bash
# Exercise the real resolver with a local gh transport. No GitHub writes.
set -euo pipefail
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

cleanup() {
  rm -rf "$tmp" || echo "warning: could not remove $tmp" >&2
  return 0
}

# die <line>: report the failed assertion (its source line is the expected
# condition) with what the script returned.
die() {
  local expected captured
  expected=$(sed -n "${1}p" "$SELF") || expected="(source line unreadable)"
  if ! captured=$(cat "$tmp/err"); then captured="(stderr capture unreadable)"; fi
  echo "assertion failed at line $1: ${expected# }" >&2
  echo "  rc=${rc:-?} result=${result:-} stderr=${captured}" >&2
  exit 1
}

SELF=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")

main() {
  local dir script result rc passed=0
  dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
  script="$dir/../verify-merge-ci.sh"
  tmp=$(mktemp -d) || { echo "error: cannot create fixture directory" >&2; exit 2; }
  trap cleanup EXIT
  export GH_HOST=ghe.example.invalid RESOLVE_PUBLISH_RUN_INTERVAL_SEC=1 RESOLVE_PUBLISH_RUN_BUDGET_SEC=1
  export PATH="$tmp:$PATH" LOG="$tmp/calls"
  export HEAD_SHA=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa MERGE_SHA
  export GIT_AUTHOR_NAME=Test GIT_AUTHOR_EMAIL=test@example.invalid
  export GIT_COMMITTER_NAME=Test GIT_COMMITTER_EMAIL=test@example.invalid
  git init -q -b stable "$tmp/project"
  cd "$tmp/project"
  git -c commit.gpgsign=false commit --allow-empty -qm Initial
  local empty
  empty=$(git rev-parse HEAD) || exit 2
  mkdir -p .github/workflows src/deep
  echo 'on: [pull_request, workflow_dispatch]' >.github/workflows/pr.yml
  git add -f .github src
  git -c commit.gpgsign=false commit -qm PR
  local pr_only
  pr_only=$(git rev-parse HEAD) || exit 2
  echo 'on: {push: {branches: [stable], paths: ["src/**", "!src/doc/**"]}}' >.github/workflows/tests.yml
  echo 'on: {push: {tags: ["v*"]}}' >.github/workflows/tag.yml
  echo 'on: {push: {branches-ignore: ["st*"]}}' >.github/workflows/other.yaml
  echo 'on: {push: {paths-ignore: ["src/**", ".github/**"]}}' >.github/workflows/docs.yml
  echo change >src/deep/file
  git add -f .github src
  git -c commit.gpgsign=false commit -qm Push
  MERGE_SHA=$(git rev-parse HEAD) || exit 2
  echo 'on: push' >.github/workflows/pr.yml
  cat > "$tmp/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
[[ " $* " == *" --repo github.com/owner/project "* ]] || exit 97
echo "$*" >> "$LOG"
if [[ "${FAIL_CALL:-}" == "$1 $2" ]]; then exit 99; fi
case "$1 $2" in
  "pr view")
    jq -cn --arg head "${REMOTE_HEAD:-$HEAD_SHA}" --arg sha "$MERGE_SHA" --arg state "${STATE:-MERGED}" \
      '{state:$state,headRefOid:$head,baseRefName:"stable",mergeCommit:{oid:$sha}}' ;;
  "run list")
    [[ "$*" == *"--branch stable"* && "$*" == *"--workflow tests.yml"* ]] || exit 98
    jq -cn --arg sha "$MERGE_SHA" --arg event "${EVENT:-push}" \
      '[{databaseId:24,headBranch:"stable",headSha:"newer",event:"push"},
        {databaseId:17,headBranch:"stable",headSha:$sha,event:$event}]' | jq -r "${!#}" ;;
  "run watch") [[ "$3" == 17 ]] ;;
  "run view") [[ "$3" == 17 ]]; echo "${CONCLUSION:-success}" ;;
  *) exit 96 ;;
esac
GH
  chmod +x "$tmp/gh"
  run_case() {
    : > "$LOG"
    rc=0
    result=$(bash "$script" "${OWNER-owner}" "${REPO-project}" 7 "$HEAD_SHA" "$@" 2>"$tmp/err") || rc=$?
  }
  run_case stable
  if [[ $rc == 0 ]] && jq -e --arg sha "$MERGE_SHA" '.merge_sha==$sha and .base=="stable" and .runs==[17]' <<<"$result" >/dev/null &&
    grep -q 'run watch 17' "$LOG"; then :; else
    die "$LINENO"
  fi
  passed=$((passed+1))
  MERGE_SHA=$pr_only run_case stable
  { [[ $rc == 0 ]] && jq -e '.runs==[]' <<<"$result" >/dev/null && ! grep -q 'run ' "$LOG"; } || die "$LINENO"
  passed=$((passed+1))
  CONCLUSION=failure run_case stable
  { [[ $rc == 1 && -z $result ]] && grep -q failure "$tmp/err"; } || die "$LINENO"
  passed=$((passed+1))
  EVENT=pull_request run_case stable
  { [[ $rc == 1 && -z $result ]] && grep -q 'no .*push-event run' "$tmp/err"; } || die "$LINENO"
  passed=$((passed+1))
  STATE=OPEN run_case stable
  { [[ $rc == 1 && -z $result ]]; } || die "$LINENO"
  REMOTE_HEAD=$MERGE_SHA run_case stable
  { [[ $rc == 1 && -z $result ]]; } || die "$LINENO"
  run_case main
  { [[ $rc == 1 && -z $result ]]; } || die "$LINENO"
  run_case stable --no-push-workflows
  { [[ $rc == 2 && -z $result ]]; } || die "$LINENO"
  passed=$((passed+4))
  reject() {
    local expected=$1 message=$2
    run_case stable
    if [[ $rc != "$expected" || -n $result ]] || ! grep -Fq "$message" "$tmp/err"; then
      echo "expected exit $expected and message: $message" >&2
      die "$LINENO"
    fi
    passed=$((passed+1))
  }
  OWNER='' reject 2 usage
  REPO='' reject 2 usage
  FAIL_CALL='pr view' reject 1 'cannot read PR'
  FAIL_CALL='run watch' reject 1 'watch failed'
  FAIL_CALL='run view' reject 1 'cannot read tests.yml run'
  MERGE_SHA=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb reject 1 'discover push workflows'
  MERGE_SHA=$empty run_case stable
  { [[ $rc == 0 ]] && jq -e '.runs==[]' <<<"$result" >/dev/null; } || die "$LINENO"
  passed=$((passed+1))
  git restore .github/workflows/pr.yml
  mkdir src/doc
  echo text >src/doc/example
  git add -f src/doc/example
  git -c commit.gpgsign=false commit -qm Excluded
  MERGE_SHA=$(git rev-parse HEAD) || exit 2
  run_case stable
  { [[ $rc == 0 ]] && jq -e '.runs==[]' <<<"$result" >/dev/null; } || die "$LINENO"
  passed=$((passed+1))
  echo 'on: push' >.github/workflows/tests.yml
  git add -f .github/workflows/tests.yml
  git -c commit.gpgsign=false commit -qm Unfiltered
  MERGE_SHA=$(git rev-parse HEAD) || exit 2
  run_case stable
  { [[ $rc == 0 ]] && jq -e '.runs==[17]' <<<"$result" >/dev/null; } || die "$LINENO"
  passed=$((passed+1))
  echo 'on: {push: {branches: ["[abc]"]}}' >.github/workflows/tests.yml
  git add -f .github/workflows/tests.yml
  git -c commit.gpgsign=false commit -qm Unsupported
  local unsupported
  unsupported=$(git rev-parse HEAD) || exit 2
  MERGE_SHA=$unsupported reject 1 'cannot evaluate'
  echo 'on: {push: {paths: ["src/**"]}}' >.github/workflows/tests.yml
  git add -f .github/workflows/tests.yml
  local blob
  blob=$(git hash-object -w src/deep/file) || exit 2
  # Exceed Linux's single-argument limit without creating thousands of files.
  awk -v blob="$blob" 'BEGIN {for (i=1;i<=1600;i++) printf "100644 %s\tsrc/%090d\n",blob,i}' |
    git update-index --index-info
  git -c commit.gpgsign=false commit -qm Large
  MERGE_SHA=$(git rev-parse HEAD) || exit 2
  run_case stable
  { [[ $rc == 0 ]] && jq -e '.runs==[17]' <<<"$result" >/dev/null; } || die "$LINENO"
  passed=$((passed+1))
  printf '#!/bin/sh\nexit 1\n' > "$tmp/ruby"
  chmod +x "$tmp/ruby"
  reject 1 'cannot evaluate'
  rm "$tmp/ruby"
  mkdir "$tmp/broken"
  cp "$script" "$tmp/broken/"
  script="$tmp/broken/verify-merge-ci.sh"
  echo 'echo "{}"' > "$tmp/broken/resolve-publish-run.sh"
  reject 1 'invalid resolver output'
  echo "test-summary: passed=$passed failed=0 token=$SUMMARY_TOKEN"
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
