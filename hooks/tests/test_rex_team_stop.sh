#!/usr/bin/env bash
# Outcome-based tests for hooks/rex-team-stop.sh, run the way the agent runs it:
# the Stop JSON on stdin, REX_SESSION and REX_TEAM_HOME in the environment, the
# decision on stdout. Task records are written here in a temporary REX_TEAM_HOME
# (rules/testing-standards.md Fixtures); the harness needs no interpreter of its
# own beyond bash.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Bound lead, worker without a delivered report -> block JSON, exit 0.
#   2. Bound lead, report delivered, nothing open    -> silent, exit 0.
#   3. Another terminal                              -> silent, exit 0.
#   4. stop_hook_active                              -> silent, exit 0.
#   5. python3 absent, a Rex terminal                -> one structured block, exit 0.
#   6. python3 absent, stop_hook_active              -> silent, warning, exit 0.
#   7. python3 absent, a Rex worker (REX_TEAM_ROLE)  -> silent, warning, exit 0.
#   8. python3 absent, outside Rex                   -> silent, warning, exit 0.
#   8b. python3 absent, a Rex terminal `team up` never marked -> silent, warning, exit 0.
#   9. python3 exits non-zero, a Rex terminal        -> one structured block naming the exit.
#  10. python3 exits non-zero, stop_hook_active      -> silent, exit 0.
#  11. python3 exits non-zero, a Rex terminal `team up` never marked -> silent, warning, exit 0.
#  12. stdin unreadable (a directory), a marked lead -> silent, warning, exit 0.
#  13. a marker that is not exactly `schema_version: 1` and a newline -> no hold.
#  14. the exact marker -> one structured block.
#  (case 12 label continues)                  -> one structured block, exit 0.
#
# Run: bash hooks/tests/test_rex_team_stop.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

LEAD="session:01a1b968-0000-7000-8000-000000000001"
ACTIVE='{"stop_hook_active": true}'

# write_record <home> <delivered:yes|no> <marked:yes|no>: the marker is what `team up` leaves in a lead's terminal.
write_record() {
  local home="$1" delivered="$2" marked="$3"
  local report="$home/report.md"
  mkdir -p "$home" || die "cannot create $home"
  if [[ "$delivered" == yes ]]; then
    printf 'task-nonce: n1\n\nbody\n' > "$report" || die "cannot write the report"
  else
    rm -f "$report" || die "cannot remove the report"
  fi
  if [[ "$marked" == yes ]]; then
    mkdir -p "$home/leads" || die "cannot create $home/leads"
    printf 'schema_version: 1\n' > "$home/leads/${LEAD#session:}" || die "cannot write the lead marker"
  fi
  cat > "$home/t1.json" <<JSON || die "cannot write the record"
{"schema_version": 8, "task": "t1", "repo": "/r", "base": "b", "session": "session:team",
 "workers": {"dev": {"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c",
   "dispatches": [{"nonce": "n1", "report": "$report", "sent_at": "2026-11-07T12:00:00+00:00"}]}},
 "diagnoses": [], "ledger": [], "attention": [], "stows": [], "retros": [], "lead_session": "$LEAD"}
JSON
}

# link_tools <dir> [python3-body]: a PATH holding bash and the coreutils the hook
# uses, and, with a body, a python3 that runs it.
link_tools() {
  local dir="$1" body="${2:-}" tool src
  mkdir -p "$dir" || die "cannot create $dir"
  for tool in bash cat cmp dirname env printf; do
    src="$(command -v "$tool")" || die "$tool not found"
    ln -sf "$src" "$dir/$tool" || die "cannot link $tool"
  done
  if [[ -n "$body" ]]; then
    printf '#!/bin/sh\n%s\n' "$body" > "$dir/python3" || die "cannot write the fake python3"
    chmod +x "$dir/python3" || die "cannot chmod the fake python3"
  fi
}

# run_hook <path> <home> <session> <role> <stdin> -> sets OUT, ERR, RC
run_hook() {
  local path="$1" home="$2" session="$3" role="$4" input="$5"
  local -a vars=(PATH="$path" REX_TEAM_HOME="$home")
  [[ -n "$session" ]] && vars+=(REX_SESSION="$session")
  [[ -n "$role" ]] && vars+=(REX_TEAM_ROLE="$role")
  OUT="$(printf '%s' "$input" | env -i "${vars[@]}" "$BASH" "$HOOK" 2>"$TMP/err")"
  RC=$?
  ERR="$(cat "$TMP/err")"
}

