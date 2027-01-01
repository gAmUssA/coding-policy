#!/usr/bin/env bash
# Outcome-based tests for run-tests.sh — the CI test discoverer/runner.
# Asserts the contract callers depend on:
#   - exit code: 0 all-pass, 1 any-fail, 2 setup error (no suite / bad base)
#   - stdout: a single valid JSON summary
#       {"suites":N,"passed":P,"failed":F,"failures":[...]}
#   - human progress goes to stderr, never stdout (so stdout stays JSON)
# Each case builds a throwaway fixture tree and points the runner at it via
# the base-dir arg so the runner never recurses into the real repo.
#
# Run: bash scripts/tests/test_run_tests.sh
# Exit 0 on all-pass; non-zero with a per-test diagnostic on failure.

set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

RUNNER="$(cd "$(dirname "$0")/.." && pwd)/run-tests.sh"
[[ -x "$RUNNER" ]] || { echo "fatal: run-tests.sh not executable at $RUNNER" >&2; exit 2; }
command -v jq >/dev/null || { echo "fatal: jq required for these tests" >&2; exit 2; }

FAIL_COUNT=0
PASS_COUNT=0
pass() { PASS_COUNT=$((PASS_COUNT + 1)); echo "  pass: $1"; }
fail() { FAIL_COUNT=$((FAIL_COUNT + 1)); echo "  FAIL: $1" >&2; }
# A failed fixture write aborts the run: an aggregate harness never reports
# a verdict on a fixture it could not build (rules/error-handling.md).
die() { echo "fatal: $*" >&2; exit 2; }

make_base() { base="$(mktemp -d)" || die "could not create a fixture base"; }
add_suite() {
  local base="$1" name="$2" exit_code="$3"
  local dir="$base/skills/$name/tests"
  mkdir -p "$dir" || die "could not create $dir"
  # A passing harness reports its pass count (the runner's summary contract,
  # #26); a failing one exits before it gets that far.
  if [[ "$exit_code" == 0 ]]; then
    # shellcheck disable=SC2016 # expands inside the generated fixture, by design
    printf '#!/usr/bin/env bash\necho "test-summary: passed=1 failed=0 token=$TEST_SUMMARY_TOKEN"\nexit 0\n' > "$dir/test_$name.sh" || die "could not write $dir/test_$name.sh"
  else
    printf '#!/usr/bin/env bash\nexit %s\n' "$exit_code" > "$dir/test_$name.sh" || die "could not write $dir/test_$name.sh"
  fi
}

# A shell suite with an arbitrary body, for the summary-line cases.
add_sh_body() {
  local base="$1" name="$2" body="$3"
  local dir="$base/skills/$name/tests"
  mkdir -p "$dir" || die "could not create $dir"
  printf '#!/usr/bin/env bash\n%s\n' "$body" > "$dir/test_$name.sh" || die "could not write $dir/test_$name.sh"
}

# A Python suite, shaped like the real ones: self-driving via the
# entry-point guard rules/file-hygiene.md requires. Discovery matched
# `test_*.sh` only, so every Python suite in the repo was orphaned —
# present, passing when run by hand, never executed by CI.
# A Python suite exiting 0 is a real one-test unittest module, since the
# runner requires unittest's "Ran <N> tests" line; any other exit code is a
# bare sys.exit.
add_py_suite() {
  local base="$1" name="$2" exit_code="$3"
  local dir="$base/skills/$name/tests"
  mkdir -p "$dir" || die "could not create $dir"
  if [[ "$exit_code" == 0 ]]; then
    printf 'import unittest\nclass T(unittest.TestCase):\n    def test_ok(self):\n        pass\nif __name__ == "__main__":\n    unittest.main()\n' \
      > "$dir/test_$name.py" || die "could not write $dir/test_$name.py"
  else
    printf 'import sys\nif __name__ == "__main__":\n    sys.exit(%s)\n' \
      "$exit_code" > "$dir/test_$name.py"
  fi
}

