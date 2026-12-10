#!/usr/bin/env bash
# Outcome-based tests for hooks/rex-team-stop.sh, run the way the agent runs it:
# the Stop JSON on stdin, REX_SESSION and REX_TEAM_HOME in the environment, the
# decision on stdout. The hook and the real build-rexlead.sh are copied into a
# temp plugin whose path holds a space, the hook at mode 0644 as installed; a
# fake `uname` reports macOS on Apple Silicon and a fake `cargo` records any
# call. A ready cache entry holds a fake `rexlead-stop`, so the wrapper is
# tested here; the gate's own decisions are rexlead/tests/hook.rs and, through
# the real binaries, rexlead/tests/registered.rs.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Ready gate that blocks     -> its line on stdout, the Stop JSON on its stdin.
#   2. Ready gate, nothing open   -> silent, exit 0.
#   3. Outside Rex (no REX_SESSION) or a worker (REX_TEAM_ROLE) -> silent;
#      neither the bootstrap nor the gate runs.
#   4. Not built, a marked lead   -> one structured block naming the build;
#      cargo never runs and no cache directory is created.
#   5. Not built, stop_hook_active -> silent, warning, exit 0.
#   6. Not built, a Rex terminal `team up` never marked -> silent, warning.
#   7. Gate exits non-zero, a marked lead -> one block naming the exit.
#   8. Gate exits non-zero, stop_hook_active -> silent.
#   9. stdin unreadable (a directory), a marked lead -> silent, warning.
#  10. A marker that is not exactly `schema_version: 1` and a newline -> no
#      hold; the exact marker -> one structured block.
#  11. Read-only: no case writes into the plugin tree or the cache.
#  12. A gate with no verdict (exit 70, rexlead-stop's NO_VERDICT_EXIT), a
#      marked lead -> one block naming the exit; stop_hook_active -> silent.
#  13. A marker that exists but cannot be read, no ready gate -> one block.
#  14. REX_SESSION unset, REX_BLOCK set -> the session `rex whoami --json` names
#      binds the gate; a Rex that names none -> silent, warning.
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
#: The crate directory build-rexlead.sh reads, relative to the skill.
CRATE=rexlead

# A plugin copy holding the hook (mode 0644), the real bootstrap and a minimal crate.
mk_plugin() { # <dir>
  local repo
  repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || die "cannot resolve the repository"
  mkdir -p "$1/hooks" "$1/skills/rex-teamlead/$CRATE/src" || die "cannot create $1"
  cp "$repo/hooks/rex-team-stop.sh" "$1/hooks/" || die "cannot copy the hook"
  chmod 644 "$1/hooks/rex-team-stop.sh" || die "cannot chmod the hook"
  cp "$repo/skills/rex-teamlead/build-rexlead.sh" "$repo/skills/rex-teamlead/rex-session.sh" "$1/skills/rex-teamlead/" || die "cannot copy the bootstrap and rex-session.sh"
  cp "$repo/hooks/bounded-run.sh" "$1/hooks/" || die "cannot copy bounded-run.sh"
  printf '[package]\nname = "rexlead"\n' > "$1/skills/rex-teamlead/$CRATE/Cargo.toml" || die "cannot write Cargo.toml"
  printf 'version = 4\n' > "$1/skills/rex-teamlead/$CRATE/Cargo.lock" || die "cannot write Cargo.lock"
  printf '// minimal\n' > "$1/skills/rex-teamlead/$CRATE/src/lib.rs" || die "cannot write lib.rs"
}

# Tools on PATH: a fake uname (macOS on Apple Silicon) and a cargo that logs any call.
mk_tools() { # <dir>
  mkdir -p "$1" || die "cannot create $1"
  # shellcheck disable=SC2016 # the fake's own $1, written literally
  printf '#!/bin/sh\ncase "$1" in -s) echo Darwin ;; -m) echo arm64 ;; *) exit 64 ;; esac\n' > "$1/uname" || die "cannot write uname"
  printf '#!/bin/sh\necho "$*" >> %q\nexit 1\n' "$1/cargo.log" > "$1/cargo" || die "cannot write cargo"
  chmod +x "$1/uname" "$1/cargo" || die "cannot chmod the tools"
}

