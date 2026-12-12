#!/usr/bin/env bash
# Outcome-based tests for check-rust-suite.sh.
#
# Covers:
#   1. all, crate, bootstrap     -> exit 0
#   2. an unknown suite, a case variant, an empty string -> exit 1, actionable stderr
#   3. no argument, two arguments -> exit 2
#
# Run: bash scripts/tests/test_check_rust_suite.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/check-rust-suite.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }

# run <args...> -> ERR, RC
run() { ERR="$(bash "$SCRIPT" "$@" 2>&1)"; RC=$?; }

main() {
  local s
  for s in all crate bootstrap; do
    run "$s"; if [[ $RC -eq 0 ]]; then pass; else fail "$s accepted: RC=$RC ERR=$ERR"; fi
  done
  for s in crates Crate ""; do
    run "$s"; if [[ $RC -eq 1 ]] && grep -q 'is not all, crate or bootstrap' <<<"$ERR"; then pass; else fail "'$s' rejected: RC=$RC ERR=$ERR"; fi
  done
  run; if [[ $RC -eq 2 ]]; then pass; else fail "no arg: RC=$RC"; fi
  run all crate; if [[ $RC -eq 2 ]]; then pass; else fail "two args: RC=$RC"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