# Writes a Python suite that exits 0: with no tests at all, or without
# running unittest.
add_py_vacuous_suite() {
  local base="$1" name="$2" kind="$3"
  local dir="$base/skills/$name/tests"
  mkdir -p "$dir" || die "could not create $dir"
  if [[ "$kind" == empty ]]; then
    printf 'import sys, unittest\nif __name__ == "__main__":\n    result = unittest.main(exit=False).result\n    sys.exit(0)\n' \
      > "$dir/test_$name.py" || die "could not write $dir/test_$name.py"
  else
    printf 'print("no unittest here")\n' > "$dir/test_$name.py" || die "could not write $dir/test_$name.py"
  fi
}

# Runs the runner; sets OUT (stdout), ERR (stderr), CODE (exit).
invoke() {
  local base="$1" errf; errf="$(mktemp)" || die "mktemp failed"
  OUT="$("$RUNNER" "$base" 2>"$errf")"; CODE=$?
  ERR="$(cat "$errf")"; rm -f "$errf"
}

echo "run-tests.sh tests"

# --- all suites pass -> exit 0, JSON summary ---
make_base; add_suite "$base" alpha 0; add_suite "$base" beta 0
invoke "$base"
if [[ "$CODE" == 0 ]] \
  && [[ "$(jq -r .suites <<<"$OUT")" == 2 ]] \
  && [[ "$(jq -r .passed <<<"$OUT")" == 2 ]] \
  && [[ "$(jq -r .failed <<<"$OUT")" == 0 ]] \
  && [[ "$(jq -r '.failures | length' <<<"$OUT")" == 0 ]]; then
  pass "all pass -> exit 0, passed=2 failed=0"
else
  fail "all pass: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- one suite fails -> exit 1, JSON names it in failures ---
make_base; add_suite "$base" alpha 0; add_suite "$base" doomed 1
invoke "$base"
if [[ "$CODE" == 1 ]] \
  && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && [[ "$(jq -r .passed <<<"$OUT")" == 1 ]] \
  && jq -e '.failures | any(test("test_doomed.sh$"))' <<<"$OUT" >/dev/null; then
  pass "one fail -> exit 1, failures lists the suite"
else
  fail "one fail: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- stdout is pure JSON; progress lives on stderr ---
make_base; add_suite "$base" alpha 0
invoke "$base"
if jq -e . <<<"$OUT" >/dev/null \
  && ! grep -q "▶" <<<"$OUT" \
  && grep -q "▶" <<<"$ERR"; then
  pass "stdout is JSON, progress on stderr"
else
  fail "stream split: out=$OUT err=$ERR"
fi
rm -rf "$base"

# --- path with space + newline still yields valid JSON (finding #145/#146) ---
make_base
weird="$base/skills/we ird"$'\n'"name/tests"
mkdir -p "$weird" || die "could not create $weird"
printf '#!/usr/bin/env bash\nexit 1\n' > "$weird/test_weird.sh" || die "could not write $weird/test_weird.sh"
invoke "$base"
if [[ "$CODE" == 1 ]] \
  && jq -e . <<<"$OUT" >/dev/null \
  && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && jq -e '.failures | any(test("test_weird.sh$"))' <<<"$OUT" >/dev/null; then
  pass "control-char path -> still valid JSON"
else
  fail "control-char path: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- no suites found -> exit 2, JSON error, suites=0 ---
make_base
invoke "$base"
if [[ "$CODE" == 2 ]] \
  && [[ "$(jq -r .suites <<<"$OUT")" == 0 ]] \
  && jq -e 'has("error")' <<<"$OUT" >/dev/null; then
  pass "no suites -> exit 2, JSON error"
else
  fail "no suites: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- missing base dir -> exit 2, JSON error ---
invoke "/nonexistent/path/$$"
if [[ "$CODE" == 2 ]] && jq -e 'has("error")' <<<"$OUT" >/dev/null; then
  pass "missing base dir -> exit 2, JSON error"
