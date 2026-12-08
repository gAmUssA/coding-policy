#!/usr/bin/env bash
# Outcome-based tests for run-cargo-tests.sh, the zero-test guard for Cargo
# packages.
#
# A stub cargo (CARGO_BIN) prints $FAKE_CARGO_OUT and exits $FAKE_CARGO_RC,
# logging its argv and working directory. Where `uname -s` is Darwin, the
# real crate also runs through the real cargo, once as written and once with
# every test marked #[ignore].
#
# Covers:
#   1. tests ran           -> exit 0, ok true, passed sums every binary
#   2. zero tests ran      -> exit 1, ok false, the reason on stderr
#   3. cargo failed        -> exit 1
#   4. cargo's directory   -> runs from the manifest's directory, --locked
#   5. usage               -> no argument, a missing manifest, no cargo: exit 2
#   6. no temp file        -> a failing mktemp is exit 2 naming TMPDIR, no verdict
#   7. unresolvable dir    -> a dirname that fails, or names a missing
#                             directory, is exit 2 with cargo not run
#   8. cleanup failure     -> a temp file rm cannot remove keeps the verdict
#                             and exit, adds one warning naming the file
#   9. real crate (macOS)  -> passes as written, fails all-ignored
#
# Run: bash scripts/tests/test_run_cargo_tests.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

if ! SCRIPTS="$(dirname "${BASH_SOURCE[0]}")" || ! SCRIPTS="$(cd "$SCRIPTS/.." && pwd)"; then
  echo "fatal: cannot resolve the scripts directory from ${BASH_SOURCE[0]}" >&2; exit 2
