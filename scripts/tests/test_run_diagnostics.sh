#!/usr/bin/env bash
# Outcome-based tests for run-diagnostics.sh — the language-diagnostics
# gate. The two engines (shellcheck, pyright) are stubbed on PATH so the
# test asserts the runner's own behavior — exit-code aggregation and that
# both engines run even when the first fails — without invoking the real
# tools. Each case runs the runner as a subprocess against a throwaway
# fixture tree; no shared mutable state, order-independent.
#
# Run: bash scripts/tests/test_run_diagnostics.sh
# Exit 0 on all-pass; non-zero with a per-test diagnostic on failure.

# shellcheck disable=SC2329  # test cases run indirectly via run() ("$@" dispatch); shellcheck cannot trace dynamic invocation
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

RUNNER="$(cd "$(dirname "$0")/.." && pwd)/run-diagnostics.sh"
[[ -x "$RUNNER" ]] || { echo "fatal: run-diagnostics.sh not executable at $RUNNER" >&2; exit 2; }

FAIL_COUNT=0
PASS_COUNT=0

# A failed fixture write aborts the run: an aggregate harness never reports
# a verdict on a fixture it could not build (rules/error-handling.md).
die() { echo "fatal: $*" >&2; exit 2; }

assert_eq() {
  local label="$1" expected="$2" actual="$3"
  if [[ "$expected" == "$actual" ]]; then
    return 0
  fi
  echo "    FAIL: ${label}: expected '${expected}', got '${actual}'" >&2
  return 1
}

run() {
  local name="$1"; shift
  if "$@"; then
    PASS_COUNT=$((PASS_COUNT + 1)); echo "  pass: $name"
  else
    FAIL_COUNT=$((FAIL_COUNT + 1)); echo "  FAIL: $name" >&2
  fi
}

# Build a fixture: a base tree with a scripts/ dir holding one shell
# script, plus a PATH dir with stub shellcheck/pyright executables whose
# exit codes are read from env vars and whose invocations are logged.
make_fixture() {
  local d; d=$(mktemp -d) || die "mktemp failed"
  mkdir -p "$d/base/scripts" || die "could not create $d/base/scripts"
  printf '#!/usr/bin/env bash\necho hi\n' > "$d/base/scripts/dummy.sh" || die "could not write the fixture script"
  mkdir -p "$d/bin" || die "could not create $d/bin"
  cat > "$d/bin/shellcheck" <<'STUB' || die "could not write the stub shellcheck"
#!/usr/bin/env bash
echo "shellcheck $*" >> "$STUB_LOG"
exit "${STUB_SHELLCHECK_RC:-0}"
STUB
  cat > "$d/bin/pyright" <<'STUB' || die "could not write the stub pyright"
#!/usr/bin/env bash
echo "pyright $*" >> "$STUB_LOG"
exit "${STUB_PYRIGHT_RC:-0}"
STUB
  chmod +x "$d/bin/shellcheck" "$d/bin/pyright" || die "could not chmod the stubs"
  echo "$d"
}

# Invoke the runner against a fixture with stubbed engines. Args:
# $1=fixture-dir $2=shellcheck-rc $3=pyright-rc. Sets globals RC and LOG.
invoke() {
  local d="$1" sc_rc="$2" py_rc="$3"
  LOG="$d/stub.log"; : > "$LOG" || die "could not reset $LOG"
  RC=0
  PATH="$d/bin:$PATH" STUB_LOG="$LOG" STUB_SHELLCHECK_RC="$sc_rc" STUB_PYRIGHT_RC="$py_rc" \
    bash "$RUNNER" "$d/base" >/dev/null 2>&1 || RC=$?
}

t_both_clean_exits_zero() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke "$d" 0 0
  rm -rf "$d"
  assert_eq "exit" "0" "$RC"
}

t_shellcheck_finding_exits_one() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke "$d" 1 0
  rm -rf "$d"
  assert_eq "exit" "1" "$RC"
}

t_pyright_finding_exits_one() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke "$d" 0 1
  rm -rf "$d"
  assert_eq "exit" "1" "$RC"
}

t_both_findings_exit_one() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke "$d" 1 1
  rm -rf "$d"
  assert_eq "exit" "1" "$RC"
}

# Regression guard: a shellcheck finding must NOT short-circuit pyright —
# both engines run so one invocation surfaces every finding.
t_pyright_runs_even_when_shellcheck_fails() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke "$d" 1 0
  local py_calls; py_calls=$(grep -c '^pyright ' "$d/stub.log")
  rm -rf "$d"
  assert_eq "pyright invoked despite shellcheck failure" "1" "$py_calls"
}

