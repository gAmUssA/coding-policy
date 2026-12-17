#!/usr/bin/env bash
# Check argument rejection before any Rex or Git work. The Python suite drives the watcher.
set -euo pipefail
main() {
  local script token rc=0 answer
  script="$(dirname "${BASH_SOURCE[0]}")/../rex-review.py"
  token="${TEST_SUMMARY_TOKEN:-}"
  unset TEST_SUMMARY_TOKEN
  answer=$(uv run --no-project --no-python-downloads --python '>=3.11' python -I "$script" \
    unknown owner app 1 base head 2>&1) || rc=$?
  if [[ $rc -ne 2 || $answer != *"Select claude or grok."* ]]; then
    echo "Expected an actionable usage error for an unknown reviewer, got $rc $answer" >&2
    return 1
  fi
  echo "test-summary: passed=1 failed=0 token=$token"
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main
fi
