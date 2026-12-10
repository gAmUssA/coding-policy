#!/usr/bin/env bash
# Outcome-based tests for skills/rex-teamlead/rex-team.sh.
#
# The launcher is copied into a temp skill dir per run beside a fake
# `build-rexlead.sh`, which answers as the real bootstrap does (one JSON
# object per line) and names a fake `rexlead` that records what it was
# handed. The assertions cover the launcher alone: bootstrap handling,
# argument forwarding, exit and envelope passthrough. The bootstrap is
# tests/test_build_rexlead.sh; the binary is the crate's own suites.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Forwarding      -> every argument reaches the binary verbatim.
#   2. Exit passthrough-> the binary's usage-error envelope and exit 2 reach
#                         the caller; a warning line before it does not.
#   3. Missing bootstrap -> exit 1 naming the reinstall command; nothing runs.
#   4. Bootstrap envelope -> its setup_error passes through, exit 1, and the
#                         binary never runs.
#   5. Bootstrap failure without an envelope -> one setup_error naming the
#                         bootstrap; its text, a token included, is dropped.
#   6. Bootstrap warning -> a first-use cleanup_failed line precedes a
#                         successful answer on stderr; stdout is the answer.
#   7. Binary failure without an envelope -> one setup_error, exit 1, no
#                         stdout; the binary's text, a token included, is dropped.
#   8. Clean success   -> stdout byte for byte; a binary warning on stderr
#                         is not forwarded.
#   9. Setup envelope  -> a path holding a double quote, a tab or a newline
#                         still yields one valid JSON envelope.
#  10. Unusable path   -> a bootstrap answer whose path holds a quote is a
#                         setup_error, never run.
#  11. REX_SESSION unset, REX_BLOCK set -> the binary sees the session `rex whoami --json` names;
#                         a Rex that names none still runs the binary, with one warning.
#
# Run: bash skills/rex-teamlead/tests/test_rex_team_launcher.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN
# A Rex terminal exports these; every case that needs one sets it explicitly.
unset REX_BLOCK REX_SESSION REX_TEAM_ROLE REX_TEAM_TASK

die() { echo "fatal: $*" >&2; exit 2; }

cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }

pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# A fake bootstrap: $FAKE_BOOT selects ok, warn, fail, garbage or quoted; it names <binary>.
mk_fake_boot() { # <path> <binary>
  cat > "$1" <<FAKE || die "could not write the fake bootstrap at $1"
#!/usr/bin/env bash
case "\${FAKE_BOOT:-ok}" in
  ok) printf '{"binary":"%s","stop":"%s-stop","built":false}\n' "$2" "$2" ;;
  warn)
    printf '{"warning":{"code":"cleanup_failed","message":"remove /c/.stage.x by hand"}}\n' >&2
    printf '{"binary":"%s","stop":"%s-stop","built":true}\n' "$2" "$2" ;;
  fail) printf '{"error":{"code":"setup_error","message":"cargo not found on PATH"}}\n' >&2; exit 1 ;;
  garbage) printf 'bash: line 9: ghp_CCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCCC: unbound variable\n' >&2; exit 1 ;;
  quoted) printf '{"binary":"/x/\\\\"q/rexlead","stop":"/x/\\\\"q/rexlead-stop","built":false}\n' ;;
esac
FAKE
  chmod +x "$1" || die "could not chmod the fake bootstrap at $1"
}

# A fake rexlead: records argv one per line into $FAKE_LOG, writes $FAKE_STDERR, exits $FAKE_RC.
mk_fake_binary() { # <path>
  cat > "$1" <<'FAKE' || die "could not write the fake binary at $1"
#!/usr/bin/env bash
printf '%s\n' "$@" > "$FAKE_LOG"
printf 'REX_SESSION=%s\n' "${REX_SESSION-unset}" > "$FAKE_LOG.env"
printf '{"ok": true}\n'
if [[ -n "${FAKE_STDERR:-}" ]]; then printf '%s\n' "$FAKE_STDERR" >&2; fi
exit "${FAKE_RC:-0}"
FAKE
  chmod +x "$1" || die "could not chmod the fake binary at $1"
}

mk_skill() { # <dir> <launcher> <binary>
  mkdir -p "$1" || die "could not create $1"
  cp "$2" "$1/rex-team.sh" || die "could not copy the launcher into $1"
  mk_fake_boot "$1/build-rexlead.sh" "$3"
}