# Regression guard for #199: the `.github/codex-review/` root must be
# discovered and its scripts passed to shellcheck. Builds a base whose ONLY
# shell script lives under that root and asserts the stub shellcheck received
# it — proves the new root is gated, not just declared.
t_gates_codex_review_root() {
  local d; d=$(mktemp -d) || die "mktemp failed"
  mkdir -p "$d/base/.github/codex-review" "$d/bin" || die "could not create the fixture directories"
  printf '#!/usr/bin/env bash\necho hi\n' > "$d/base/.github/codex-review/driver.sh" || die "could not write the fixture script"
  cat > "$d/bin/shellcheck" <<'STUB' || die "could not write the stub shellcheck"
#!/usr/bin/env bash
echo "shellcheck $*" >> "$STUB_LOG"
exit 0
STUB
  cat > "$d/bin/pyright" <<'STUB' || die "could not write the stub pyright"
#!/usr/bin/env bash
exit 0
STUB
  chmod +x "$d/bin/shellcheck" "$d/bin/pyright" || die "could not chmod the stubs"
  local log="$d/stub.log"; : > "$log" || die "could not reset $log"
  # Capture the exit code explicitly (never `|| true` — rules/error-handling.md
  # Shell Error Handling): both stub engines exit 0, so a clean run is exit 0.
  local rc=0
  PATH="$d/bin:$PATH" STUB_LOG="$log" bash "$RUNNER" "$d/base" >/dev/null 2>&1 || rc=$?
  # Fixed-string match (`-F`): the '.' in 'driver.sh' is a regex any-char
  # without it, which would let an unintended filename satisfy the assertion.
  local hit; hit=$(grep -cF 'codex-review/driver.sh' "$log")
  rm -rf "$d"
  assert_eq "runner exits clean with only a codex-review script" "0" "$rc" || return 1
  assert_eq "codex-review script passed to shellcheck" "1" "$hit"
}

t_missing_base_exits_two() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  RC=0
  PATH="$d/bin:$PATH" bash "$RUNNER" "$d/nonexistent" >/dev/null 2>&1 || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC"
}

t_no_scripts_exits_two() {
  local d; d=$(mktemp -d) || die "mktemp failed"
  mkdir -p "$d/base/scripts" "$d/bin" || die "could not create the fixture directories"   # scripts/ exists but holds no .sh
  cat > "$d/bin/shellcheck" <<'STUB' || die "could not write the stub shellcheck"
#!/usr/bin/env bash
exit 0
STUB
  cat > "$d/bin/pyright" <<'STUB' || die "could not write the stub pyright"
#!/usr/bin/env bash
exit 0
STUB
  chmod +x "$d/bin/shellcheck" "$d/bin/pyright" || die "could not chmod the stubs"
  RC=0
  PATH="$d/bin:$PATH" bash "$RUNNER" "$d/base" >/dev/null 2>&1 || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC"
}

t_missing_engine_exits_two() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  # Point PATH at a bin/ that has shellcheck but no pyright.
  rm -f "$d/bin/pyright" || die "could not remove the stub pyright"
  RC=0
  PATH="$d/bin:/usr/bin:/bin" bash "$RUNNER" "$d/base" >/dev/null 2>&1 || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC"
}

# Rust: a fixture with one Cargo package, a stub cargo logging its argv and
# working directory and exiting $STUB_CARGO_RC, and a fake uname reporting
# <os>; [path-prefix] goes first on PATH. Sets RC and LOG.
invoke_rust() { # <fixture> <os> <cargo-rc> [path-prefix]
  local d="$1"
  mkdir -p "$d/base/skills/rs/crate" "$d/$2" || die "could not create the Rust fixture directories"
  printf '[package]\nname = "x"\n' > "$d/base/skills/rs/crate/Cargo.toml" || die "could not write the fixture Cargo.toml"
  printf '#!/bin/sh\necho %s\n' "$2" > "$d/$2/uname" || die "could not write the fake uname"
  cat > "$d/bin/cargo" <<'STUB' || die "could not write the stub cargo"
#!/usr/bin/env bash
echo "cargo $*" >> "$STUB_LOG"
echo "cwd $(pwd -P)" >> "$STUB_LOG"
exit "${STUB_CARGO_RC:-0}"
STUB
  chmod +x "$d/$2/uname" "$d/bin/cargo" || die "could not chmod the Rust fakes"
  LOG="$d/stub.log"; : > "$LOG" || die "could not reset $LOG"
  RC=0
  PATH="${4:+$4:}$d/$2:$d/bin:$PATH" STUB_LOG="$LOG" STUB_CARGO_RC="$3" CARGO_BIN="$d/bin/cargo" \
    bash "$RUNNER" "$d/base" >/dev/null 2>&1 || RC=$?
}

# A dirname that exits 1, in <dir>.
mk_failing_dirname() { # <dir>
  { mkdir -p "$1" && printf '#!/bin/sh\nexit 1\n' > "$1/dirname" && chmod +x "$1/dirname"; } \
    || die "could not write the failing dirname in $1"
}

# A package directory dirname cannot resolve is a finding; cargo never runs elsewhere.
t_rust_unresolvable_package_is_a_finding() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  mk_failing_dirname "$d/nodirname"
  invoke_rust "$d" Darwin 0 "$d/nodirname"
  local calls; calls=$(grep -c '^cargo ' "$LOG")
  rm -rf "$d"
  assert_eq "exit" "1" "$RC" || return 1
  assert_eq "cargo not invoked" "0" "$calls"
}

