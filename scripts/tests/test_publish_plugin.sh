#!/usr/bin/env bash
# Outcome-based tests for scripts/publish-plugin.sh.
#
# Each case runs a copy of the scripts against a copy of the crate, with a
# fake `tessl` on PATH that records its arguments, its directory and whether
# the bundle existed when it was called. Nothing is published and the
# working tree is never written. The harness drops `set -e` to aggregate
# results; fixture setup is checked and aborts on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Publishes with the bundle -> tessl is called once as `plugin publish`
#                                   from the repository root, the bundle is
#                                   there when it is called, exit 0, JSON
#                                   naming the bundle.
#   2. No bundle, no publish     -> with the crate gone the bundle step
#                                   fails: exit 1, a setup_error last on
#                                   stderr, and tessl is never called.
#   3. Failed publish            -> tessl exiting 7 is exit 1 publish_failed
#                                   and no success JSON.
#   4. No tessl                  -> setup_error, exit 1, no bundle written.
#   5. Usage                     -> any other argument is usage_error, exit 2.
#   6. Dry run                   -> --dry-run calls tessl once as
#                                   `plugin publish --dry-run` with the bundle
#                                   present and answers published false.
#
# Run: bash scripts/tests/test_publish_plugin.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "fatal: cannot resolve the repository root" >&2; exit 2; }
[[ -r "$ROOT/scripts/publish-plugin.sh" ]] || { echo "fatal: script not readable at $ROOT/scripts/publish-plugin.sh" >&2; exit 2; }