else
  fail "missing base: code=$CODE out=$OUT"
fi

# --- a later suite failing still fails the run (no early-exit masking) ---
make_base; add_suite "$base" aaa 0; add_suite "$base" zzz 1
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]]; then
  pass "later-suite failure not masked -> exit 1"
else
  fail "later fail: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a Python suite is discovered and run at all ---
# Pre-fix this exits 2 ("no test suites found"): the .sh-only glob matched
# nothing, so a tree of passing Python tests read as an empty tree.
make_base; add_py_suite "$base" pyalpha 0
invoke "$base"
if [[ "$CODE" == 0 ]] && [[ "$(jq -r .suites <<<"$OUT")" == 1 ]] \
  && [[ "$(jq -r .passed <<<"$OUT")" == 1 ]]; then
  pass "python-only tree -> discovered, exit 0, suites=1"
else
  fail "python discovery: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a failing Python suite reddens the run ---
# Discovery alone isn't enough: a suite that runs but whose exit code is
# dropped would count as passed and let a real regression ship green.
make_base; add_py_suite "$base" pyalpha 0; add_py_suite "$base" pydoomed 1
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && [[ "$(jq -r '.failures[0]' <<<"$OUT")" == *"test_pydoomed.py" ]]; then
  pass "failing python suite -> exit 1, named in failures"
else
  fail "python failure: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- shell and python suites are counted in one run ---
make_base; add_suite "$base" alpha 0; add_py_suite "$base" pybeta 0
invoke "$base"
if [[ "$CODE" == 0 ]] && [[ "$(jq -r .suites <<<"$OUT")" == 2 ]] \
  && [[ "$(jq -r .passed <<<"$OUT")" == 2 ]]; then
  pass "mixed sh+py tree -> both counted, suites=2"
else
  fail "mixed discovery: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a suite that exits 2 is a FAILING SUITE, not a dispatcher fault ---
# The harnesses in this repo exit 2 on a fatal precondition ("fatal: <x> not
# executable"). An earlier draft used 2 as the dispatcher's own setup-error
# code, which made those suites read as a broken runner and stopped the run
# — hiding a real red suite behind a setup error nobody could act on.
make_base; add_suite "$base" alpha 0; add_suite "$base" fatal2 2
invoke "$base"
if [[ "$CODE" == 1 ]] \
  && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && [[ "$(jq -r .suites <<<"$OUT")" == 2 ]] \
  && [[ "$(jq -r '.failures[0]' <<<"$OUT")" == *"test_fatal2.sh" ]]; then
  pass "suite exiting 2 -> counted as a failure, not a setup error"
else
  fail "suite exit 2: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a python suite exiting 2 is likewise a failure ---
make_base; add_py_suite "$base" pyfatal2 2
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]]; then
  pass "python suite exiting 2 -> counted as a failure"
else
  fail "python exit 2: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a test_* file NESTED under tests/ is NOT dispatched as a suite ---
# `find`'s `*` matches `/`, so `-path '*/tests/test_*.sh'` alone would match
# `tests/test_fixtures/helper.sh`. The parent-directory==*/tests filter drops it.
make_base; add_suite "$base" alpha 0
nested="$base/skills/alpha/tests/test_fixtures"; mkdir -p "$nested" || die "could not create $nested"
printf '#!/usr/bin/env bash\nexit 1\n' > "$nested/test_helper.sh" || die "could not write $nested/test_helper.sh"       # would fail the run if dispatched
printf 'import sys\nif __name__=="__main__": sys.exit(1)\n' > "$nested/test_helper.py" || die "could not write $nested/test_helper.py"
invoke "$base"
if [[ "$CODE" == 0 ]] && [[ "$(jq -r .suites <<<"$OUT")" == 1 ]]; then
  pass "nested test_* under tests/ -> not a suite (only the direct child counts)"
else
  fail "nested exclusion: code=$CODE out=$OUT (expected suites=1, exit 0)"
fi
rm -rf "$base"