# The cache entry the bootstrap reads for <plugin> under <home>, from its own key function.
entry_of() { # <plugin> <home> <tools>
  local skill="$1/skills/rex-teamlead" key
  # The bootstrap under test is sourced for its own key function.
  key="$(PATH="$3:$PATH" bash -c 'source "$1/build-rexlead.sh" && src="$1/$2" && files="$(source_files "$src")" && source_key "$src" "$files"' _ "$skill" "$CRATE")" \
    || die "cannot compute the cache key"
  printf '%s/Library/Caches/coding-policy/rexlead/arm64-%s' "$2" "$key"
}

# A ready entry whose rexlead-stop logs its stdin and acts on $FAKE_GATE: block, silent or fail.
mk_ready() { # <entry> <log>
  mkdir -p "$1" || die "cannot create $1"
  chmod 700 "$(dirname "$(dirname "$(dirname "$1")")")" "$(dirname "$(dirname "$1")")" "$(dirname "$1")" "$1" || die "cannot make the cache private"
  printf '#!/bin/sh\nexit 0\n' > "$1/rexlead" || die "cannot write rexlead"
  cat > "$1/rexlead-stop" <<GATE || die "cannot write rexlead-stop"
#!/bin/sh
cat >> "$2"
case "\${FAKE_GATE:-silent}" in
  block) printf '{"decision": "block", "reason": "gate says open"}\n' ;;
  fail) exit 7 ;;
  noverdict) echo 'rex-team-stop: could not evaluate (RuntimeError)' >&2; exit 70 ;;
esac
GATE
  chmod 700 "$1/rexlead" "$1/rexlead-stop" || die "cannot chmod the binaries"
}

# write_record <home> <marked:yes|no>: the marker is what `team up` leaves in a lead's terminal.
write_record() {
  local home="$1" marked="$2"
  mkdir -p "$home" || die "cannot create $home"
  if [[ "$marked" == yes ]]; then
    mkdir -p "$home/leads" || die "cannot create $home/leads"
    printf 'schema_version: 1\n' > "$home/leads/${LEAD#session:}" || die "cannot write the lead marker"
  fi
}

# run_hook <home> <state> <session> <role> <stdin> [VAR=value...] -> sets OUT, ERR, RC
run_hook() {
  local home="$1" state="$2" session="$3" role="$4" input="$5"
  shift 5
  local -a vars=(PATH="$TOOLS:/usr/bin:/bin" HOME="$home" REX_TEAM_HOME="$state" "$@")
  [[ -n "$session" ]] && vars+=(REX_SESSION="$session")
  [[ -n "$role" ]] && vars+=(REX_TEAM_ROLE="$role")
  OUT="$(printf '%s' "$input" | env -i "${vars[@]}" bash "$HOOK" 2>"$TMP/err")"
  RC=$?
  ERR="$(cat "$TMP/err")"
}

expect_silent() { # <label>
  if [[ "$RC" == 0 && -z "$OUT" ]]; then pass; else fail "$1: expected silence (rc=$RC out=$OUT err=$ERR)"; fi
}

expect_block() { # <label> <fragment>
  if [[ "$RC" == 0 && "$OUT" == *'"decision": "block"'* && "$OUT" == *"$2"* && "$(printf '%s\n' "$OUT" | wc -l | tr -d ' ')" == 1 ]]; then
    pass; else fail "$1: expected one block containing '$2' (rc=$RC out=$OUT err=$ERR)"; fi
}

# Every path and file digest under <dir>, for before/after comparison.
tree_state() { # <dir>
  (cd "$1" && find . -print | LC_ALL=C sort && find . -type f -exec shasum -a 256 {} + | LC_ALL=C sort)
}