die() { echo "fatal: $* — check TMPDIR (${TMPDIR:-/tmp}), free space and permissions, then rerun" >&2; exit 2; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() {
  if [[ -n "${TMP:-}" ]]; then
    rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  fi
  return 0
}

# A copy of both scripts and the crate under <dir>.
mk_repo() { # <dir>
  local crate="$ROOT/skills/rex-teamlead/rexlead"
  mkdir -p "$1/scripts" "$1/skills/rex-teamlead/rexlead" || die "could not create $1"
  cp "$ROOT/scripts/publish-plugin.sh" "$ROOT/scripts/bundle-rexlead.sh" "$1/scripts/" || die "could not copy the scripts"
  cp "$crate/Cargo.toml" "$crate/Cargo.lock" "$1/skills/rex-teamlead/rexlead/" || die "could not copy the manifests"
  cp -R "$crate/src" "$1/skills/rex-teamlead/rexlead/src" || die "could not copy the sources"
}

run() { # <repo> <path> [args...]
  local repo="$1" path="$2"
  shift 2
  OUT="$(TESSL_LOG="$TMP/tessl.log" TESSL_EXIT="${TESSL_EXIT:-0}" PATH="$path" bash "$repo/scripts/publish-plugin.sh" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

last_error() { # <code> <text>
  printf '%s\n' "$ERR" | tail -n 1 | jq -e --arg c "$1" --arg t "$2" '.error.code == $c and (.error.message | contains($t))' >/dev/null 2>&1
}

main() {
  command -v jq >/dev/null 2>&1 || { echo "fatal: jq is required — install it ('brew install jq' or 'apt install jq')" >&2; exit 2; }
  TMP="$(mktemp -d -t publish-plugin-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0

  local fake="$TMP/fake" real_tmp
  real_tmp="$(cd "$TMP" && pwd -P)" || die "could not resolve $TMP"
  mkdir -p "$fake" || die "could not create $fake"
  # shellcheck disable=SC2016 # the fake's own variables, expanded when it runs
  printf '%s\n' '#!/bin/sh' \
    'bundle=absent; [ -s skills/rex-teamlead/rexlead-source.txt ] && bundle=present' \
    'printf "%s|%s|%s\n" "$*" "$(pwd -P)" "$bundle" >> "$TESSL_LOG"' \
    'echo "fake tessl output"' \
    'exit "$TESSL_EXIT"' > "$fake/tessl" || die "could not write the fake tessl"
  chmod +x "$fake/tessl" || die "could not chmod the fake tessl"
  local base_path="/usr/bin:/bin:/usr/sbin:/sbin"

  # 1. Publishes with the bundle in place.
  local repo="$TMP/r1"; mk_repo "$repo"
  : > "$TMP/tessl.log" || die "could not reset the log"
  run "$repo" "$fake:$base_path"
  if [[ $RC -eq 0 && "$(cat "$TMP/tessl.log")" == "plugin publish|$real_tmp/r1|present" ]] \
    && printf '%s' "$OUT" | jq -e --arg b "$repo/skills/rex-teamlead/rexlead-source.txt" '.published == true and .bundle == $b and .files > 2' >/dev/null 2>&1; then
    pass; else fail "publishes: expected one 'plugin publish' call from the root with the bundle present, got rc=$RC out=$OUT log=$(cat "$TMP/tessl.log") err=$ERR"; fi

  # 2. A failed bundle step publishes nothing.
  repo="$TMP/r2"; mk_repo "$repo"
  rm -rf "$repo/skills/rex-teamlead/rexlead/src" || die "could not remove the sources"
  : > "$TMP/tessl.log" || die "could not reset the log"
  run "$repo" "$fake:$base_path"
  if [[ $RC -eq 1 && -z "$OUT" && ! -s "$TMP/tessl.log" ]] && last_error setup_error "nothing was published"; then
    pass; else fail "no bundle: expected exit 1, a setup_error and no tessl call, got rc=$RC out=$OUT log=$(cat "$TMP/tessl.log") err=$ERR"; fi

  # 3. A failed publish is a failure.
  repo="$TMP/r3"; mk_repo "$repo"
  TESSL_EXIT=7 run "$repo" "$fake:$base_path"
  if [[ $RC -eq 1 && -z "$OUT" ]] && last_error publish_failed "exited 7"; then
    pass; else fail "failed publish: expected exit 1 publish_failed naming 7, got rc=$RC out=$OUT err=$ERR"; fi

  # 4. No tessl on PATH.
  repo="$TMP/r4"; mk_repo "$repo"
  run "$repo" "$base_path"
  if [[ $RC -eq 1 && -z "$OUT" && ! -e "$repo/skills/rex-teamlead/rexlead-source.txt" ]] && last_error setup_error "tessl is not on PATH"; then
    pass; else fail "no tessl: expected setup_error and no bundle, got rc=$RC out=$OUT err=$ERR"; fi

  # 5. Usage.
  : > "$TMP/tessl.log" || die "could not reset the log"
  run "$repo" "$fake:$base_path" --force
  if [[ $RC -eq 2 && -z "$OUT" && ! -s "$TMP/tessl.log" ]] && last_error usage_error "takes no argument"; then
    pass; else fail "usage: expected exit 2 usage_error and no tessl call, got rc=$RC out=$OUT err=$ERR"; fi

  # 6. A dry run reaches tessl as a dry run, with the bundle in place.
  repo="$TMP/r6"; mk_repo "$repo"
  : > "$TMP/tessl.log" || die "could not reset the log"
  run "$repo" "$fake:$base_path" --dry-run
  if [[ $RC -eq 0 && "$(cat "$TMP/tessl.log")" == "plugin publish --dry-run|$real_tmp/r6|present" ]] \
    && printf '%s' "$OUT" | jq -e '.published == false and .files > 2' >/dev/null 2>&1; then
    pass; else fail "dry run: expected one 'plugin publish --dry-run' call with the bundle present, got rc=$RC out=$OUT log=$(cat "$TMP/tessl.log") err=$ERR"; fi

  # 7. A publish whose answer cannot be written is reported as published but unreported.
  repo="$TMP/r7"; mk_repo "$repo"
  : > "$TMP/tessl.log" || die "could not reset the log"
  RC=0
  TESSL_LOG="$TMP/tessl.log" TESSL_EXIT=0 PATH="$fake:$base_path" bash "$repo/scripts/publish-plugin.sh" 2>"$TMP/err" 1</dev/null || RC=$?
  ERR="$(cat "$TMP/err")"
  if [[ $RC -eq 1 && "$(cat "$TMP/tessl.log")" == "plugin publish|$real_tmp/r7|present" ]] && last_error publish_unreported "do not rerun"; then
    pass; else fail "unwritable stdout: expected publish_unreported after one publish, got rc=$RC log=$(cat "$TMP/tessl.log") err=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
