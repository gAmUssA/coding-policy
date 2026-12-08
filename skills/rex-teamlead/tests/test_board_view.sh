#!/usr/bin/env bash
# Outcome-based tests for skills/rex-teamlead/board-view.sh.
#
# The script is copied into a temp skill dir beside a fake `rex-team.sh` that
# records its arguments and prints a fixed board, and a fake `less` on PATH
# records what it was handed. The real board behind the documented commands
# is tests/test_board.py `Terminal`.
#
# Every argument and environment string stays under Linux's per-string limit
# (check_exec_strings); larger fixtures travel as file paths.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Clamping        -> below, inside and above 40..500, leading zeros of
#                         any length, and a width too long for shell arithmetic.
#   2. Width source    -> the argument wins, then COLUMNS, then 80.
#   3. Usage errors    -> a non-numeric width, an unknown mode or a wrong
#                         argument count exits 2 and never runs the board.
#   4. Live mode       -> prints the markdown only; the project passes verbatim.
#   5. Live failure    -> the board's envelope reaches stderr unchanged, exit
#                         1, nothing on stdout.
#   6. Page mode       -> `less` receives the whole markdown.
#   7. Early quit      -> quitting less before it reads a page larger than a
#                         pipe buffer, served from a file, exits 0, not 141.
#   8. Pager env       -> less sees LESSSECURE=1, LESSHISTFILE=-, no lesskey
#                         file and no preprocessor, even when the caller set
#                         each otherwise. tests/test_board.py drives a real less.
#   9. Page failure    -> a failed board or a board without markdown opens no
#                         pager, prints nothing on stdout and exits 1.
#  10. Prerequisites   -> a missing `jq`, or `less` in page mode, exits 1
#                         naming it before the board runs.
#  11. No writes       -> the working directory and skill dir are unchanged.
#
# Run: bash skills/rex-teamlead/tests/test_board_view.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $*" >&2; exit 2; }

cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }

pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

MARKDOWN=$'BOARD fake\n\nDEVELOP (1)\n  [*] t'

# A fake rex-team.sh: one argument per line into $FAKE_LOG, then the file named by
# $FAKE_BOARD_FILE or else $FAKE_BOARD_JSON on stdout, or a project_unresolved
# envelope with exit 1 when $FAKE_BOARD_FAIL is set.
mk_fake_board() { # <path>
  cat > "$1" <<'FAKE' || die "could not write the fake board at $1"
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$@" > "$FAKE_LOG"
if [[ -n "${FAKE_BOARD_FAIL:-}" ]]; then
  printf '{"error":{"code":"project_unresolved","message":"no checkout"}}\n' >&2
  exit 1
fi
if [[ -n "${FAKE_BOARD_FILE:-}" ]]; then
  cat "$FAKE_BOARD_FILE"
  exit 0
fi
printf '%s\n' "$FAKE_BOARD_JSON"
FAKE
}

# A fake less: the pager variables it received into $FAKE_LESS_ENV_LOG, its stdin
# into $FAKE_LESS_LOG, then one line on stdout; with $FAKE_LESS_QUIT set it exits
# 0 at once, as an operator quitting early.
mk_fake_less() { # <path>
  cat > "$1" <<'FAKE' || die "could not write the fake less at $1"
#!/usr/bin/env bash
set -euo pipefail
for name in LESSSECURE LESSHISTFILE LESSKEYIN LESSKEY LESSKEYIN_SYSTEM LESSKEY_SYSTEM LESSOPEN LESSCLOSE LESSSECURE_ALLOW LESSKEY_CONTENT; do
  printf '%s=%s\n' "$name" "${!name-<unset>}"
done > "$FAKE_LESS_ENV_LOG"
if [[ -n "${FAKE_LESS_QUIT:-}" ]]; then exit 0; fi
cat > "$FAKE_LESS_LOG"
printf 'paged\n'
FAKE
  chmod +x "$1" || die "could not chmod the fake less at $1"
}