main() {
  PASS=0
  FAIL=0
  TMP="$(mktemp -d)" || die "mktemp failed"
  trap cleanup EXIT
  local plugin="$TMP/installed plugin" ready="$TMP/ready-home" bare="$TMP/bare-home" entry log="$TMP/gate.log"
  TOOLS="$TMP/tools"
  mk_plugin "$plugin"
  mk_tools "$TOOLS"
  HOOK="$plugin/hooks/rex-team-stop.sh"
  entry="$(entry_of "$plugin" "$ready" "$TOOLS")" || die "no entry"
  mk_ready "$entry" "$log"
  mkdir -p "$bare" || die "cannot create $bare"
  write_record "$TMP/marked" yes
  write_record "$TMP/unmarked" no
  local plugin_before cache_before
  plugin_before="$(tree_state "$plugin")" || die "cannot record the plugin"
  cache_before="$(tree_state "$ready")" || die "cannot record the cache"

  echo "== 1. a ready gate that blocks =="
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{"session_id": "x"}' FAKE_GATE=block
  expect_block 1 'gate says open'
  [[ "$(cat "$log")" == '{"session_id": "x"}' ]] || fail "1: the gate did not get the Stop JSON verbatim (got $(cat "$log"))"
  echo "== 2. a ready gate, nothing open =="
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{}' FAKE_GATE=silent
  expect_silent 2
  [[ -z "$ERR" ]] || fail "2: expected no warning (err=$ERR)"

  echo "== 3. outside Rex, or a worker =="
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "" "" '{}' FAKE_GATE=block
  expect_silent "3 outside Rex"
  run_hook "$ready" "$TMP/marked" "session:" "" '{}' FAKE_GATE=block
  expect_silent "3 bare prefix"
  run_hook "$ready" "$TMP/marked" "$LEAD" dev '{}' FAKE_GATE=block
  expect_silent "3 worker"
  [[ ! -s "$log" ]] || fail "3: the gate ran outside a lead's terminal"

  echo "== 4. not built, a marked lead =="
  run_hook "$bare" "$TMP/marked" "$LEAD" "" '{}'
  expect_block 4 'no ready rexlead could be located'
  [[ ! -s "$TOOLS/cargo.log" && ! -e "$bare/Library" ]] || fail "4: the hook built or created a cache (cargo=$(cat "$TOOLS/cargo.log" 2>&1))"
  echo "== 5. not built, stop_hook_active =="
  run_hook "$bare" "$TMP/marked" "$LEAD" "" "$ACTIVE"
  expect_silent 5
  [[ "$ERR" == *'could be located'* ]] || fail "5: expected the warning on stderr (err=$ERR)"
  echo "== 6. not built, a Rex terminal no up marked =="
  run_hook "$bare" "$TMP/unmarked" "$LEAD" "" '{}'
  expect_silent 6
  [[ "$ERR" == *'could be located'* ]] || fail "6: expected the warning on stderr (err=$ERR)"

  echo "== 7. the gate exits non-zero, a marked lead =="
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{}' FAKE_GATE=fail
  expect_block 7 'exit 7'
  echo "== 8. the gate exits non-zero, stop_hook_active =="
  run_hook "$ready" "$TMP/marked" "$LEAD" "" "$ACTIVE" FAKE_GATE=fail
  expect_silent 8

  echo "== 9. the Stop input cannot be read (stdin is a directory), a marked lead =="
  OUT="$(env -i PATH="$TOOLS:/usr/bin:/bin" HOME="$ready" REX_TEAM_HOME="$TMP/marked" REX_SESSION="$LEAD" FAKE_GATE=block bash "$HOOK" 2>"$TMP/err" <"$TMP")"
  RC=$?
  ERR="$(cat "$TMP/err")"
  expect_silent 9
  [[ "$ERR" == *'could not be read'* ]] || fail "9: expected the warning on stderr (err=$ERR)"

  local marker="$TMP/marked/leads/${LEAD#session:}" content
  for content in 'schema_version: 1' 'schema_version: 1\n\n' 'schema_version: 2\n' '' 'leader\n'; do
    printf '%b' "$content" > "$marker" || die "cannot rewrite the marker"
    echo "== 10. a malformed marker ($content) marks nothing =="
    run_hook "$bare" "$TMP/marked" "$LEAD" "" '{}'
    expect_silent 10
  done
  printf 'schema_version: 1\n' > "$marker" || die "cannot restore the marker"
  echo "== 10. the exact marker marks a lead =="
  run_hook "$bare" "$TMP/marked" "$LEAD" "" '{}'
  expect_block 10 'no ready rexlead could be located'

  echo "== 12. a gate with no verdict, a marked lead =="
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{}' FAKE_GATE=noverdict
  expect_block 12 'exit 70'
  run_hook "$ready" "$TMP/marked" "$LEAD" "" "$ACTIVE" FAKE_GATE=noverdict
  expect_silent "12 stop_hook_active"

  echo "== 13. a marker that cannot be read still marks a lead =="
  chmod 000 "$marker" || die "cannot make the marker unreadable"
  run_hook "$bare" "$TMP/marked" "$LEAD" "" '{}'
  chmod 644 "$marker" || die "cannot restore the marker"
  expect_block 13 'no ready rexlead could be located'
  [[ "$ERR" == *'holding as for a lead'* ]] || fail "13: expected the marker warning on stderr (err=$ERR)"

  echo "== 14. REX_SESSION unset in a Rex terminal =="
  cat > "$TMP/rex-whoami" <<FAKE || die "cannot write the fake rex"
#!/usr/bin/env bash
set -euo pipefail
printf '{"session_id": "${LEAD}"}\n'
FAKE
  chmod +x "$TMP/rex-whoami" || die "cannot chmod the fake rex"
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "" "" '{"session_id": "x"}' FAKE_GATE=block REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-whoami"
  expect_block "14 resolved" 'gate says open'
  printf '#!/usr/bin/env bash\nset -euo pipefail\nprintf "{}"\n' > "$TMP/rex-silent" || die "cannot write the silent fake rex"
  chmod +x "$TMP/rex-silent" || die "cannot chmod the silent fake rex"
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "" "" '{}' FAKE_GATE=block REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-silent"
  expect_silent "14 unresolved"
  [[ "$ERR" == *'named no session'* && ! -s "$log" ]] || fail "14: expected the warning and no gate run (err=$ERR)"

  echo "== 14. a worker marked by REX_TEAM_TASK alone never resolves a session =="
  rm -f "$TMP/rex-was-called" || die "cannot reset the spy marker"
  printf '#!/usr/bin/env bash\nset -euo pipefail\ntouch "%s/rex-was-called"\nprintf "{}"\n' "$TMP" > "$TMP/rex-spy" || die "cannot write the spy rex"
  chmod +x "$TMP/rex-spy" || die "cannot chmod the spy rex"
  run_hook "$ready" "$TMP/marked" "" "" '{}' FAKE_GATE=block REX_BLOCK=block:b1 REX_TEAM_TASK=t1 REX_TEAM_REX_BIN="$TMP/rex-spy"
  expect_silent "14 task-only worker"
  [[ ! -e "$TMP/rex-was-called" && -z "$ERR" ]] || fail "14: a task-only worker asked rex or warned (err=$ERR)"

  echo "== 14. a worker marked by REX_TEAM_TASK alone, with an inherited REX_SESSION, is never held =="
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{}' FAKE_GATE=block REX_TEAM_TASK=t1
  expect_silent "14 task-only worker with a session"
  [[ ! -s "$log" ]] || fail "14: the gate ran for a task-only worker"

  echo "== 14. an empty REX_TEAM_TASK still marks a worker =="
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/marked" "$LEAD" "" '{}' FAKE_GATE=block REX_TEAM_TASK=
  expect_silent "14 empty task marker"
  [[ ! -s "$log" ]] || fail "14: the gate ran for a worker with an empty REX_TEAM_TASK"

  echo "== 14. no lead marker anywhere: rex is never asked =="
  printf '#!/usr/bin/env bash\nset -euo pipefail\ntouch "%s/rex-was-called"\nprintf "{}"\n' "$TMP" > "$TMP/rex-spy" || die "cannot write the spy rex"
  chmod +x "$TMP/rex-spy" || die "cannot chmod the spy rex"
  run_hook "$ready" "$TMP/unmarked" "" "" '{}' FAKE_GATE=block REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-spy"
  expect_silent "14 no marker"
  [[ ! -e "$TMP/rex-was-called" ]] || fail "14: rex was asked although no lead marker exists"

  echo "== 14. an unlistable lead marker directory is warned about and resolved anyway =="
  write_record "$TMP/locked" yes
  chmod 000 "$TMP/locked/leads" || die "cannot lock the marker directory"
  : > "$log" || die "cannot reset the gate log"
  run_hook "$ready" "$TMP/locked" "" "" '{"session_id": "x"}' FAKE_GATE=block REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-whoami"
  chmod 755 "$TMP/locked/leads" || die "cannot unlock the marker directory"
  expect_block "14 unlistable" 'gate says open'
  [[ "$ERR" == *'could not list'* ]] || fail "14: expected the listing warning (err=$ERR)"

  echo "== 11. nothing written into the plugin or the cache =="
  if [[ "$(tree_state "$plugin")" == "$plugin_before" && "$(tree_state "$ready")" == "$cache_before" && ! -s "$TOOLS/cargo.log" ]]; then
    pass; else fail "11: the plugin tree, the cache or cargo was touched"; fi

  echo "test-summary: passed=$PASS failed=$FAIL token=$SUMMARY_TOKEN"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
