#!/usr/bin/env bash
# hooks/rex-team-status.sh in a copied plugin whose locator and rexlead are
# fakes at the process boundary, so every case runs on every host. The real
# locator and binary, the roster and its warnings run end to end in
# skills/rex-teamlead/rexlead/tests/status_reader.rs (macOS cargo job).
#
# Covers: the eligibility guards never reach the locator; a located rexlead
# runs with only --session-start-status and its stdout and stderr pass
# through; a failed rexlead's partial stdout is dropped; with no usable
# rexlead the records directory decides between silence and one unknown
# status; the hook always exits 0.
set -uo pipefail

# Body is unindented: its heredocs cannot be.
main() {
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "setup: cannot resolve the repo root — run the suite from a checkout" >&2; exit 1; }
TMP="$(mktemp -d)" || exit 1
cleanup() {
  chmod -R u+rwx "$TMP" || echo "warn: could not make $TMP writable" >&2
  rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  return 0
}
trap cleanup EXIT
FAILED=0
PASSED=0

check() { # <name> <expected> <actual>
  if [[ "$2" == "$3" ]]; then
    PASSED=$((PASSED + 1))
  else
    FAILED=$((FAILED + 1))
    printf 'FAIL %s\n  expected: %s\n  actual:   %s\n' "$1" "$2" "$3" >&2
  fi
}

check_run() { # <name> <expected> <runner> <args...>: the hook exits 0 and prints the expected status
  local name="$1" expected="$2" got rc
  shift 2
  got="$("$@")"
  rc=$?
  check "$name exits 0" 0 "$rc"
  check "$name" "$expected" "$got"
}

die() { echo "setup: $1" >&2; exit 1; }

PLUGIN="$TMP/plugin dir"
FAKE="$TMP/fake"
BIN="$TMP/bin dir"
mkdir -p "$PLUGIN/hooks" "$PLUGIN/skills/rex-teamlead" "$FAKE" "$BIN" || die "cannot create the fixture tree"
cp "$ROOT/hooks/rex-team-status.sh" "$PLUGIN/hooks/" || die "cannot copy the hook"

# The locator: logs its argv; answers JSON on stdout and $FAKE/located's text on
# descriptor 3 when present (failing if descriptor 3 is closed), else not_built.
cat > "$PLUGIN/skills/rex-teamlead/build-rexlead.sh" <<'LOCATE' || die "cannot write the fake locator"
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$FAKE/locate.log"
if [[ -f "$FAKE/located" ]]; then
  cat "$FAKE/located" >&3 || exit 9
  echo '{"binary":"not this one","stop":"x","built":false}'
  exit 0
fi
echo '{"error":{"code":"not_built","message":"fake"}}' >&2
exit 1
LOCATE

# rexlead: logs its argv and its stdin; prints $FAKE/out, warns on stderr, exits $FAKE/rc (default 0).
cat > "$BIN/rexlead" <<'REXLEAD' || die "cannot write the fake rexlead"
#!/usr/bin/env bash
set -euo pipefail
printf '%s|stdin=%s\n' "$*" "$(cat)" >> "$FAKE/rexlead.log"
[[ ! -f "$FAKE/out" ]] || cat "$FAKE/out"
echo 'rex-team-status: a reader warning' >&2
if [[ -f "$FAKE/rc" ]]; then exit "$(cat "$FAKE/rc")"; fi
exit 0
REXLEAD
chmod +x "$BIN/rexlead" "$PLUGIN/skills/rex-teamlead/build-rexlead.sh" || die "cannot chmod the fakes"

reset() { rm -f "$FAKE/locate.log" "$FAKE/rexlead.log" "$FAKE/located" "$FAKE/out" "$FAKE/rc" || die "cannot clear the fake locator controls in $FAKE"; }
located() { printf '%s\n' "$1" > "$FAKE/located" || die "cannot write $FAKE/located"; }