# --- a suite exiting 125 is a FAILING SUITE, not a dispatcher fault ---
# An earlier draft used 125 as the dispatcher's private sentinel. Any
# reserved exit code is only a soft invariant: nothing stops a suite from
# returning it, and a real red suite then reports as a broken runner and
# stops the run. The fault now travels by side channel, so EVERY status a
# suite returns is its own verdict. This pins that.
make_base; add_suite "$base" alpha 0; add_suite "$base" sentinel125 125
invoke "$base"
if [[ "$CODE" == 1 ]] \
  && [[ "$(jq -r .suites <<<"$OUT")" == 2 ]] \
  && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && jq -e '.failures | any(test("test_sentinel125.sh$"))' <<<"$OUT" >/dev/null; then
  pass "suite exiting 125 -> counted as a failure, not a setup error"
else
  fail "suite exit 125: code=$CODE out=$OUT"
fi
rm -rf "$base"

# --- a missing interpreter is a SETUP error (2), not a test failure (1) ---
# Dispatching to an absent uv gives the suite exit 127. Counting that
# as a failing suite reports red tests for a runner that never ran them,
# sending whoever reads CI to debug a test that never executed.
make_base; add_py_suite "$base" pyalpha 0
errf="$(mktemp)" || die "mktemp failed"
# Override UV_BIN rather than emptying PATH — the harness needs bash, find,
# and mktemp on PATH to run at all, so nuking it tests the shebang, not the
# dispatcher.
OUT="$(UV_BIN=definitely-not-a-real-uv "$RUNNER" "$base" 2>"$errf")"; CODE=$?
ERR="$(cat "$errf")"; rm -f "$errf"
if [[ "$CODE" == 2 ]] \
  && [[ "$(jq -r .suites <<<"$OUT")" == 0 ]] \
  && [[ "$(jq -r '.error' <<<"$OUT")" == *"interpreter missing"* ]]; then
  pass "missing interpreter -> exit 2 (setup error), not exit 1"
else
  fail "missing interpreter: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# Fixture bodies are single-quoted: `$TEST_SUMMARY_TOKEN` expands inside the
# fixture, to the token the runner exported for that suite.

# --- a Python suite that exits 0 having run zero tests fails the run ---
# Python 3.11's unittest exits 0 on zero tests, so the exit code alone
# would accept a vacuous suite.
for kind in empty no-unittest; do
  make_base; add_py_vacuous_suite "$base" pyvacuous "$kind"; add_py_suite "$base" pyreal 0
  invoke "$base"
  if [[ "$CODE" == 1 ]] \
    && [[ "$(jq -r .passed <<<"$OUT")" == 1 ]] \
    && jq -e '.failures | length == 1 and any(test("test_pyvacuous.py$"))' <<<"$OUT" >/dev/null; then
    pass "vacuous Python suite ($kind) -> counted as a failure; a real one passes"
  else
    fail "vacuous Python suite ($kind): code=$CODE out=$OUT err=$ERR"
  fi
  rm -rf "$base"
done

# --- a shell suite that exits 0 having run zero cases fails the run (#26) ---
# Each harness counts its own failures and exits on that count alone, so a
# harness whose cases were all removed, or never reached, exited 0 and read
# as green.
make_base; add_suite "$base" alpha 0
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
add_sh_body "$base" empty 'echo "test-summary: passed=0 failed=0 token=$TEST_SUMMARY_TOKEN"; exit 0'
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && jq -e '.failures | any(test("test_empty.sh$"))' <<<"$OUT" >/dev/null \
  && [[ "$ERR" == *"ran zero cases"* ]]; then
  pass "zero-pass shell suite exiting 0 -> counted as a failure"
else
  fail "zero-pass suite: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# --- a shell suite that exits 0 with no summary line fails the run ---