expect_silent() { # <label>
  if [[ "$RC" == 0 && -z "$OUT" ]]; then pass; else fail "$1: expected silence (rc=$RC out=$OUT err=$ERR)"; fi
}

expect_block() { # <label> <fragment>
  if [[ "$RC" == 0 && "$OUT" == *'"decision": "block"'* && "$OUT" == *"$2"* ]]; then pass; else fail "$1: expected a block containing '$2' (rc=$RC out=$OUT err=$ERR)"; fi
}

main() {
  local here
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || die "cannot resolve the test directory"
  HOOK="$here/../rex-team-stop.sh"
  [[ -f "$HOOK" ]] || die "hook not found at $HOOK"
  PASS=0
  FAIL=0
  TMP="$(mktemp -d)" || die "mktemp failed"
  trap cleanup EXIT

  local real_path="$PATH" no_python="$TMP/nopy" failing_python="$TMP/failpy"
  link_tools "$no_python"
  link_tools "$failing_python" 'exit 7'
  write_record "$TMP/open" no yes
  write_record "$TMP/done" yes yes
  write_record "$TMP/unmarked" no no

  echo "== 1. bound lead, no delivered report =="
  run_hook "$real_path" "$TMP/open" "$LEAD" "" '{}'
  expect_block 1 'no delivered report from dev'
  echo "== 2. bound lead, everything delivered =="
  run_hook "$real_path" "$TMP/done" "$LEAD" "" '{}'
  expect_silent 2
  echo "== 3. another terminal =="
  run_hook "$real_path" "$TMP/open" "session:somebody-else" "" '{}'
  expect_silent 3
  echo "== 4. stop_hook_active =="
  run_hook "$real_path" "$TMP/open" "$LEAD" "" "$ACTIVE"
  expect_silent 4

  echo "== 5. python3 absent, a Rex terminal =="
  run_hook "$no_python" "$TMP/open" "$LEAD" "" '{}'
  expect_block 5 'python3 is missing'
  echo "== 6. python3 absent, stop_hook_active =="
  run_hook "$no_python" "$TMP/open" "$LEAD" "" "$ACTIVE"
  expect_silent 6
  [[ "$ERR" == *'python3 is missing'* ]] || fail "6: expected the warning on stderr (err=$ERR)"
  echo "== 7. python3 absent, a Rex worker =="
  run_hook "$no_python" "$TMP/open" "$LEAD" "dev" '{}'
  expect_silent 7
  echo "== 8. python3 absent, outside Rex =="
  run_hook "$no_python" "$TMP/open" "" "" '{}'
  expect_silent 8
  echo "== 8b. python3 absent, a Rex terminal no up marked =="
  run_hook "$no_python" "$TMP/unmarked" "$LEAD" "" '{}'
  expect_silent 8b

  echo "== 9. python3 exits non-zero, a Rex terminal =="
  run_hook "$failing_python" "$TMP/open" "$LEAD" "" '{}'
  expect_block 9 'exit 7'
  echo "== 10. python3 exits non-zero, stop_hook_active =="
  run_hook "$failing_python" "$TMP/open" "$LEAD" "" "$ACTIVE"
  expect_silent 10
  echo "== 11. python3 exits non-zero, a Rex terminal no up marked =="
  run_hook "$failing_python" "$TMP/unmarked" "$LEAD" "" '{}'
  expect_silent 11

  echo "== 12. the Stop input cannot be read (stdin is a directory), a marked lead =="
  OUT="$(env -i PATH="$real_path" REX_TEAM_HOME="$TMP/open" REX_SESSION="$LEAD" "$BASH" "$HOOK" 2>"$TMP/err" <"$TMP")"
  RC=$?
  ERR="$(cat "$TMP/err")"
  expect_silent 12
  [[ "$ERR" == *'could not be read'* ]] || fail "12: expected the warning on stderr (err=$ERR)"

  local marker="$TMP/open/leads/${LEAD#session:}" content
  for content in 'schema_version: 1' 'schema_version: 1\n\n' 'schema_version: 2\n' '' 'leader\n'; do
    printf '%b' "$content" > "$marker" || die "cannot rewrite the marker"
    echo "== 13. a malformed marker ($content) marks nothing =="
    run_hook "$no_python" "$TMP/open" "$LEAD" "" '{}'
    expect_silent 13
  done
  printf 'schema_version: 1\n' > "$marker" || die "cannot restore the marker"
  echo "== 14. the exact marker marks a lead =="
  run_hook "$no_python" "$TMP/open" "$LEAD" "" '{}'
  expect_block 14 'python3 is missing'

  echo "test-summary: passed=$PASS failed=$FAIL token=$SUMMARY_TOKEN"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
