#!/usr/bin/env bash
# Outcome-based tests for skills/rex-teamlead/earlier-sessions.sh, through its CLI.
#
# The selector and its resolver are copied into a skills-only layout without hooks/. A fake `rex` (REX_TEAM_REX_BIN) and a stub `rex-team.sh` stand in for the Rex server and the team record
# store: each logs its argv and answers from a fixture file, fails when the file is absent and
# hangs when it holds HANG. The harness drops `set -e` to aggregate results, so every
# fixture-setup command is checked (rules/error-handling.md aggregate-reporting carve-out).
#
# Run: bash skills/rex-teamlead/tests/test_earlier_sessions.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# An expired call must neither finish the sleep nor leave the sleeper running.
expect_stopped() { # <name>
  local pid rc=0
  if [[ -e "$TMP/hang.finished" ]]; then
    fail "$1: the simulated hang finished before the deadline handler intervened"
    rm "$TMP/hang.finished" || die "cannot clear the completion marker"
  fi
  if [[ ! -f "$TMP/hang.pid" ]]; then fail "$1: the hanging call was never made"; return 0; fi
  pid="$(cat "$TMP/hang.pid")" || die "cannot read the hang pid"
  ps -p "$pid" >/dev/null || rc=$?
  case "$rc" in
    1) pass ;;
    0) fail "$1: the hung child $pid is still running"; kill "$pid" || die "cannot stop $pid" ;;
    *) die "ps failed (exit $rc)" ;;
  esac
  rm "$TMP/hang.pid" || die "cannot reset the hang pid"
}

put() { printf '%s\n' "$2" > "$FX/$1" || die "cannot write fixture $1"; }
drop() { rm "$FX/$1" || die "cannot remove fixture $1"; }

row() { # <task> <session> <open_attention>
  printf '{"task":"%s","session":"%s","open_attention":%s,"error":null}' "$1" "$2" "$3"
}
board() { # <row>...
  local IFS=,
  put board "{\"projects\":[{\"repo\":\"/project\",\"tasks\":[$*]}]}"
}
live() { # <session id>...
  local out="" id
  for id in "$@"; do out+="${out:+,}{\"session_id\":\"$id\",\"label\":\"team-old\"}"; done
  put ls "{\"sessions\":[$out]}"
}

# One finished task `old` in session:old, one idle zsh block: the baseline every case mutates.
reset() {
  rm -rf "$FX" || die "cannot reset fixtures"
  mkdir -p "$FX" || die "cannot create fixtures"
  : > "$TMP/calls" || die "cannot reset the call log"
  board "$(row old session:old 0)"
  live session:old
  put status-old '{"task":"old","workers":{}}'
  put blocks-session:old '{"blocks":[{"block_id":"block:b1","label":"shell"}]}'
  put process-session:old-block:b1 '{"last_exit":null,"child":{"name":"login"},"foreground":{"name":"zsh"}}'
  put program_status-session:old-block:b1 '{"records":[]}'
}

run_script() { # [VAR=value...] -- [arg...]; sets OUT, ERR and RC
  local vars=()
  while [[ "$1" != -- ]]; do vars+=("$1"); shift; done
  shift
  OUT="$(env -i PATH="$TOOLS:/usr/bin:/bin" HOME="$TMP" REX_TEAM_REX_BIN="$TMP/rex" \
    ${vars[@]+"${vars[@]}"} bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}
check() { # [arg...]: the usual lead call
  run_script REX_SESSION=session:lead -- --repo "$TMP" --task now --session session:now "$@"
}

# expect <name> <sessions as task|session|state, space separated> <complete|incomplete>
expect() {
  local got
  got="$(jq -r '([.sessions[] | .task + "|" + .session + "|" + .state] | join(" ")) + "#" +
    (if .incomplete == [] then "complete" else "incomplete" end)' <<<"$OUT")"
  if [[ $RC -eq 0 && "$got" == "$2#$3" ]]; then pass; else fail "$1: want '$2#$3' (rc=$RC out=$OUT err=$ERR)"; fi
}

main() {
  local repo jq_bin
  repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)" || die "cannot resolve the repository"
  jq_bin="$(command -v jq)" || die "jq is required"
  TMP="$(mktemp -d -t earlier-sessions-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0
  FX="$TMP/fx"
  TOOLS="$TMP/tools"
  local skill="$TMP/plugin/skills/rex-teamlead"
  mkdir -p "$skill" "$TOOLS" || die "cannot create the plugin copy"
  ln -s "$jq_bin" "$TOOLS/jq" || die "cannot link jq"
  cp "$repo/skills/rex-teamlead/rex-session.sh" "$skill/" || die "cannot copy the session resolver"
  SCRIPT="$skill/earlier-sessions.sh"
  if [[ -f "$repo/skills/rex-teamlead/earlier-sessions.sh" ]]; then
    cp "$repo/skills/rex-teamlead/earlier-sessions.sh" "$SCRIPT" || die "cannot copy earlier-sessions.sh"
  fi

  OUT="$(env -i PATH="$skill" /bin/bash "$SCRIPT" --repo "$TMP" --task now --session session:now 2>"$TMP/err")"; RC=$?
  if [[ $RC -eq 1 && -z "$OUT" ]] &&
    jq -e '.error.code == "no_jq" and (.error.message | contains("brew install jq"))' "$TMP/err" >/dev/null; then
    pass
  else
    fail "missing jq: expected exit 1, empty stdout and no_jq with an install command (rc=$RC out=$OUT)"
  fi

  cat > "$TMP/answer" <<FAKE || die "could not write the fixture reader"
answer() {
  local file="$FX/\$1"
  [[ -f "\$file" ]] || exit 1
  if [[ "\$(cat "\$file")" == HANG ]]; then
    sleep 30 &
    echo "\$!" > "$TMP/hang.pid"
    wait
    : > "$TMP/hang.finished"
  fi
  cat "\$file"
}
FAKE
  cat > "$TMP/rex" <<FAKE || die "could not write the fake rex"
#!/usr/bin/env bash
set -euo pipefail
printf 'rex %s\n' "\$*" >> "$TMP/calls"
printf 'rex %s\n' "\$*" >> "$TMP/all-calls"
source "$TMP/answer"
case "\$*" in
  "whoami --json") answer whoami ;;
  "ls --json") answer ls ;;
  "block ls --session "*" --json --short=false") answer "blocks-\$4" ;;
  "block call --session "*" --block "*" process") answer "process-\$4-\$6" ;;
  "block call --session "*" --block "*" program_status") answer "program_status-\$4-\$6" ;;
  *) exit 2 ;;
