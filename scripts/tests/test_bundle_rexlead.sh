#!/usr/bin/env bash
# Outcome-based tests for scripts/bundle-rexlead.sh.
#
# Cases 2-4 run a copy of the script against a copy of the crate in a temp
# repo, so the working tree is never written. The harness drops `set -e` to
# aggregate results; fixture setup is checked and aborts on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. This repository -> --check exits 0: the committed bundle matches the
#                         crate. This is the drift gate CI runs.
#   2. Stale           -> after a source edit, --check exits 1 stale_bundle
#                         and writes nothing.
#   3. Rewrite         -> a plain run reports changed true and --check then
#                         passes; a second run reports changed false and
#                         leaves the file's bytes alone.
#   4. Missing bundle  -> --check exits 1; a plain run creates it.
#   5. Usage           -> any other argument is usage_error, exit 2.
#
# Run: bash scripts/tests/test_bundle_rexlead.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "fatal: cannot resolve the repository root" >&2; exit 2; }
SCRIPT="$ROOT/scripts/bundle-rexlead.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }

die() { echo "fatal: $*" >&2; exit 2; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() { if [[ -n "${TMP:-}" ]]; then rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2; fi; return 0; }

run() { # <repo> [args...]
  local repo="$1"
  shift
  OUT="$(bash "$repo/scripts/bundle-rexlead.sh" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  command -v jq >/dev/null 2>&1 || die "jq is required — install it ('brew install jq' or 'apt install jq')"
  TMP="$(mktemp -d -t bundle-rexlead-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0

  run "$ROOT" --check
  if [[ $RC -eq 0 ]] && printf '%s' "$OUT" | jq -e '.changed == false and .files > 2' >/dev/null 2>&1; then
    pass; else fail "this repository: the committed bundle is stale — run 'bash scripts/bundle-rexlead.sh' and commit it (rc=$RC err=$ERR)"; fi

  local repo="$TMP/repo" bundle
  mkdir -p "$repo/scripts" "$repo/skills/rex-teamlead/rexlead" || die "could not create $repo"
  cp "$SCRIPT" "$repo/scripts/" || die "could not copy the script"
  cp "$ROOT/skills/rex-teamlead/rexlead/Cargo.toml" "$ROOT/skills/rex-teamlead/rexlead/Cargo.lock" "$repo/skills/rex-teamlead/rexlead/" || die "could not copy the manifests"
  cp -R "$ROOT/skills/rex-teamlead/rexlead/src" "$repo/skills/rex-teamlead/rexlead/src" || die "could not copy the sources"
  cp "$ROOT/skills/rex-teamlead/rexlead-source.txt" "$repo/skills/rex-teamlead/" || die "could not copy the bundle"
  bundle="$repo/skills/rex-teamlead/rexlead-source.txt"

  printf '\n// edited by the test\n' >> "$repo/skills/rex-teamlead/rexlead/src/lib.rs" || die "could not edit a source file"
  local before after
  before="$(shasum -a 256 < "$bundle")" || die "could not hash the bundle"
  run "$repo" --check
  after="$(shasum -a 256 < "$bundle")" || die "could not hash the bundle"
  if [[ $RC -eq 1 && -z "$OUT" && "$before" == "$after" ]] && printf '%s' "$ERR" | jq -e '.error.code == "stale_bundle"' >/dev/null 2>&1; then
    pass; else fail "stale: expected exit 1 stale_bundle and an untouched bundle, got rc=$RC out=$OUT err=$ERR"; fi

  run "$repo"
  local first_rc=$RC first_out="$OUT"
  run "$repo" --check
  if [[ $first_rc -eq 0 && $RC -eq 0 ]] && printf '%s' "$first_out" | jq -e '.changed == true' >/dev/null 2>&1; then
    pass; else fail "rewrite: expected changed true then a passing --check, got rc=$first_rc/$RC out=$first_out err=$ERR"; fi
  before="$(shasum -a 256 < "$bundle")" || die "could not hash the bundle"
  run "$repo"
  after="$(shasum -a 256 < "$bundle")" || die "could not hash the bundle"
  if [[ $RC -eq 0 && "$before" == "$after" ]] && printf '%s' "$OUT" | jq -e '.changed == false' >/dev/null 2>&1 \
    && [[ -z "$(find "$repo/skills/rex-teamlead" -name 'rexlead-source.txt.*')" ]]; then
    pass; else fail "idempotent: expected changed false, identical bytes and no temp file, got rc=$RC out=$OUT"; fi

  rm -f "$bundle" || die "could not remove the bundle"
  run "$repo" --check
  local check_rc=$RC
  run "$repo"
  if [[ $check_rc -eq 1 && $RC -eq 0 && -f "$bundle" ]]; then
    pass; else fail "missing bundle: expected --check 1 then a created bundle, got $check_rc/$RC"; fi

  run "$repo" --bogus
  if [[ $RC -eq 2 && -z "$OUT" ]] && printf '%s' "$ERR" | jq -e '.error.code == "usage_error"' >/dev/null 2>&1; then
    pass; else fail "usage: expected exit 2 usage_error, got rc=$RC out=$OUT err=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