# With no base argument, a repo root dirname cannot resolve is a setup error.
t_unresolvable_root_exits_two() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  mk_failing_dirname "$d/nodirname"
  local err; RC=0
  err="$(cd "$d/base/scripts" && PATH="$d/nodirname:$d/bin:$PATH" STUB_LOG="$d/stub.log" bash "$RUNNER" 2>&1 >/dev/null)" || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC" || return 1
  assert_eq "names the repo root" "yes" "$([[ "$err" == *"cannot resolve the repo root"* ]] && echo yes || echo "no: $err")"
}

t_rust_checks_run_on_macos() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke_rust "$d" Darwin 0
  local crate="$d/base/skills/rs/crate/Cargo.toml" fmt clippy dir cwds
  fmt=$(grep -cxF "cargo fmt --check --manifest-path $crate" "$LOG")
  clippy=$(grep -cxF "cargo clippy --all-targets --locked --manifest-path $crate -- -D warnings" "$LOG")
  # rustup selects the toolchain from the working directory's rust-toolchain.toml.
  dir="$(cd "$d/base/skills/rs/crate" && pwd -P)"
  cwds=$(grep -cxF "cwd $dir" "$LOG")
  rm -rf "$d"
  assert_eq "exit" "0" "$RC" || return 1
  assert_eq "rustfmt and clippy each ran once" "1 1" "$fmt $clippy" || return 1
  assert_eq "both ran from the package's directory" "2" "$cwds"
}

t_rust_finding_exits_one_and_runs_both() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke_rust "$d" Darwin 1
  local calls; calls=$(grep -c '^cargo ' "$LOG")
  rm -rf "$d"
  assert_eq "exit" "1" "$RC" || return 1
  assert_eq "clippy runs even when rustfmt fails" "2" "$calls"
}

t_rust_checks_skip_off_macos() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke_rust "$d" Linux 1
  local calls; calls=$(grep -c '^cargo ' "$LOG")
  rm -rf "$d"
  assert_eq "exit" "0" "$RC" || return 1
  assert_eq "cargo not invoked" "0" "$calls"
}

t_rust_without_cargo_exits_two() {
  local d; d=$(make_fixture) || die "could not build the fixture"
  invoke_rust "$d" Darwin 0
  rm -f "$d/bin/cargo" || die "could not remove the stub cargo"
  RC=0
  PATH="$d/Darwin:$d/bin:$PATH" CARGO_BIN="$d/bin/cargo" bash "$RUNNER" "$d/base" >/dev/null 2>&1 || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC"
}

# A failing mktemp is a setup error naming TMPDIR, never a discovery failure.
t_mktemp_failure_exits_two() {
  local d err; d=$(make_fixture) || die "could not build the fixture"
  mkdir -p "$d/nomktemp" || die "could not create $d/nomktemp"
  printf '#!/bin/sh\nexit 1\n' > "$d/nomktemp/mktemp" || die "could not write the failing mktemp"
  chmod +x "$d/nomktemp/mktemp" || die "could not chmod the failing mktemp"
  RC=0
  err="$(PATH="$d/nomktemp:$d/bin:$PATH" STUB_LOG="$d/stub.log" bash "$RUNNER" "$d/base" 2>&1 >/dev/null)" || RC=$?
  rm -rf "$d"
  assert_eq "exit" "2" "$RC" || return 1
  assert_eq "names the temp file and TMPDIR" "yes" "$([[ "$err" == *"cannot create a temp file"*TMPDIR* ]] && echo yes || echo "no: $err")"
}

echo "== run-diagnostics.sh tests =="
run "both engines clean -> exit 0"                       t_both_clean_exits_zero
run "shellcheck finding -> exit 1"                       t_shellcheck_finding_exits_one
run "pyright finding -> exit 1"                          t_pyright_finding_exits_one
run "both engines find -> exit 1"                        t_both_findings_exit_one
run "gates the .github/codex-review/ root (#199)"        t_gates_codex_review_root
run "pyright runs even when shellcheck fails"            t_pyright_runs_even_when_shellcheck_fails
run "missing base dir -> exit 2"                         t_missing_base_exits_two
run "no shell scripts found -> exit 2"                   t_no_scripts_exits_two
run "engine not installed -> exit 2"                     t_missing_engine_exits_two
run "macOS: rustfmt and clippy run per Cargo package"   t_rust_checks_run_on_macos
run "macOS: a Rust finding exits 1, both checks run"     t_rust_finding_exits_one_and_runs_both
run "elsewhere: the Rust checks are skipped"             t_rust_checks_skip_off_macos
run "macOS: no cargo with a Cargo package -> exit 2"     t_rust_without_cargo_exits_two
run "a failing mktemp -> exit 2 naming TMPDIR"           t_mktemp_failure_exits_two
run "macOS: an unresolvable package dir is a finding"    t_rust_unresolvable_package_is_a_finding
run "an unresolvable repo root -> exit 2"                t_unresolvable_root_exits_two

echo "== summary: ${PASS_COUNT} passed, ${FAIL_COUNT} failed =="
echo "test-summary: passed=${PASS_COUNT} failed=${FAIL_COUNT} token=${SUMMARY_TOKEN}"
[[ "$FAIL_COUNT" -eq 0 ]]