# The remediation must be followable: it names the save-and-unset prelude and
# the saved SUMMARY_TOKEN, never the variable the prelude unsets.
make_base; add_sh_body "$base" silent 'echo "all good"; exit 0'
invoke "$base"
# shellcheck disable=SC2016 # literal text the runner prints, not an expansion
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && [[ "$ERR" == *"without a test-summary line carrying its token"* ]] \
  && [[ "$ERR" == *'SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"; unset TEST_SUMMARY_TOKEN'* ]] \
  && [[ "$ERR" == *'token=${SUMMARY_TOKEN}'* ]] && [[ "$ERR" != *'token=${TEST_SUMMARY_TOKEN}'* ]]; then
  pass "shell suite without a summary line -> counted as a failure"
else
  fail "missing summary: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# --- a shell suite that exits 0 while reporting failures fails the run ---
make_base
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
add_sh_body "$base" liar 'echo "test-summary: passed=3 failed=2 token=$TEST_SUMMARY_TOKEN"; exit 0'
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$(jq -r .failed <<<"$OUT")" == 1 ]] \
  && [[ "$ERR" == *"reported 2 failed"* ]]; then
  pass "shell suite reporting failures but exiting 0 -> counted as a failure"
else
  fail "failures with exit 0: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# --- a summary without the suite's token never counts (#31) ---
# A harness that echoes a nested harness's passing summary and then exits 0
# before printing its own must not inherit the nested verdict, wherever the
# nested line sits — including as the very last line.
make_base
add_sh_body "$base" untokened 'echo "test-summary: passed=1 failed=0"; exit 0'
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$ERR" == *"without a test-summary line carrying its token"* ]]; then
  pass "summary line without a token, then exit 0 -> counted as a failure"
else
  fail "untokened summary: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"
make_base
add_sh_body "$base" foreign 'echo "test-summary: passed=1 failed=0 token=some-other-run"; exit 0'
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$ERR" == *"without a test-summary line carrying its token"* ]]; then
  pass "summary line with another run's token, then exit 0 -> counted as a failure"
else
  fail "foreign token: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# --- a harness run from a harness cannot speak for it (#31) ---
# The outer harness saves and unsets the token, as every real harness does,
# then runs an inner harness directly. The inner summary carries an empty
# token, so it is rejected; the outer's own tokened summary is accepted.
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
inner='bash -c '"'"'echo "test-summary: passed=5 failed=0 token=${TEST_SUMMARY_TOKEN:-}"'"'"
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
prelude='SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"; unset TEST_SUMMARY_TOKEN; '
make_base
add_sh_body "$base" outer_early "${prelude}${inner}; exit 0"
invoke "$base"
if [[ "$CODE" == 1 ]] && [[ "$ERR" == *"without a test-summary line carrying its token"* ]]; then
  pass "inner harness summary, then outer exit 0 -> counted as a failure"
else
  fail "inner masking outer: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"
make_base
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
add_sh_body "$base" outer_done "${prelude}"'echo "test-summary: passed=2 failed=0 token=$SUMMARY_TOKEN"; '"${inner}"'; exit 0'
invoke "$base"
if [[ "$CODE" == 0 ]] && [[ "$(jq -r .passed <<<"$OUT")" == 1 ]]; then
  pass "outer's own tokened summary passes, even with an inner summary after it"
else
  fail "outer own summary: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"

