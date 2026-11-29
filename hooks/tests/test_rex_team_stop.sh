#!/usr/bin/env bash
# Outcome-based tests for hooks/rex-team-stop.sh, run the way the agent runs it:
# the Stop JSON on stdin, REX_SESSION and REX_TEAM_HOME in the environment, the
# decision on stdout. Task records are built here, programmatically, in a
# temporary REX_TEAM_HOME (rules/testing-standards.md Fixtures).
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
#   5. python3 absent                                -> silent on stdout, warning, exit 0.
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

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || die "cannot resolve the test directory"
HOOK="$HERE/../rex-team-stop.sh"
[[ -f "$HOOK" ]] || die "hook not found at $HOOK"
LEAD="session:01a1b968-0000-7000-8000-000000000001"

PASS=0
FAIL=0
TMP="$(mktemp -d)" || die "mktemp failed"
trap cleanup EXIT

# write_record <home> <delivered:yes|no>
write_record() {
  local home="$1" delivered="$2" report="$TMP/report.md"
  mkdir -p "$home" || die "cannot create $home"
  if [[ "$delivered" == yes ]]; then
    printf 'task-nonce: n1\n\nbody\n' > "$report" || die "cannot write the report"
  else
    rm -f "$report" || die "cannot remove the report"
  fi
  python3 - "$home" "$report" "$LEAD" <<'PY' || die "cannot write the record"
import json, sys
home, report, lead = sys.argv[1:4]
worker = {"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c",
          "dispatches": [{"nonce": "n1", "report": report, "sent_at": "2026-11-07T12:00:00+00:00"}]}
record = {"schema_version": 7, "task": "t1", "repo": "/r", "base": "b", "session": "session:team", "workers": {"dev": worker},
          "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": lead}
open(home + "/t1.json", "w").write(json.dumps(record))
PY
}

# run_hook <home> <session> <stdin> -> sets OUT, ERR, RC
run_hook() {
  local home="$1" session="$2" input="$3"
  OUT="$(printf '%s' "$input" | env REX_TEAM_HOME="$home" REX_SESSION="$session" bash "$HOOK" 2>"$TMP/err")"
  RC=$?
  ERR="$(cat "$TMP/err")"
}

echo "== bound lead, no delivered report =="
write_record "$TMP/open" no
run_hook "$TMP/open" "$LEAD" '{}'
if [[ "$RC" == 0 && "$OUT" == *'"decision": "block"'* && "$OUT" == *'no delivered report from dev'* ]]; then pass; else fail "expected a block naming dev (rc=$RC out=$OUT err=$ERR)"; fi

echo "== bound lead, everything delivered =="
write_record "$TMP/done" yes
run_hook "$TMP/done" "$LEAD" '{}'
if [[ "$RC" == 0 && -z "$OUT" ]]; then pass; else fail "expected silence (rc=$RC out=$OUT err=$ERR)"; fi

echo "== another terminal =="
run_hook "$TMP/open" "session:somebody-else" '{}'
if [[ "$RC" == 0 && -z "$OUT" ]]; then pass; else fail "expected silence for another terminal (rc=$RC out=$OUT)"; fi

echo "== stop_hook_active =="
run_hook "$TMP/open" "$LEAD" '{"stop_hook_active": true}'
if [[ "$RC" == 0 && -z "$OUT" ]]; then pass; else fail "expected the chain to be allowed (rc=$RC out=$OUT)"; fi

echo "== python3 absent =="
NOPY="$TMP/nopy"
mkdir -p "$NOPY" || die "cannot create $NOPY"
for tool in bash cat dirname env printf; do
  src="$(command -v "$tool")" || die "$tool not found"
  ln -sf "$src" "$NOPY/$tool" || die "cannot link $tool"
done
OUT="$(printf '{}' | env PATH="$NOPY" REX_TEAM_HOME="$TMP/open" REX_SESSION="$LEAD" "$NOPY/bash" "$HOOK" 2>"$TMP/err")"
RC=$?
ERR="$(cat "$TMP/err")"
if [[ "$RC" == 0 && -z "$OUT" && "$ERR" == *'python3 is missing'* ]]; then pass; else fail "expected a warning and no block (rc=$RC out=$OUT err=$ERR)"; fi

echo "test-summary: passed=$PASS failed=$FAIL token=$SUMMARY_TOKEN"
(( FAIL == 0 ))