RECORDS="$TMP/records"
mkdir -p "$TMP/secret/records" || die "cannot create the blocked records directory"
echo '{}' > "$TMP/secret/records/alpha.json" || die "cannot write a blocked record"
mkdir -p "$RECORDS" "$TMP/empty" "$TMP/dotted" "$TMP/other" "$TMP/locked" "$TMP/home/.rex-team" || die "cannot create the records directories"
echo '{}' > "$RECORDS/alpha.json" || die "cannot write a record"
echo '{}' > "$TMP/dotted/.hidden.json" || die "cannot write a dotted record"
echo 'notes' > "$TMP/other/readme.txt" || die "cannot write a non-record"
echo '{}' > "$TMP/locked/alpha.json" || die "cannot write a locked record"
echo '{}' > "$TMP/home/.rex-team/beta.json" || die "cannot write a default-home record"
echo 'not a directory' > "$TMP/file-home" || die "cannot write a file home"

ERR="$TMP/err"
run() { # <team home> [VAR=value ...]
  local home="$1"
  shift
  env -u REX_SESSION -u REX_TEAM_TASK -u REX_TEAM_ROLE -u SESSION_START_CHILD_DEADLINE_SEC \
    REX_BLOCK=block:me REX_TEAM_HOME="$home" HOME="$TMP/home" FAKE="$FAKE" "$@" \
    bash "$PLUGIN/hooks/rex-team-status.sh" 2>"$ERR" <<< '{"hook_event_name":"SessionStart"}'
}
lines() { # <file>: its line count, 0 when absent
  if [[ -f "$1" ]]; then wc -l < "$1" | tr -d ' '; else echo 0; fi
}

PREFIX='{"additionalContext": "Session-start status — rex team: state unknown, '
COLD="${PREFIX}no usable rexlead for this plugin version — run any \`rex-team.sh\` command once to build it, then start a new session\"}"

# Eligibility: outside Rex and in a worker's terminal, nothing runs, not even the locator.
reset
located "$BIN/rexlead"
check_run "outside Rex" "" run "$RECORDS" REX_BLOCK=
check_run "worker by task" "" run "$RECORDS" REX_TEAM_TASK=alpha
check_run "worker by role" "" run "$RECORDS" REX_TEAM_ROLE=dev
check "guards never locate" 0 "$(lines "$FAKE/locate.log")"

# A located rexlead: its stdout and stderr pass through, exit 0.
reset
located "$BIN/rexlead"
printf '%s' '{"additionalContext": "Session-start status — rex team: alpha/dev (claude) working"}' > "$FAKE/out"
out="$(run "$RECORDS")"; rc=$?
check "exit" 0 "$rc"
check "roster passes through" '{"additionalContext": "Session-start status — rex team: alpha/dev (claude) working"}' "$out"
check "reader warnings pass through" 'rex-team-status: a reader warning' "$(cat "$ERR")"
check "locator asked for a path" "--locate --path" "$(cat "$FAKE/locate.log")"
check "rexlead runs the private mode with no stdin" "--session-start-status|stdin=" "$(cat "$FAKE/rexlead.log")"

reset
located "$BIN/rexlead"
check_run "REX_SESSION alone is a Rex terminal" "" run "$RECORDS" REX_BLOCK= REX_SESSION=session:a
check "REX_SESSION alone runs the reader" 1 "$(lines "$FAKE/rexlead.log")"

# A failed rexlead: its partial stdout never reaches the session.
reset
located "$BIN/rexlead"
printf 'partial' > "$FAKE/out"
echo 3 > "$FAKE/rc"
out="$(run "$RECORDS")"; rc=$?
check "failed rexlead exits 0" 0 "$rc"
check "failed rexlead with records is unknown" "${PREFIX}rexlead could not read the team records (exit 3) — run \`team status --task <task>\` for each task to see why\"}" "$out"
check "failed rexlead warns" 2 "$(grep -c '^rex-team-status:' "$ERR")"
check_run "failed rexlead without records is silent" "" run "$TMP/empty"