# Cargo packages: suites on macOS, judged by cargo's own test counts.
# The fake cargo logs its argv, prints $FAKE_CARGO_OUT and exits $FAKE_CARGO_RC.
fakes="$(mktemp -d)" || die "mktemp failed"
cat > "$fakes/cargo" <<'FAKE' || die "could not write $fakes/cargo"
#!/usr/bin/env bash
printf '%s\n' "$*" >> "$FAKE_CARGO_LOG"
printf '%b' "$FAKE_CARGO_OUT"
exit "$FAKE_CARGO_RC"
FAKE
mkdir -p "$fakes/darwin" "$fakes/linux" || die "could not create the fake uname directories"
printf '#!/bin/sh\necho Darwin\n' > "$fakes/darwin/uname" || die "could not write $fakes/darwin/uname"
printf '#!/bin/sh\necho Linux\n' > "$fakes/linux/uname" || die "could not write $fakes/linux/uname"
chmod +x "$fakes/cargo" "$fakes/darwin/uname" "$fakes/linux/uname" || die "could not chmod the fakes"
add_cargo_package() { { mkdir -p "$1/skills/$2/crate" && printf '[package]\nname = "x"\n' > "$1/skills/$2/crate/Cargo.toml"; } || die "could not write a Cargo package under $1"; }
# invoke_cargo <base> <os> <stdout> <rc>: invoke with the fakes; sets LOG too.
invoke_cargo() {
  local errf; errf="$(mktemp)" || die "mktemp failed"
  LOG="$fakes/log"; : > "$LOG" || die "could not reset $LOG"
  OUT="$(PATH="$fakes/$2:$PATH" CARGO_BIN="$fakes/cargo" FAKE_CARGO_LOG="$LOG" FAKE_CARGO_OUT="$3" FAKE_CARGO_RC="$4" "$RUNNER" "$1" 2>"$errf")"; CODE=$?
  ERR="$(cat "$errf")"; rm -f "$errf"
}
ok_two='test result: ok. 2 passed; 0 failed\ntest result: ok. 0 passed; 0 failed\n'

make_base; add_cargo_package "$base" rs
invoke_cargo "$base" darwin "$ok_two" 0
if [[ "$CODE" == 0 && "$(jq -r .passed <<<"$OUT")" == 1 ]] && grep -qx "test --locked --manifest-path $base/skills/rs/crate/Cargo.toml" "$LOG"; then
  pass "macOS: a Cargo package is a suite run with cargo test --locked"
else
  fail "cargo suite: code=$CODE out=$OUT log=$(cat "$LOG") err=$ERR"
fi
invoke_cargo "$base" darwin 'test result: ok. 0 passed; 0 failed\n' 0
if [[ "$CODE" == 1 ]] && [[ "$ERR" == *"cargo ran zero tests"* ]]; then
  pass "macOS: a Cargo suite running zero tests fails"
else
  fail "cargo zero tests: code=$CODE out=$OUT err=$ERR"
fi
invoke_cargo "$base" darwin "$ok_two" 101
if [[ "$CODE" == 1 && "$(jq -r .failed <<<"$OUT")" == 1 ]]; then
  pass "macOS: a failing cargo test fails the suite"
else
  fail "cargo failure: code=$CODE out=$OUT err=$ERR"
fi
LOG="$fakes/log"; : > "$LOG" || die "could not reset $LOG"
OUT="$(PATH="$fakes/darwin:$PATH" CARGO_BIN="$fakes/absent-cargo" "$RUNNER" "$base" 2>/dev/null)"; CODE=$?
if [[ "$CODE" == 2 ]] && jq -e '.error | test("Cargo.toml")' <<<"$OUT" >/dev/null; then
  pass "macOS: a missing cargo is a setup error, never a skip"
else
  fail "cargo missing: code=$CODE out=$OUT"
fi
add_suite "$base" alpha 0
invoke_cargo "$base" linux "$ok_two" 0
if [[ "$CODE" == 0 && "$(jq -r .suites <<<"$OUT")" == 1 && ! -s "$LOG" ]] && [[ "$ERR" == *"skipped 1 Cargo package(s)"* ]]; then
  pass "elsewhere: Cargo packages are skipped with a note"
else
  fail "cargo off macOS: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base"
make_base; add_suite "$base" alpha 0
{ mkdir -p "$base/skills/rs/crate/target/package" && printf '[package]\n' > "$base/skills/rs/crate/target/package/Cargo.toml"; } || die "could not write the target/ manifest"
invoke_cargo "$base" darwin "$ok_two" 0
if [[ "$CODE" == 0 && "$(jq -r .suites <<<"$OUT")" == 1 && ! -s "$LOG" ]]; then
  pass "a Cargo.toml under target/ is build output, not a suite"
