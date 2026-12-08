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
#   6. real crate (macOS)  -> passes as written, fails all-ignored
#
# Run: bash scripts/tests/test_run_cargo_tests.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/run-cargo-tests.sh"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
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

  if [[ "$(uname -s)" == Darwin ]]; then
    command -v cargo >/dev/null || { fail "cargo is required on macOS — install Rust 1.100+"; }
    local real="$TMP/real"
    mkdir -p "$real" || die "could not create $real"
    cp -R "$ROOT/skills/rex-teamlead/rexlead-rs/Cargo.toml" "$ROOT/skills/rex-teamlead/rexlead-rs/Cargo.lock" \
      "$ROOT/skills/rex-teamlead/rexlead-rs/rust-toolchain.toml" \
      "$ROOT/skills/rex-teamlead/rexlead-rs/src" "$ROOT/skills/rex-teamlead/rexlead-rs/tests" "$real/" || die "could not copy the crate"
    guard CARGO_TARGET_DIR="$TMP/target" -- "$real/Cargo.toml"
    local as_written=$RC passed_written
    passed_written="$(jq -r .passed <<<"$OUT")"
    local f
    for f in "$real"/src/*.rs "$real"/tests/*.rs; do
      sed -i.orig 's/#\[test\]/#[test] #[ignore]/' "$f" || die "could not mark $f ignored"
    done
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