# No usable rexlead: silent only when no record can exist.
reset
out="$(run "$RECORDS")"; rc=$?
check "cold exits 0" 0 "$rc"
check "cold with a record is unknown" "$COLD" "$out"
printf -v diagnose 'bash %q --locate' "$PLUGIN/skills/rex-teamlead/build-rexlead.sh"
check "cold names the locator, quoted" "rex-team-status: no usable rexlead is built for this plugin version — run \`${diagnose}\` to see why" "$(cat "$ERR")"
check "cold never runs a rexlead" 0 "$(lines "$FAKE/rexlead.log")"
check_run "cold, no directory" "" run "$TMP/absent"
check "cold, no directory, no warning" "" "$(cat "$ERR")"
check_run "cold, empty directory" "" run "$TMP/empty"
check_run "cold, no *.json" "" run "$TMP/other"
check_run "cold, a dotted record counts" "$COLD" run "$TMP/dotted"
check_run "cold, the default home" "$COLD" run ""
check_run "cold, a home that is a file" "$COLD" run "$TMP/file-home"
chmod 000 "$TMP/locked" || die "cannot lock $TMP/locked"
check_run "cold, an unlistable directory" "$COLD" run "$TMP/locked"
chmod 700 "$TMP/locked" || die "cannot unlock $TMP/locked"
chmod 000 "$TMP/secret" || die "cannot lock $TMP/secret"
check_run "cold, a records directory under an unsearchable parent" "$COLD" run "$TMP/secret/records"
check_run "cold, a missing directory under an unsearchable parent" "$COLD" run "$TMP/secret/missing/records"
chmod 700 "$TMP/secret" || die "cannot unlock $TMP/secret"
# A parent that can be searched but not listed cannot prove the next component absent.
mkdir -p "$TMP/xonly" || die "cannot create $TMP/xonly"
chmod 311 "$TMP/xonly" || die "cannot restrict $TMP/xonly"
check_run "cold, a missing directory under a searchable but unlistable parent" "$COLD" run "$TMP/xonly/records"
chmod 700 "$TMP/xonly" || die "cannot unlock $TMP/xonly"
# The portable form of the ACL case, with find standing in at the process boundary: a parent
# that lists the missing name proves nothing, whatever stat says about it.
mkdir -p "$TMP/fakefind" "$TMP/listed-parent" || die "cannot create the find stub directories"
printf '#!/bin/sh\necho listed\n' > "$TMP/fakefind/find" || die "cannot write the find stub"
chmod +x "$TMP/fakefind/find" || die "cannot chmod the find stub"
check_run "cold, a parent whose listing names the missing directory (find stub)" "$COLD" run "$TMP/listed-parent/records" PATH="$TMP/fakefind:$PATH"
check_run "cold, a parent whose listing does not name it (real find)" "" run "$TMP/listed-parent/records"
mkdir "$TMP/!" || die "cannot create the operator-named parent"
relative_parent() (
  cd "$TMP" || exit 1
  run "!/records"
)
check_run "cold, missing directory under a relative parent named !" "" relative_parent
# A directory the parent lists but nobody may stat (macOS deny-readattr ACL) is not absent.
OS="$(uname -s)" || die "cannot read the host OS with uname -s"
if [[ "$OS" == Darwin ]]; then
  mkdir "$TMP/acl-records" || die "cannot create $TMP/acl-records"
  echo '{}' > "$TMP/acl-records/alpha.json" || die "cannot write an ACL record"
  ME="$(id -un)" || die "cannot read the current user with id -un"
  chmod +a "$ME deny readattr" "$TMP/acl-records" || die "cannot set the readattr ACL on $TMP/acl-records"
  check_run "cold, a records directory hidden by a deny-readattr ACL" "$COLD" run "$TMP/acl-records"
  chmod -N "$TMP/acl-records" || die "cannot clear the ACL on $TMP/acl-records"
else
  echo "skipped: the deny-readattr ACL case needs macOS (uname -s is $OS)"
fi
check_run "cold, a missing directory under a missing parent" "" run "$TMP/absent/deeper/records"
check_run "cold, a missing directory under a regular file" "" run "$TMP/file-home/records"