#: Linux MAX_ARG_STRLEN: execve refuses one argument or environment string of this many bytes or more, NUL included (E2BIG).
ARG_STRLEN_MAX=131072

# Aborts the harness when any string would exceed ARG_STRLEN_MAX on a Linux runner, whatever this host allows.
check_exec_strings() { # <string>...
  local LC_ALL=C value
  for value in "$@"; do
    if (( ${#value} + 1 > ARG_STRLEN_MAX )); then
      die "a ${#value}-byte argument or environment string exceeds Linux's ${ARG_STRLEN_MAX}-byte limit — pass it by file path"
    fi
  done
  return 0
}

# Runs the view with the fakes; sets OUT, ERR, RC and leaves the board's argv in $TMP/board.log.
view() { # [env assignments...] -- <args...>
  local assigns=()
  while [[ $# -gt 0 && "$1" != "--" ]]; do assigns+=("$1"); shift; done
  shift
  check_exec_strings "FAKE_BOARD_JSON=$JSON" ${assigns[@]+"${assigns[@]}"} "$@"
  rm -f "$TMP/board.log" "$TMP/less.log" "$TMP/less.env" || die "could not clear the fake logs"
  OUT="$(cd "$TMP/cwd" && env -u COLUMNS PATH="$TMP/bin:$PATH" FAKE_LOG="$TMP/board.log" FAKE_LESS_LOG="$TMP/less.log" FAKE_LESS_ENV_LOG="$TMP/less.env" \
    FAKE_BOARD_JSON="$JSON" ${assigns[@]+"${assigns[@]}"} /bin/bash "$TMP/skill/board-view.sh" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")" || die "could not read the captured stderr"
}

# The `--width` value the fake board received, or empty when it never ran.
width_seen() {
  [[ -f "$TMP/board.log" ]] || return 0
  sed -n '/^--width$/{n;p;}' "$TMP/board.log"
}

listing() { # <dir>
  find "$1" -print | LC_ALL=C sort
}

main() {
  local script
  script="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/board-view.sh"
  [[ -f "$script" && -r "$script" ]] || die "board-view.sh not found/readable at $script"
  command -v jq >/dev/null 2>&1 || die "jq is not on PATH — install jq 1.6 or later to run this harness"

  TMP="$(mktemp -d -t board-view-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  mkdir -p "$TMP/skill" "$TMP/bin" "$TMP/cwd" "$TMP/empty" "$TMP/jqonly" || die "could not create the fixture dirs"
  cp "$script" "$TMP/skill/board-view.sh" || die "could not copy board-view.sh into $TMP/skill"
  mk_fake_board "$TMP/skill/rex-team.sh"
  mk_fake_less "$TMP/bin/less"
  ln -s "$(command -v jq)" "$TMP/jqonly/jq" || die "could not link jq into $TMP/jqonly"
  JSON="$(jq -cn --arg md "$MARKDOWN" '{schema_version: 1, projects: [], markdown: $md}')" || die "could not build the fixture board JSON"

  FAIL=0; PASS=0
  local cols want before after big

  # 1. Clamping to the bounds of `board --width`.
  for cols in 30:40 39:40 40:40 57:57 500:500 501:500 900:500 0080:80 00080:80 00000:40 000000000000000000057:57 0000000501:500 123456789012345678901234:500; do
    view -- live /proj "${cols%%:*}"
    want="${cols##*:}"
    if [[ $RC -eq 0 && "$(width_seen)" == "$want" ]]; then
      pass; else fail "clamp ${cols%%:*}: expected --width $want and exit 0, got rc=$RC width=$(width_seen) err=$ERR"; fi
  done

  # 2. Width source: argument, then COLUMNS, then 80.
  view COLUMNS=60 -- live /proj 45
  if [[ $RC -eq 0 && "$(width_seen)" == 45 ]]; then pass; else fail "argument over COLUMNS: got rc=$RC width=$(width_seen)"; fi
  view COLUMNS=60 -- live /proj
  if [[ $RC -eq 0 && "$(width_seen)" == 60 ]]; then pass; else fail "COLUMNS fallback: got rc=$RC width=$(width_seen)"; fi
  view COLUMNS=900 -- live /proj
  if [[ $RC -eq 0 && "$(width_seen)" == 500 ]]; then pass; else fail "COLUMNS clamp: got rc=$RC width=$(width_seen)"; fi
  view -- live /proj
  if [[ $RC -eq 0 && "$(width_seen)" == 80 ]]; then pass; else fail "default 80: got rc=$RC width=$(width_seen)"; fi

  # 3. Usage errors exit 2 and never run the board.
  view -- live /proj wide
  if [[ $RC -eq 2 && -z "$OUT" && ! -f "$TMP/board.log" && "$ERR" == *"'wide' is not a whole number"* ]]; then
    pass; else fail "non-numeric width: expected exit 2 naming it, got rc=$RC err=$ERR"; fi
  view -- live /proj -5
  if [[ $RC -eq 2 && ! -f "$TMP/board.log" ]]; then pass; else fail "negative width: expected exit 2, got rc=$RC err=$ERR"; fi
  view COLUMNS=abc -- live /proj
  if [[ $RC -eq 2 && ! -f "$TMP/board.log" ]]; then pass; else fail "non-numeric COLUMNS: expected exit 2, got rc=$RC err=$ERR"; fi
  view -- show /proj 80
  if [[ $RC -eq 2 && ! -f "$TMP/board.log" && "$ERR" == *"usage: board-view.sh"* ]]; then
    pass; else fail "unknown mode: expected exit 2 with usage, got rc=$RC err=$ERR"; fi
  view -- live
  if [[ $RC -eq 2 && ! -f "$TMP/board.log" ]]; then pass; else fail "one argument: expected exit 2, got rc=$RC"; fi
  view -- live /proj 80 extra
  if [[ $RC -eq 2 && ! -f "$TMP/board.log" ]]; then pass; else fail "four arguments: expected exit 2, got rc=$RC"; fi

  # 4. Live mode prints only the markdown and passes the project verbatim.
  view -- live "/my proj/with space" 80
  if [[ $RC -eq 0 && "$OUT" == "$MARKDOWN" && -z "$ERR" ]] \
    && [[ "$(cat "$TMP/board.log")" == $'board\n--project\n/my proj/with space\n--width\n80' ]]; then
    pass; else fail "live: expected the markdown and the verbatim argv, got rc=$RC out=$OUT argv=$(cat "$TMP/board.log")"; fi

  # 5. Live failure: the board's envelope, exit 1, nothing on stdout.
  view FAKE_BOARD_FAIL=1 -- live /nowhere 80
  if [[ $RC -eq 1 && -z "$OUT" && "$ERR" == '{"error":{"code":"project_unresolved","message":"no checkout"}}' ]]; then
    pass; else fail "live failure: expected exit 1, empty stdout and the envelope alone, got rc=$RC out=$OUT err=$ERR"; fi

  # 6. Page mode hands the whole markdown to less.
  view -- page /proj 900
  if [[ $RC -eq 0 && "$OUT" == paged && "$(width_seen)" == 500 && "$(cat "$TMP/less.log")" == "$MARKDOWN" ]]; then
    pass; else fail "page: expected less to receive the markdown, got rc=$RC out=$OUT err=$ERR"; fi

  # 7. Quitting less early keeps its own exit status.
  jq -cn '{markdown: ([range(4000)] | map("row \(.) " + ("x" * 60)) | join("\n"))}' > "$TMP/big.json" || die "could not write the large board JSON"
  big="$(wc -c < "$TMP/big.json" | tr -d ' ')" || die "could not measure $TMP/big.json"
  (( big > 65536 )) || die "the large board is ${big} bytes, not larger than a 64 KiB pipe buffer"
  view FAKE_LESS_QUIT=1 FAKE_BOARD_FILE="$TMP/big.json" -- page /proj 80
  if [[ $RC -eq 0 && -z "$OUT" && -z "$ERR" ]]; then
    pass; else fail "early quit: expected exit 0 from less quitting before it read ${big} bytes, got rc=$RC err=$ERR"; fi

  # 8. less runs with every writing feature off, whatever the caller's pager variables say.
  view LESSSECURE=0 LESSHISTFILE="$TMP/hist" LESSOPEN="|$TMP/pre %s" LESSCLOSE="$TMP/post" LESSSECURE_ALLOW=history,logfile \
    LESSKEY_CONTENT="#env"$'\n'"LESSHISTFILE=$TMP/hist" LESSKEYIN="$TMP/lesskey" LESSKEY="$TMP/lesskey.bin" -- page /proj 80
  if [[ $RC -eq 0 && "$(cat "$TMP/less.env")" == $'LESSSECURE=1\nLESSHISTFILE=-\nLESSKEYIN=/dev/null\nLESSKEY=/dev/null\nLESSKEYIN_SYSTEM=/dev/null\nLESSKEY_SYSTEM=/dev/null\nLESSOPEN=<unset>\nLESSCLOSE=<unset>\nLESSSECURE_ALLOW=<unset>\nLESSKEY_CONTENT=<unset>' ]]; then
    pass; else fail "pager environment: expected secure mode, no history, no lesskey and no preprocessor, got rc=$RC env=$(cat "$TMP/less.env")"; fi

  # 9. Page failure opens no pager.
  view FAKE_BOARD_FAIL=1 -- page /nowhere 80
  if [[ $RC -eq 1 && -z "$OUT" && ! -f "$TMP/less.log" && "$ERR" == *project_unresolved* ]]; then
    pass; else fail "page failure: expected exit 1 and no pager, got rc=$RC out=$OUT less=$([[ -f "$TMP/less.log" ]] && echo ran)"; fi
  view FAKE_BOARD_JSON='{"schema_version":1,"projects":[]}' -- page /proj 80
  if [[ $RC -eq 1 && -z "$OUT" && ! -f "$TMP/less.log" && "$ERR" == *"no markdown string"* ]]; then
    pass; else fail "no markdown: expected exit 1, no pager and a diagnostic, got rc=$RC out=$OUT err=$ERR"; fi
  view FAKE_BOARD_JSON='{"markdown":null}' -- live /proj 80
  if [[ $RC -eq 1 && -z "$OUT" && "$ERR" == *"no markdown string"* ]]; then
    pass; else fail "null markdown: expected exit 1 and a diagnostic, got rc=$RC out=$OUT err=$ERR"; fi

  # 10. Missing prerequisites are named before the board runs.
  view PATH="$TMP/empty" -- live /proj 80
  if [[ $RC -eq 1 && ! -f "$TMP/board.log" && "$ERR" == *"jq is not on PATH"* ]]; then
    pass; else fail "missing jq: expected exit 1 naming jq, got rc=$RC err=$ERR"; fi
  view PATH="$TMP/jqonly" -- page /proj 80
  if [[ $RC -eq 1 && ! -f "$TMP/board.log" && "$ERR" == *"less is not on PATH"* ]]; then
    pass; else fail "missing less: expected exit 1 naming less, got rc=$RC err=$ERR"; fi

  # 11. The view writes nothing.
  before="$(listing "$TMP/cwd"; listing "$TMP/skill")" || die "could not list the fixture dirs"
  view -- live /proj 80
  view -- page /proj 80
  after="$(listing "$TMP/cwd"; listing "$TMP/skill")" || die "could not list the fixture dirs"
  if [[ "$before" == "$after" ]]; then pass; else fail "writes: the working directory or skill dir changed"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