fi
SCRIPT="$SCRIPTS/run-cargo-tests.sh"
ROOT="${SCRIPTS%/*}"
[[ -f "$SCRIPT" ]] || { echo "fatal: run-cargo-tests.sh not found at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }

# Runs the guard; sets OUT, ERR, RC.
guard() { # [env assignments...] -- <args...>
  local -a envs=()
  while [[ $# -gt 0 && "$1" != -- ]]; do envs+=("$1"); shift; done
  shift
  OUT="$(env "${envs[@]}" bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  TMP="$(mktemp -d)" || die "mktemp failed"
  trap cleanup EXIT
  local stub="$TMP/cargo" crate="$TMP/crate" log="$TMP/log"
  mkdir -p "$crate" || die "could not create $crate"
  printf '[package]\nname = "x"\n' > "$crate/Cargo.toml" || die "could not write the manifest"
  cat > "$stub" <<'STUB' || die "could not write the stub cargo"
#!/usr/bin/env bash
printf '%s|%s\n' "$PWD" "$*" >> "$FAKE_CARGO_LOG"
printf '%b' "$FAKE_CARGO_OUT"
exit "$FAKE_CARGO_RC"
STUB
  chmod +x "$stub" || die "could not chmod the stub cargo"
  local ran='test result: ok. 14 passed; 0 failed\ntest result: ok. 0 passed; 0 failed\ntest result: ok. 6 passed; 0 failed\n'
  local ignored='test result: ok. 0 passed; 0 failed; 14 ignored\ntest result: ok. 0 passed; 0 failed; 6 ignored\n'

  guard CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ran" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
  if [[ $RC -eq 0 ]] && jq -e '.ok == true and .passed == 20' <<<"$OUT" >/dev/null; then
    pass; else fail "tests ran: expected exit 0 and passed 20, got rc=$RC out=$OUT"; fi

  guard CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ignored" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
  if [[ $RC -eq 1 && "$ERR" == *"ran zero tests"* ]] && jq -e '.ok == false and .passed == 0' <<<"$OUT" >/dev/null; then
    pass; else fail "zero tests: expected exit 1, got rc=$RC out=$OUT err=$ERR"; fi

  guard CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ran" FAKE_CARGO_RC=101 -- "$crate/Cargo.toml"
  if [[ $RC -eq 1 ]] && jq -e '.ok == false' <<<"$OUT" >/dev/null; then
    pass; else fail "cargo failed: expected exit 1, got rc=$RC out=$OUT"; fi

  if [[ "$(tail -n 1 "$log")" == "$(cd "$crate" && pwd)|test --locked --manifest-path $(cd "$crate" && pwd)/Cargo.toml" ]]; then
    pass; else fail "cargo's directory: expected the manifest's directory and --locked, got $(tail -n 1 "$log")"; fi

  local bad=0
  guard CARGO_BIN="$stub" --; [[ $RC -eq 2 ]] || bad=1
  guard CARGO_BIN="$stub" -- "$TMP/none/Cargo.toml"; [[ $RC -eq 2 ]] || bad=1
  guard CARGO_BIN="$TMP/absent-cargo" -- "$crate/Cargo.toml"; [[ $RC -eq 2 && "$ERR" == *"never a skip"* ]] || bad=1
  if (( bad == 0 )); then pass; else fail "usage: expected exit 2 for no argument, a missing manifest and no cargo"; fi

  # Fakes first on PATH, for the guard's process only: a mktemp that fails,
  # and an rm that refuses every path.
  local nomk="$TMP/nomktemp" norm="$TMP/norm"
  mkdir -p "$nomk" "$norm" || die "could not create the fake tool directories"
  printf '#!/bin/sh\nexit 1\n' > "$nomk/mktemp" || die "could not write the failing mktemp"
  printf '#!/bin/sh\nexit 1\n' > "$norm/rm" || die "could not write the failing rm"
  chmod +x "$nomk/mktemp" "$norm/rm" || die "could not chmod the fake tools"
  : > "$log" || die "could not reset $log"
  guard PATH="$nomk:$PATH" CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ran" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
  if [[ $RC -eq 2 && -z "$OUT" && ! -s "$log" && "$ERR" == *"cannot create a temp file"*TMPDIR* ]]; then
    pass; else fail "no temp file: expected exit 2, no verdict and cargo not run, got rc=$RC out=$OUT err=$ERR"; fi

  # A dirname that fails, and one that names a directory that does not exist.
  local nodir="$TMP/nodirname" baddir="$TMP/baddirname" fake
  mkdir -p "$nodir" "$baddir" || die "could not create the fake dirname directories"
  printf '#!/bin/sh\nexit 1\n' > "$nodir/dirname" || die "could not write the failing dirname"
  printf '#!/bin/sh\necho %s\n' "$TMP/nowhere" > "$baddir/dirname" || die "could not write the misleading dirname"
  chmod +x "$nodir/dirname" "$baddir/dirname" || die "could not chmod the fake dirnames"
  bad=0
  for fake in "$nodir" "$baddir"; do
    : > "$log" || die "could not reset $log"
    guard PATH="$fake:$PATH" CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ran" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
    [[ $RC -eq 2 && -z "$OUT" && ! -s "$log" && "$ERR" == "run-cargo-tests: cannot resolve the directory of $crate/Cargo.toml"* ]] \
      || { bad=1; echo "  ${fake##*/}: rc=$RC out=$OUT err=$ERR" >&2; }
  done
  if (( bad == 0 )); then pass; else fail "unresolvable dir: expected exit 2, no verdict and cargo not run"; fi

  local kept
  guard PATH="$norm:$PATH" CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ran" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
  kept="$(printf '%s\n' "$ERR" | sed -n 's/^run-cargo-tests: warning: could not remove the temp file \(.*\) — remove it by hand$/\1/p')"
  if [[ $RC -eq 0 && -n "$kept" && -f "$kept" && "$(printf '%s\n' "$ERR" | grep -c warning)" == 1 ]] && jq -e '.ok == true and .passed == 20' <<<"$OUT" >/dev/null; then
    pass; else fail "cleanup failure: expected exit 0, the passing verdict and one warning naming the kept file, got rc=$RC out=$OUT err=$ERR"; fi
  if [[ -n "$kept" && -f "$kept" ]] && ! /bin/rm -f "$kept"; then
    echo "warn: could not remove $kept" >&2
  fi
  guard PATH="$norm:$PATH" CARGO_BIN="$stub" FAKE_CARGO_LOG="$log" FAKE_CARGO_OUT="$ignored" FAKE_CARGO_RC=0 -- "$crate/Cargo.toml"
  kept="$(printf '%s\n' "$ERR" | sed -n 's/^run-cargo-tests: warning: could not remove the temp file \(.*\) — remove it by hand$/\1/p')"
  if [[ $RC -eq 1 && -n "$kept" ]] && jq -e '.ok == false' <<<"$OUT" >/dev/null; then
    pass; else fail "cleanup failure on a failing run: expected exit 1 kept, got rc=$RC out=$OUT err=$ERR"; fi
  if [[ -n "$kept" && -f "$kept" ]] && ! /bin/rm -f "$kept"; then
    echo "warn: could not remove $kept" >&2
  fi

  if [[ "$(uname -s)" == Darwin ]]; then
    command -v cargo >/dev/null || { fail "cargo is required on macOS — install Rust 1.100+"; }
    local real="$TMP/real"
    mkdir -p "$real" || die "could not create $real"
    cp -R "$ROOT/skills/rex-teamlead/rexlead/Cargo.toml" "$ROOT/skills/rex-teamlead/rexlead/Cargo.lock" \
      "$ROOT/skills/rex-teamlead/rexlead/rust-toolchain.toml" \
      "$ROOT/skills/rex-teamlead/rexlead/src" "$ROOT/skills/rex-teamlead/rexlead/tests" "$real/" || die "could not copy the crate"
    # These suites read the skill and the hooks beside the crate, which the copy lacks; they run in place.
    rm "$real/tests/board_terminal.rs" "$real/tests/registered.rs" "$real/tests/status_reader.rs" \
      || die "could not drop the in-place suites from the copy"
    guard CARGO_TARGET_DIR="$TMP/target" -- "$real/Cargo.toml"
    local as_written=$RC passed_written
    if (( as_written != 0 )); then
      # Name the failing tests: cargo's own output is otherwise dropped with ERR.
      grep -E '^test .* FAILED$|panicked at' <<<"$ERR" >&2 || echo "  (no failing test named in cargo's output)" >&2
    fi
    passed_written="$(jq -r .passed <<<"$OUT")"
    local f files
    files="$(find "$real/src" "$real/tests" -name '*.rs')" || die "could not list the copied sources"
    while IFS= read -r f; do
      sed -i.orig 's/#\[test\]/#[test] #[ignore]/' "$f" || die "could not mark $f ignored"
    done <<< "$files"
    guard CARGO_TARGET_DIR="$TMP/target" -- "$real/Cargo.toml"
    if [[ $as_written -eq 0 && "$passed_written" -gt 0 && $RC -eq 1 ]] && jq -e '.passed == 0' <<<"$OUT" >/dev/null; then
      pass; else fail "real crate: expected a pass as written and a refusal all-ignored, got $as_written/$passed_written then rc=$RC out=$OUT"; fi
  else
    echo "note: skipped the real-cargo case; it runs on macOS only" >&2
  fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