esac
FAKE
  chmod +x "$TMP/rex" || die "cannot chmod the fake rex"
  cat > "$skill/rex-team.sh" <<FAKE || die "could not write the rex-team.sh stub"
#!/usr/bin/env bash
set -euo pipefail
printf 'team %s\n' "\$*" >> "$TMP/calls"
printf 'team %s\n' "\$*" >> "$TMP/all-calls"
source "$TMP/answer"
case "\$1 \$2" in
  "board --project") answer board ;;
  "status --task") answer "status-\$3" ;;
  *) exit 2 ;;
esac
FAKE
  : > "$TMP/all-calls" || die "cannot create the call log"

  reset; check
  expect "idle match" "old|session:old|idle" complete
  local want_calls
  want_calls="$(printf 'rex block call --session session:old --block block:b1 %s\n' process program_status)"
  if [[ "$(grep '^rex block call' "$TMP/calls")" == "$want_calls" ]]; then
    pass; else fail "block reads must name their session: $(cat "$TMP/calls")"; fi

  reset; put blocks-session:old '{"blocks":[]}'; check
  expect "empty match" "old|session:old|empty" complete

  reset; board "$(row now session:old 0)"; check
  expect "current task" "" complete

  reset; board "$(row old session:now 0)"; live session:now; check
  expect "current session" "" complete

  reset; board "$(row old session:lead 0)"; live session:lead; check
  expect "lead session from REX_SESSION" "" complete

  reset; board "$(row old session:lead 0)"; live session:lead
  put whoami '{"session_id": "session:lead"}'
  run_script REX_BLOCK=block:lead -- --repo "$TMP" --task now --session session:now
  expect "lead session from rex whoami" "" complete

  reset; run_script REX_BLOCK=block:lead -- --repo "$TMP" --task now --session session:now
  expect "lead session unresolved" "" incomplete

  reset; put status-old '{"task":"old","workers":{"dev":{}}}'; check
  expect "recorded workers" "" complete

  reset; board "$(row old session:old 1)"; check
  expect "open obligation" "" complete

  reset; board "$(row old session:old 0)" "$(row other session:old 1)"; check
  expect "session shared with a protected row" "" complete

  reset; put process-session:old-block:b1 '{"foreground":{"name":"vim"}}'; check
  expect "foreground program" "" complete

  reset; put program_status-session:old-block:b1 '{"records":[{"state":"working"}]}'; check
  expect "program status record" "" complete

  reset; put blocks-session:old '{"blocks":[{"block_id":"block:b1"},{"block_id":"block:b2"}]}'
  put process-session:old-block:b2 '{"foreground":{"name":"claude"}}'; put program_status-session:old-block:b2 '{"records":[]}'; check
  expect "one busy block of two" "" complete

  reset; live session:different; check
  expect "same label, different id" "" complete

  reset; drop board; check
  expect "board fails" "" incomplete

  reset; put board '{"projects":[{"repo":"/project"}]}'; check
  expect "board without tasks" "" incomplete

  reset; board "$(row old session:old 0)" '{"task":"bad","error":{"code":"state_older"}}'; check
  expect "board error row beside a match" "old|session:old|idle" incomplete

  reset; live session:old session:gone
  put board "{\"projects\":[{\"repo\":\"/project\",\"tasks\":[$(row old session:old 0)]},{\"repo\":null,\"tasks\":[$(row gone session:gone 0),{\"task\":\"bad\",\"error\":{\"code\":\"state_older\"}}]}]}"
  put status-gone '{"workers":{}}'; put blocks-session:gone '{"blocks":[]}'; check
  expect "unresolved-project rows are not this project's" "old|session:old|idle" complete

  reset; board "$(row old session:old null)"; check
  expect "unknown obligation count" "" incomplete

  reset; drop ls; check
  expect "rex ls fails" "" incomplete

  reset; put ls HANG
  run_script REX_SESSION=session:lead EARLIER_SESSIONS_CALL_SEC=1 -- --repo "$TMP" --task now --session session:now
  expect "rex ls hangs" "" incomplete
  expect_stopped "rex ls hangs"

  reset; put whoami HANG
  run_script REX_BLOCK=block:lead EARLIER_SESSIONS_CALL_SEC=1 -- --repo "$TMP" --task now --session session:now
  expect "rex whoami hangs" "" incomplete
  expect_stopped "rex whoami hangs"

  reset; put board HANG
  run_script REX_SESSION=session:lead EARLIER_SESSIONS_CALL_SEC=1 -- --repo "$TMP" --task now --session session:now
  expect "board hangs" "" incomplete
  expect_stopped "board hangs"

  reset; put whoami '{"session_count": 3}'
  run_script REX_BLOCK=block:lead -- --repo "$TMP" --task now --session session:now
  expect "whoami names no session" "" incomplete

  reset; board "$(row old session:lead 0)"; live session:lead
  run_script REX_SESSION=lead -- --repo "$TMP" --task now --session session:now
  expect "bare REX_SESSION is the lead" "" complete

  reset; run_script 'REX_SESSION=session:a b' -- --repo "$TMP" --task now --session session:now
  expect "malformed REX_SESSION" "" incomplete

  local marker
  for marker in REX_TEAM_ROLE=dev REX_TEAM_TASK=t1 REX_TEAM_TASK=; do
    reset; run_script REX_SESSION=session:lead "$marker" -- --repo "$TMP" --task now --session session:now
    expect "worker marked by $marker" "" incomplete
  done

  reset; drop status-old; check
  expect "status fails" "" incomplete

  reset; put status-old '{"task":"old"}'; check
  expect "status without workers" "" incomplete

  reset; drop blocks-session:old; check
  expect "block listing fails" "" incomplete

  reset; drop process-session:old-block:b1; check
  expect "process fails" "" incomplete

  reset; put process-session:old-block:b1 '{"last_exit":0}'; check
  expect "process without a foreground" "" incomplete

  reset; drop program_status-session:old-block:b1; check
  expect "program_status fails" "" incomplete

  reset; put program_status-session:old-block:b1 '{}'; check
  expect "program_status without records" "" incomplete

  reset; board "$(row old session:old 0)" "$(row two session:two 0)"; live session:old session:two
  put status-two '{"workers":{}}'; put blocks-session:two '{"blocks":[]}'; check --id session:two
  expect "recheck answers for that id alone" "two|session:two|empty" complete
  if ! grep -q 'status --task old' "$TMP/calls"; then pass; else fail "recheck probed another session: $(cat "$TMP/calls")"; fi

  reset; put process-session:old-block:b1 '{"foreground":{"name":"vim"}}'; check --id session:old
  expect "recheck of a session that became busy" "" complete

  run_script REX_SESSION=session:lead -- --repo "$TMP" --task now
  if [[ $RC -eq 2 && -z "$OUT" && "$(jq -r '.error.code' <<<"$ERR")" == usage_error ]]; then
    pass; else fail "missing --session: want exit 2 usage_error (rc=$RC out=$OUT err=$ERR)"; fi

  check --id old
  if [[ $RC -eq 2 && -z "$OUT" && "$(jq -r '.error.code' <<<"$ERR")" == usage_error ]]; then
    pass; else fail "--id that is no full id: want exit 2 usage_error (rc=$RC out=$OUT err=$ERR)"; fi

  rm "$skill/rex-session.sh" || die "cannot remove fixture resolver"
  check
  if [[ $RC -eq 1 && -z "$OUT" && "$(jq -er '.error.code' <<<"$ERR")" == no_dir ]]; then
    pass; else fail "missing resolver: want one JSON diagnostic (rc=$RC out=$OUT err=$ERR)"; fi

  if [[ -s "$TMP/all-calls" ]] && ! grep -Evq '^(rex (whoami --json|ls --json|block ls --session [^ ]+ --json --short=false|block call --session [^ ]+ --block [^ ]+ (process|program_status))|team (board --project [^ ]+|status --task [^ ]+))$' "$TMP/all-calls"; then
    pass; else fail "a call outside the read-only set: $(cat "$TMP/all-calls")"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