else
  fail "cargo target dir: code=$CODE out=$OUT err=$ERR"
fi
rm -rf "$base" "$fakes"

# --- temp files: a failing mktemp is a setup error with the JSON summary; a
# temp file rm cannot remove warns and leaves the verdict alone ---
tools="$(mktemp -d)" || die "mktemp failed"
{ mkdir -p "$tools/nomktemp" "$tools/norm" \
  && printf '#!/bin/sh\nexit 1\n' > "$tools/nomktemp/mktemp" \
  && printf '#!/bin/sh\nexit 1\n' > "$tools/norm/rm" \
  && chmod +x "$tools/nomktemp/mktemp" "$tools/norm/rm"; } || die "could not write the fake mktemp and rm"
make_base; add_suite "$base" alpha 0
errf="$(mktemp)" || die "mktemp failed"
OUT="$(PATH="$tools/nomktemp:$PATH" "$RUNNER" "$base" 2>"$errf")"; CODE=$?
ERR="$(cat "$errf")"
if [[ "$CODE" == 2 && "$(jq -r .suites <<<"$OUT")" == 0 ]] && jq -e '.error | test("cannot create a temp file")' <<<"$OUT" >/dev/null; then
  pass "a failing mktemp -> exit 2 with a JSON setup error"
else
  fail "mktemp failure: code=$CODE out=$OUT err=$ERR"
fi
OUT="$(PATH="$tools/norm:$PATH" "$RUNNER" "$base" 2>"$errf")"; CODE=$?
ERR="$(cat "$errf")"
kept="$(sed -n 's/^run-tests: warning: could not remove temp file \(.*\) — remove it by hand$/\1/p' "$errf")"
if [[ "$CODE" == 0 && "$(jq -r .passed <<<"$OUT")" == 1 && "$(printf '%s\n' "$kept" | wc -l | tr -d ' ')" == 3 ]]; then
  pass "an unremovable temp file -> a warning each, the summary and exit unchanged"
else
  fail "rm failure: code=$CODE out=$OUT err=$ERR"
fi
while IFS= read -r k; do
  if [[ -n "$k" && -e "$k" ]] && ! rm -f "$k"; then echo "warn: could not remove $k" >&2; fi
done <<<"$kept"
rm -rf "$base" "$tools" "$errf"

# --- the runner's own directory: a dirname that fails, or names a missing
# directory, is a setup error with the JSON summary and runs no suite ---
tools="$(mktemp -d)" || die "mktemp failed"
{ mkdir -p "$tools/nodirname" "$tools/baddirname" \
  && printf '#!/bin/sh\nexit 1\n' > "$tools/nodirname/dirname" \
  && printf '#!/bin/sh\necho %s\n' "$tools/nowhere" > "$tools/baddirname/dirname" \
  && chmod +x "$tools/nodirname/dirname" "$tools/baddirname/dirname"; } || die "could not write the fake dirnames"
make_base
# shellcheck disable=SC2016 # expands inside the generated fixture, by design
add_sh_body "$base" ran 'touch "${0%/*}/ran"; echo "test-summary: passed=1 failed=0 token=$TEST_SUMMARY_TOKEN"'
errf="$(mktemp)" || die "mktemp failed"
for fake in nodirname baddirname; do
  OUT="$(PATH="$tools/$fake:$PATH" "$RUNNER" "$base" 2>"$errf")"; CODE=$?
  ERR="$(cat "$errf")"
  if [[ "$CODE" == 2 && "$(jq -r .suites <<<"$OUT")" == 0 && ! -e "$base/skills/ran/tests/ran" ]] \
    && jq -e '.error | test("cannot resolve the runner.s own directory")' <<<"$OUT" >/dev/null; then
    pass "a $fake runner directory -> exit 2 with a JSON setup error"
  else
    fail "$fake: code=$CODE out=$OUT err=$ERR"
  fi
done
rm -rf "$base" "$tools" "$errf"

parallel_run() {
  OUT="$("$RUNNER" --parallel "$base" 2>"$base/runner.log")"; CODE=$?
}