# The cold probe reads the reader's exact directory and runs no cargo, rex or rexlead.
mkdir -p "$TMP/sentinel" "$TMP/hidden/target/records" "$TMP/records-nl"$'\n' || die "cannot create the probe fixtures"
for tool in cargo rex; do
  printf '#!/usr/bin/env bash\nset -euo pipefail\necho %s >> "%s/sentinel.log"\nexit 1\n' "$tool" "$TMP" > "$TMP/sentinel/$tool" || die "cannot write the $tool sentinel"
  chmod +x "$TMP/sentinel/$tool" || die "cannot chmod the $tool sentinel"
done
echo '{}' > "$TMP/hidden/target/records/alpha.json" || die "cannot write a record behind a symlink"
ln -s "$TMP/hidden/target" "$TMP/link" || die "cannot link the hidden target"
echo '{}' > "$TMP/records-nl"$'\n'/alpha.json || die "cannot write a record in a newline-named directory"
probe() { # <team home>: the cold hook with sentinels first on PATH
  run "$1" PATH="$TMP/sentinel:$PATH" REX_TEAM_REX_BIN="$TMP/sentinel/rex"
}
reset
chmod 000 "$TMP/hidden" || die "cannot lock $TMP/hidden"
out="$(probe "$TMP/link/records")"; rc=$?
chmod 700 "$TMP/hidden" || die "cannot unlock $TMP/hidden"
check "cold, a symlinked parent whose target cannot be stat'd exits 0" 0 "$rc"
check "cold, a symlinked parent whose target cannot be stat'd" "$COLD" "$out"
out="$(probe "$TMP/records-nl"$'\n')"; rc=$?
check "cold, a directory name ending in a newline exits 0" 0 "$rc"
check "cold, a directory name ending in a newline" "$COLD" "$out"
check_run "cold, a newline-named directory's control without the newline" "" probe "$TMP/records-nl"
check "the cold probe runs no cargo, rex or rexlead" "0 0" "$(lines "$TMP/sentinel.log") $(lines "$FAKE/rexlead.log")"

# HOME unset resolves through the OS account database, which a test cannot fake without replacing the hook's own
# account_home; Env::home_dir's tests in rexlead pin the Rust side of that resolution, so no case runs here.
ln -s "$TMP/nowhere" "$TMP/empty/dangling.json" || die "cannot link a dangling record"
check_run "cold, a dangling record counts" "$COLD" run "$TMP/empty"
rm -f "$TMP/empty/dangling.json"

# Inherited shell options change no answer: the probe lists entries with find, not a glob.
reset
printf 'shopt -s failglob\n' > "$TMP/failglob.bash" || die "cannot write the failglob BASH_ENV"
out="$(run "$RECORDS" SHELLOPTS=noglob)"; rc=$?
check "cold under inherited noglob exits 0" 0 "$rc"
check "cold under inherited noglob, a record" "$COLD" "$out"
check_run "cold under inherited noglob, empty" "" run "$TMP/empty" SHELLOPTS=noglob
out="$(run "$RECORDS" BASH_ENV="$TMP/failglob.bash")"; rc=$?
check "cold under failglob exits 0" 0 "$rc"
check "cold under failglob, a record" "$COLD" "$out"
out="$(run "$TMP/empty" BASH_ENV="$TMP/failglob.bash")"; rc=$?
check "cold under failglob, empty" "0 " "$rc $out"

# A located answer that is no usable executable is no rexlead.
for answer in "relative/rexlead" "$TMP/missing/rexlead" "$TMP/records"; do
  reset
  located "$answer"
  check_run "unusable path ${answer##*/}" "$COLD" run "$RECORDS"
done
check "an unusable path never runs" 0 "$(lines "$FAKE/rexlead.log")"

echo "test-summary: passed=$PASSED failed=$FAILED token=${SUMMARY_TOKEN}"
[[ $FAILED -eq 0 && $PASSED -gt 0 ]]
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
