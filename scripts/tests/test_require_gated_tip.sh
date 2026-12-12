#!/usr/bin/env bash
# Outcome-based tests for require-gated-tip.sh.
#
# Covers: no assembly (retry) and assembled-without-landing pass; landing,
# missing or junk evidence after an assembly refuse; no argument -> exit 2.
#
# Run: bash scripts/tests/test_require_gated_tip.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/require-gated-tip.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }

command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }

# run <args...> -> OUT, ERR, RC
run() {
  local errf; errf=$(mktemp) || { echo "fatal: mktemp failed" >&2; exit 2; }
  OUT="$(bash "$SCRIPT" "$@" 2>"$errf")"; RC=$?
  ERR="$(cat "$errf")"; rm -f "$errf" || echo "warn: could not remove $errf" >&2
}

main() {
  run false ""
  if [[ $RC -eq 0 ]] && jq -e '.proceed == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "retry, nothing assembled: RC=$RC ERR=$ERR"; fi
  run false true
  if [[ $RC -eq 1 ]] && grep -q "nothing was assembled" <<<"$ERR"; then pass; else fail "no assembly but landed set: RC=$RC ERR=$ERR"; fi
  run true false
  if [[ $RC -eq 0 ]] && jq -e '.proceed == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "assembled, did not land: RC=$RC ERR=$ERR"; fi
  run true true
  if [[ $RC -eq 1 ]] && grep -q 're-run ALL jobs' <<<"$ERR"; then pass; else fail "landed: RC=$RC ERR=$ERR"; fi
  run true ""
  if [[ $RC -eq 1 ]] && grep -q 'not true or false' <<<"$ERR"; then pass; else fail "assembled, output missing: RC=$RC ERR=$ERR"; fi
  run true maybe
  if [[ $RC -eq 1 ]]; then pass; else fail "junk landed: RC=$RC ERR=$ERR"; fi
  run maybe ""
  if [[ $RC -eq 1 ]] && grep -q 'assembled value' <<<"$ERR"; then pass; else fail "junk assembled: RC=$RC ERR=$ERR"; fi
  run false
  if [[ $RC -eq 2 ]] && grep -q usage <<<"$ERR"; then pass; else fail "usage: RC=$RC ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
