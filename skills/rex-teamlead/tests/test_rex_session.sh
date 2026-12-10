#!/usr/bin/env bash
# Outcome-based tests for skills/rex-teamlead/rex-session.sh.
#
# The script is copied into a temp plugin beside the real hooks/bounded-run.sh; a fake `rex`
# named by REX_TEAM_REX_BIN stands in for the Rex server, the process boundary the script asks
# (`rex whoami --json`). The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. REX_SESSION exported       -> that session, source env; rex is never asked.
#   2. Only REX_BLOCK exported    -> the session_id of `rex whoami --json`, source whoami.
#   3. A worker (REX_TEAM_ROLE)   -> exit 1, rex never asked.
#   4. Not a Rex terminal         -> exit 1 naming the fix.
#   5. rex fails, answers no session_id, or never answers -> exit 1 with an actionable envelope.
#   6. A malformed REX_SESSION    -> exit 1.
#
# Run: bash skills/rex-teamlead/tests/test_rex_session.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# mk_rex <path> <body>: a fake rex that logs its argv to $TMP/rex.log, then runs <body>.
mk_rex() {
  cat > "$1" <<FAKE || die "could not write the fake rex at $1"
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "\$*" >> "$TMP/rex.log"
$2
FAKE
  chmod +x "$1" || die "could not chmod the fake rex at $1"
}

# run_session [VAR=value...]: runs the script in a clean environment; sets OUT, ERR and RC.
run_session() {
  OUT="$(env -i PATH="/usr/bin:/bin" HOME="$TMP" REX_TEAM_REX_BIN="$REX" "$@" bash "$SESSION" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  local repo
  repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)" || die "cannot resolve the repository"
  command -v jq >/dev/null 2>&1 || die "jq is required"
  TMP="$(mktemp -d -t rex-session-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0
  mkdir -p "$TMP/plugin/skills/rex-teamlead" "$TMP/plugin/hooks" || die "cannot create the plugin copy"
  cp "$repo/skills/rex-teamlead/rex-session.sh" "$TMP/plugin/skills/rex-teamlead/" || die "cannot copy rex-session.sh"
  cp "$repo/hooks/bounded-run.sh" "$TMP/plugin/hooks/" || die "cannot copy bounded-run.sh"
  SESSION="$TMP/plugin/skills/rex-teamlead/rex-session.sh"
  REX="$TMP/rex"
  mk_rex "$REX" 'case "$*" in "whoami --json") printf "{\"session_count\": 3, \"session_id\": \"session:01abc-def\", \"block_id\": \"block:b1\"}\n" ;; *) exit 2 ;; esac'

  : > "$TMP/rex.log" || die "cannot reset the rex log"
  run_session REX_SESSION=session:01env REX_BLOCK=block:b1
  if [[ $RC -eq 0 && "$(jq -r '.session + "|" + .source' <<<"$OUT")" == "session:01env|env" && ! -s "$TMP/rex.log" ]]; then
    pass; else fail "1 env: expected session:01env from env without asking rex (rc=$RC out=$OUT log=$(cat "$TMP/rex.log"))"; fi

  run_session REX_SESSION=01bare
  if [[ $RC -eq 0 && "$(jq -r '.session + "|" + .source' <<<"$OUT")" == "session:01bare|env" ]]; then
    pass; else fail "1 bare id: expected the session: prefix added (rc=$RC out=$OUT)"; fi

  : > "$TMP/rex.log" || die "cannot reset the rex log"
  run_session REX_BLOCK=block:b1
  if [[ $RC -eq 0 && "$(jq -r '.session + "|" + .source' <<<"$OUT")" == "session:01abc-def|whoami" && "$(cat "$TMP/rex.log")" == "whoami --json" ]]; then
    pass; else fail "2 whoami: expected session:01abc-def from rex whoami --json (rc=$RC out=$OUT log=$(cat "$TMP/rex.log"))"; fi

  : > "$TMP/rex.log" || die "cannot reset the rex log"
  run_session REX_BLOCK=block:b1 REX_TEAM_ROLE=dev
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == worker && ! -s "$TMP/rex.log" ]]; then
    pass; else fail "3 worker: expected exit 1 without asking rex (rc=$RC err=$ERR)"; fi

  run_session REX_BLOCK=block:b1 REX_SESSION=session:01env REX_TEAM_ROLE=dev REX_TEAM_TASK=t1
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == worker && -z "$OUT" ]]; then
    pass; else fail "3 worker with an inherited REX_SESSION: expected exit 1 and no session (rc=$RC out=$OUT err=$ERR)"; fi
  run_session REX_SESSION=session:01env REX_TEAM_TASK=
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == worker && -z "$OUT" ]]; then
    pass; else fail "3 worker with an empty REX_TEAM_TASK: expected exit 1 and no session (rc=$RC out=$OUT err=$ERR)"; fi
  run_session REX_SESSION=session:01env REX_TEAM_TASK=t1
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == worker && -z "$OUT" ]]; then
    pass; else fail "3 worker marked by REX_TEAM_TASK alone: expected exit 1 and no session (rc=$RC out=$OUT err=$ERR)"; fi

  run_session
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == not_rex && "$ERR" == *"Rex pane"* ]]; then
    pass; else fail "4 not rex: expected exit 1 naming the fix (rc=$RC err=$ERR)"; fi

  mk_rex "$TMP/rex-fail" 'exit 3'
  REX="$TMP/rex-fail"; run_session REX_BLOCK=block:b1
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == whoami_failed && "$ERR" == *"rex whoami"* ]]; then
    pass; else fail "5 failing rex: expected whoami_failed (rc=$RC err=$ERR)"; fi

  mk_rex "$TMP/rex-nosession" 'printf "{\"session_count\": 3}\n"'
  REX="$TMP/rex-nosession"; run_session REX_BLOCK=block:b1
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == no_session ]]; then
    pass; else fail "5 no session_id: expected no_session (rc=$RC err=$ERR)"; fi

  mk_rex "$TMP/rex-hang" 'sleep 30'
  REX="$TMP/rex-hang"; run_session REX_BLOCK=block:b1 REX_SESSION_BUDGET_SEC=1
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == whoami_failed ]]; then
    pass; else fail "5 hanging rex: expected whoami_failed after the deadline (rc=$RC err=$ERR)"; fi

  REX="$TMP/rex"; run_session REX_SESSION='session:a b'
  if [[ $RC -eq 1 && "$(jq -r '.error.code' <<<"$ERR")" == bad_session ]]; then
    pass; else fail "6 malformed: expected bad_session (rc=$RC err=$ERR)"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
