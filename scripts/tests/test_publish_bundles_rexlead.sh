#!/usr/bin/env bash
# Checks that nothing in the repository keeps the rexlead source bundle out
# of a publish (docs/adr/0060-rexlead-source-bundle.md). The bundle exists
# only in the staging copy scripts/publish-plugin.sh publishes from, which
# carries the repository's ignore files; scripts/tests/test_publish_plugin.sh
# covers that entry point.
#
# Covers:
#   1. Not ignored -> `git check-ignore` does not match the bundle's path:
#                    the publish client skips a path .gitignore matches,
#                    in the staging copy too.
#   2. Packed     -> .tesslignore, read with git's ignore-file matching in a
#                    scratch repository, does not exclude the bundle's path.
#   3. Matcher    -> the same check does report an ignore file that excludes
#                    the path by a directory glob, a parent wildcard or the
#                    bare file name.
#
# Run: bash scripts/tests/test_publish_bundles_rexlead.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "fatal: cannot resolve the repository root" >&2; exit 2; }
BUNDLE_PATH="skills/rex-teamlead/rexlead-source.txt"

die() { echo "fatal: $* — check TMPDIR (${TMPDIR:-/tmp}), free space and permissions, then rerun" >&2; exit 2; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# Exit 0 when <ignore-file>, read as a .gitignore, excludes the bundle's path; 1 when not.
excluded_by() { # <ignore-file>
  cp "$1" "$TMP/repo/.gitignore" || return 2
  git -C "$TMP/repo" check-ignore -q --no-index "$BUNDLE_PATH"
}

cleanup() {
  if [[ -n "${TMP:-}" ]]; then
    rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  fi
  return 0
}

main() {
  PASS=0; FAIL=0
  local rc=0
  git -C "$ROOT" check-ignore -q "$BUNDLE_PATH" || rc=$?
  case "$rc" in
    1) pass ;;
    0) fail "not ignored: $BUNDLE_PATH is git-ignored, so 'tessl plugin publish' would skip it" ;;
    *) die "git check-ignore failed with $rc in $ROOT" ;;
  esac

  TMP="$(mktemp -d -t publish-bundles-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  git init -q "$TMP/repo" || die "git init failed in $TMP/repo"

  rc=0
  excluded_by "$ROOT/.tesslignore" || rc=$?
  case "$rc" in
    1) pass ;;
    0) fail "packed: .tesslignore excludes $BUNDLE_PATH" ;;
    *) die "git check-ignore failed with $rc on a copy of $ROOT/.tesslignore" ;;
  esac

  local pattern missed=""
  for pattern in 'skills/**' 'skills/rex-teamlead/*' 'rexlead-source.txt' '*.txt'; do
    printf '%s\n' "$pattern" > "$TMP/ignore" || die "could not write the ignore fixture"
    rc=0
    excluded_by "$TMP/ignore" || rc=$?
    case "$rc" in
      0) ;;
      1) missed+=" '$pattern'" ;;
      *) die "git check-ignore failed with $rc on the pattern $pattern" ;;
    esac
  done
  if [[ -z "$missed" ]]; then
    pass; else fail "matcher: expected every excluding pattern to be reported, missed:$missed"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