main() {
  local script
  script="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/rex-team.sh"
  [[ -f "$script" && -r "$script" ]] || die "rex-team.sh not found/readable at $script"
  command -v jq >/dev/null 2>&1 || die "jq is required — install it ('brew install jq' or 'apt install jq')"

  TMP="$(mktemp -d -t rex-team-launcher-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT

  local skill="$TMP/skill" binary="$TMP/bin/rexlead"
  mkdir -p "$TMP/bin" || die "could not create $TMP/bin"
  mk_fake_binary "$binary"
  mk_skill "$skill" "$script" "$binary"
  export FAKE_LOG="$TMP/argv"

  FAIL=0; PASS=0
  local out rc

  # 1. Arguments reach the binary unchanged.
  out="$(bash "$skill/rex-team.sh" status --task "two words" --flag 2>&1)"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(cat "$FAKE_LOG")" == $'status\n--task\ntwo words\n--flag' ]]; then
    pass; else fail "forwarding: expected the argv verbatim, got rc=$rc out=$out argv=$(cat "$FAKE_LOG")"; fi

  # 2. The binary's own envelope and exit status reach the caller, a warning before it does not.
  out="$(env FAKE_RC=2 FAKE_STDERR='a warning line
{"error":{"code":"usage_error","message":"--task is required"}}' bash "$skill/rex-team.sh" status 2>&1 >/dev/null)"; rc=$?
  if [[ $rc -eq 2 && "$out" == '{"error":{"code":"usage_error","message":"--task is required"}}' ]]; then
    pass; else fail "passthrough: expected only the usage_error envelope with exit 2, got rc=$rc out=$out"; fi

  # 3. A missing bootstrap names the reinstall command and never runs anything.
  local bare="$TMP/bare"
  mkdir -p "$bare" || die "could not create $bare"
  cp "$script" "$bare/rex-team.sh" || die "could not copy the launcher into $bare"
  rm -f "$FAKE_LOG" || die "could not reset the argv log"
  out="$(bash "$bare/rex-team.sh" status 2>&1)"; rc=$?
  if [[ $rc -eq 1 && ! -e "$FAKE_LOG" ]] && printf '%s' "$out" | jq -e '.error.code == "setup_error" and (.error.message | contains("tessl install gamussa/coding-policy"))' >/dev/null; then
    pass; else fail "missing bootstrap: expected exit 1 with the reinstall hint, got rc=$rc out=$out"; fi

  # 4. The bootstrap's envelope passes through and the binary never runs.
  out="$(env FAKE_BOOT=fail bash "$skill/rex-team.sh" status 2>"$TMP/err4")"; rc=$?
  if [[ $rc -eq 1 && -z "$out" && ! -e "$FAKE_LOG" && "$(cat "$TMP/err4")" == '{"error":{"code":"setup_error","message":"cargo not found on PATH"}}' ]]; then
    pass; else fail "bootstrap envelope: expected its envelope only, got rc=$rc out=$out err=$(cat "$TMP/err4")"; fi

  # 5. A bootstrap that fails without an envelope becomes one token-free setup_error.
  out="$(env FAKE_BOOT=garbage bash "$skill/rex-team.sh" status 2>"$TMP/err5")"; rc=$?
  if [[ $rc -eq 1 && -z "$out" && ! -e "$FAKE_LOG" && "$(wc -l < "$TMP/err5" | tr -d ' ')" == 1 ]] && ! grep -q ghp_ "$TMP/err5" \
    && jq -e '.error.code == "setup_error" and (.error.message | contains("build-rexlead.sh failed (exit 1)"))' "$TMP/err5" >/dev/null; then
    pass; else fail "bootstrap failure: expected one token-free setup_error, got rc=$rc out=$out err=$(cat "$TMP/err5")"; fi

  # 6. A first-use cleanup warning is forwarded before a successful answer.
  out="$(env FAKE_BOOT=warn bash "$skill/rex-team.sh" status 2>"$TMP/err6")"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(wc -l < "$TMP/err6" | tr -d ' ')" == 1 ]] \
    && jq -e '.warning.code == "cleanup_failed"' "$TMP/err6" >/dev/null; then
    pass; else fail "bootstrap warning: expected the answer and one cleanup_failed line, got rc=$rc out=$out err=$(cat "$TMP/err6")"; fi

  # 7. A binary that fails without an envelope becomes one token-free setup_error.
  out="$(env FAKE_RC=101 FAKE_STDERR='thread main panicked at ghp_DDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDDD' bash "$skill/rex-team.sh" status 2>"$TMP/err7")"; rc=$?
  if [[ $rc -eq 1 && "$(wc -l < "$TMP/err7" | tr -d ' ')" == 1 ]] && ! grep -q ghp_ "$TMP/err7" \
    && jq -e '.error.code == "setup_error" and (.error.message | contains("exited 101"))' "$TMP/err7" >/dev/null; then
    pass; else fail "binary failure: expected one token-free setup_error, got rc=$rc out=$out err=$(cat "$TMP/err7")"; fi

  # 8. Success: stdout intact, stderr empty even when the binary warned.
  out="$(env FAKE_STDERR='warning: ghp_EEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEEE' bash "$skill/rex-team.sh" ledger --task t 2>"$TMP/err8")"; rc=$?
  if [[ $rc -eq 0 && ! -s "$TMP/err8" && "$out" == '{"ok": true}' ]]; then
    pass; else fail "clean success: expected stdout passthrough and empty stderr, got rc=$rc out=$out err=$(cat "$TMP/err8")"; fi

  # 9. Launcher failures in odd paths are one valid JSON envelope each.
  local odd bad=0
  for odd in "$TMP/sk\"ill" "$TMP/sk"$'\t'"i"$'\n'"ll"; do
    mkdir -p "$odd" || die "could not create an odd skill dir"
    cp "$script" "$odd/rex-team.sh" || die "could not copy the launcher into an odd dir"
    out="$(bash "$odd/rex-team.sh" status 2>&1 >/dev/null)"; rc=$?
    { [[ $rc -eq 1 ]] && printf '%s' "$out" | jq -e --arg dir "$odd" '.error.code == "setup_error" and (.error.message | contains($dir))' >/dev/null; } || bad=1
  done
  if (( bad == 0 )); then pass; else fail "setup envelope: expected one valid setup_error per odd path, last rc=$rc out=$out"; fi

  # 10. A path the launcher cannot carry is refused, never run.
  rm -f "$FAKE_LOG" || die "could not reset the argv log"
  out="$(env FAKE_BOOT=quoted bash "$skill/rex-team.sh" status 2>&1)"; rc=$?
  if [[ $rc -eq 1 && ! -e "$FAKE_LOG" ]] && printf '%s' "$out" | jq -e '.error.code == "setup_error" and (.error.message | contains("no usable binary path"))' >/dev/null; then
    pass; else fail "unusable path: expected a setup_error and nothing run, got rc=$rc out=$out"; fi

  # 11. A resumed Rex terminal with no REX_SESSION: the launcher resolves it for the binary.
  local repo lay="$TMP/lay"
  repo="$(cd "$(dirname "$script")/../.." && pwd)"
  mkdir -p "$lay/skills/rex-teamlead" "$lay/hooks" || die "could not create the plugin layout"
  cp "$script" "$repo/skills/rex-teamlead/rex-session.sh" "$lay/skills/rex-teamlead/" || die "could not copy the launcher scripts"
  cp "$repo/hooks/bounded-run.sh" "$lay/hooks/" || die "could not copy bounded-run.sh"
  mk_fake_boot "$lay/skills/rex-teamlead/build-rexlead.sh" "$binary"
  cat > "$TMP/rex-whoami" <<'FAKE' || die "could not write the fake rex"
#!/usr/bin/env bash
set -euo pipefail
printf '{"session_id": "session:01resolved"}\n'
FAKE
  chmod +x "$TMP/rex-whoami" || die "could not chmod the fake rex"
  rm -f "$FAKE_LOG.env" || die "could not reset the env log"
  out="$(env -u REX_SESSION REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-whoami" bash "$lay/skills/rex-teamlead/rex-team.sh" status 2>"$TMP/err11")"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(cat "$FAKE_LOG.env")" == "REX_SESSION=session:01resolved" && ! -s "$TMP/err11" ]]; then
    pass; else fail "resolved session: expected the binary to see session:01resolved (rc=$rc env=$(cat "$FAKE_LOG.env") err=$(cat "$TMP/err11"))"; fi
  cat > "$TMP/rex-silent" <<'FAKE' || die "could not write the silent fake rex"
