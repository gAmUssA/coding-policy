#!/usr/bin/env bash
# Exercise the real resolver with a local gh transport. No GitHub writes.
set -euo pipefail
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

main() {
  local dir script result rc passed=0
  dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd) || exit 2
  script="$dir/../verify-merge-ci.sh"
  tmp=$(mktemp -d) || { echo "error: cannot create fixture directory" >&2; exit 2; }
  trap 'rm -rf "$tmp" || echo "warning: remove $tmp" >&2' EXIT
  export GH_HOST=ghe.example.invalid RESOLVE_PUBLISH_RUN_INTERVAL_SEC=1 RESOLVE_PUBLISH_RUN_BUDGET_SEC=1
  export PATH="$tmp:$PATH" LOG="$tmp/calls"
  export HEAD_SHA=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa MERGE_SHA=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
  cat > "$tmp/gh" <<'GH'
#!/usr/bin/env bash
set -euo pipefail
[[ " $* " == *" --repo github.com/owner/project "* ]] || exit 97
echo "$*" >> "$LOG"
case "$1 $2" in
  "pr view")
    jq -cn --arg head "${REMOTE_HEAD:-$HEAD_SHA}" --arg sha "$MERGE_SHA" --arg state "${STATE:-MERGED}" \
      '{state:$state,headRefOid:$head,baseRefName:"stable",mergeCommit:{oid:$sha}}' ;;
  "run list")
    [[ "$*" == *"--branch stable"* && "$*" == *"--workflow Tests"* ]] || exit 98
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
    result=$(bash "$script" owner project 7 "$HEAD_SHA" "$@" 2>"$tmp/err") || rc=$?
  }
  run_case stable Tests
  if [[ $rc == 0 ]] && jq -e --arg sha "$MERGE_SHA" '.merge_sha==$sha and .base=="stable" and .runs==[17]' <<<"$result" >/dev/null &&
    grep -q 'run watch 17' "$LOG"; then :; else
    cat "$tmp/err" >&2; echo "expected stable run 17" >&2; exit 1
  fi
  passed=$((passed+1))
  run_case stable --no-push-workflows
  [[ $rc == 0 ]] && jq -e '.runs==[]' <<<"$result" >/dev/null && ! grep -q 'run ' "$LOG" || exit 1
  passed=$((passed+1))
  CONCLUSION=failure run_case stable Tests
  [[ $rc == 1 && -z $result ]] && grep -q failure "$tmp/err" || exit 1
  passed=$((passed+1))
  EVENT=pull_request run_case stable Tests
  [[ $rc == 1 && -z $result ]] && grep -q 'no .*push-event run' "$tmp/err" || exit 1
  passed=$((passed+1))
  STATE=OPEN run_case stable --no-push-workflows
  [[ $rc == 1 && -z $result ]] || exit 1
  REMOTE_HEAD=$MERGE_SHA run_case stable Tests
  [[ $rc == 1 && -z $result ]] || exit 1
  run_case main Tests
  [[ $rc == 1 && -z $result ]] || exit 1
  run_case stable
  [[ $rc == 2 && -z $result ]] || exit 1
  passed=$((passed+4))
  echo "test-summary: passed=$passed failed=0 token=$SUMMARY_TOKEN"
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