make_base
add_suite "$base" alpha 0
parallel_run
if [[ "$CODE" == 2 ]] && jq -e '.suites == 0 and (.error | contains("empty group"))' <<<"$OUT" >/dev/null; then
  pass "parallel rejects an empty group"
else fail "empty group: code=$CODE out=$OUT"; fi

add_py_suite "$base" beta 0
mkdir -p "$base/new area/tests" || die "could not create a second test group"
mv "$base/skills/beta/tests/test_beta.py" "$base/new area/tests/test_beta.py" || die "move python suite"
invoke "$base"
serial=$OUT
parallel_run
if [[ "$CODE" == 0 && "$serial" == "$OUT" ]] && jq -e '.suites == 2 and .passed == 2' <<<"$OUT" >/dev/null; then
  pass "both groups agree with serial discovery, including new roots and spaces"
else fail "parallel differs from serial: code=$CODE out=$OUT serial=$serial"; fi

UV_BIN="$base/absent" parallel_run
if [[ "$CODE" == 2 ]] && grep -q 'absent.*not found' "$base/runner.log" \
    && jq -e '.suites == 0 and (.error | contains("other exit 2"))' <<<"$OUT" >/dev/null; then
  pass "a missing interpreter in either group is a setup error"
else fail "lost dispatch error: code=$CODE out=$OUT"; fi

add_sh_body "$base" silent 'exit 0'
add_suite "$base" broken 2
mv "$base/skills/broken/tests/test_broken.sh" "$base/new area/tests/" || die "move broken suite"
parallel_run
if [[ "$CODE" == 1 ]] && jq -e '.suites == 4 and .passed == 2 and .failed == 2 and
  (.failures | map(split("/")[-1]) | sort == ["test_broken.sh","test_silent.sh"])' <<<"$OUT" >/dev/null; then
  pass "missing proof and a failing suite in separate groups both survive the join"
else fail "lost parallel failures: code=$CODE out=$OUT"; fi

mkdir "$base/bin" || die "fake discovery"
cat > "$base/bin/find" <<'FIND' || die "fake find"
#!/bin/sh
printf '%s\0%s\0' "$1/skills/alpha/tests/test_alpha.sh" "$1/skills/alpha/tests/test_alpha.sh"
FIND
chmod +x "$base/bin/find" || die "fake find mode"
PATH="$base/bin:$PATH" parallel_run
if [[ "$CODE" == 2 ]] && jq -e '.suites == 0 and (.error | contains("duplicate"))' <<<"$OUT" >/dev/null; then
  pass "duplicate discovered paths fail before dispatch"
else fail "duplicate: code=$CODE out=$OUT"; fi
rm -rf "$base"

make_base
mkdir -p "$base/skills/probe/tests" "$base/scripts/probe/tests" || die "two groups"
for group in skills scripts; do
  cat > "$base/$group/probe/tests/test_$group.sh" <<'PROBE' || die "probe"
mkdir "$MEETING/${0##*/}" || exit 1
for _ in {1..100}; do
  if [[ -d "$MEETING/test_scripts.sh" && -d "$MEETING/test_skills.sh" ]]; then
    echo "test-summary: passed=1 failed=0 token=$TEST_SUMMARY_TOKEN"
    exit 0
  fi
  sleep 0.05
done
exit 1
PROBE
done
MEETING="$base" parallel_run
if [[ "$CODE" == 0 ]] && jq -e '.passed == 2' <<<"$OUT" >/dev/null; then
  pass "each group observes the other running, once per suite"
else fail "group handshake: code=$CODE out=$OUT"; fi
rm -rf "$base"

echo ""
echo "run-tests.sh: ${PASS_COUNT} passed, ${FAIL_COUNT} failed"
echo "test-summary: passed=${PASS_COUNT} failed=${FAIL_COUNT} token=${SUMMARY_TOKEN}"
[[ $FAIL_COUNT -eq 0 ]] || exit 1