#!/usr/bin/env bash
set -euo pipefail
printf '{}\n'
FAKE
  chmod +x "$TMP/rex-silent" || die "could not chmod the silent fake rex"
  out="$(env -u REX_SESSION REX_BLOCK=block:b1 REX_TEAM_REX_BIN="$TMP/rex-silent" bash "$lay/skills/rex-teamlead/rex-team.sh" status 2>"$TMP/err11b")"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(cat "$FAKE_LOG.env")" == "REX_SESSION=unset" ]] \
    && jq -e '.warning.code == "lead_session_unknown"' "$TMP/err11b" >/dev/null; then
    pass; else fail "unresolved session: expected the binary to run with one lead_session_unknown warning (rc=$rc env=$(cat "$FAKE_LOG.env") err=$(cat "$TMP/err11b"))"; fi

  # A worker marked by REX_TEAM_TASK alone never resolves a lead session and gets no warning.
  out="$(env -u REX_SESSION REX_BLOCK=block:b1 REX_TEAM_TASK=t1 REX_TEAM_REX_BIN="$TMP/rex-whoami" bash "$lay/skills/rex-teamlead/rex-team.sh" status 2>"$TMP/err11c")"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(cat "$FAKE_LOG.env")" == "REX_SESSION=unset" && ! -s "$TMP/err11c" ]]; then
    pass; else fail "task-only worker: expected no resolution and no warning (rc=$rc env=$(cat "$FAKE_LOG.env") err=$(cat "$TMP/err11c"))"; fi

  out="$(env -u REX_SESSION REX_BLOCK=block:b1 REX_TEAM_TASK= REX_TEAM_REX_BIN="$TMP/rex-whoami" bash "$lay/skills/rex-teamlead/rex-team.sh" status 2>"$TMP/err11d")"; rc=$?
  if [[ $rc -eq 0 && "$out" == '{"ok": true}' && "$(cat "$FAKE_LOG.env")" == "REX_SESSION=unset" && ! -s "$TMP/err11d" ]]; then
    pass; else fail "empty REX_TEAM_TASK worker: expected no resolution and no warning (rc=$rc env=$(cat "$FAKE_LOG.env") err=$(cat "$TMP/err11d"))"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
