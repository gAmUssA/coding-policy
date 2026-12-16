#!/usr/bin/env bash
set -euo pipefail
main() {
  local token="${TEST_SUMMARY_TOKEN:-local}" tmp host file rc
  unset TEST_SUMMARY_TOKEN
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' RETURN
  file=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
  mkdir -p "$tmp/space here/hooks" "$tmp/space here/.native-plugin"
  cp "$file/native-config.sh" "$tmp/space here/hooks/"
  cp "$file/../.native-plugin/plugin.json" "$tmp/space here/.native-plugin/"
  file="$tmp/space here/hooks/native-config.sh"
  for host in codex claude-code; do
    bash "$file" "$host" | jq -e '
      (.hooks.SessionStart | length == 1) and
      (.hooks.Stop[0].hooks | length == 2) and
      all(.hooks[][].hooks[]; .command | contains("space here/hooks/") and endswith(".sh\u0027"))
    ' >/dev/null
  done
  rc=0
  bash "$file" cursor >"$tmp/out" 2>"$tmp/error" || rc=$?
  [[ $rc == 2 && ! -s "$tmp/out" && -s "$tmp/error" ]]
  echo '{}' >"$tmp/space here/.native-plugin/plugin.json"
  rc=0
  bash "$file" codex >"$tmp/out" 2>"$tmp/error" || rc=$?
  [[ $rc == 1 && ! -s "$tmp/out" && -s "$tmp/error" ]]
  echo "test-summary: passed=4 failed=0 token=$token"
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
