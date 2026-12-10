#!/usr/bin/env bash
# Checks that the publish workflow writes the rexlead source bundle before it
# publishes (docs/adr/0058-rexlead-source-bundle.md). The bundle is never
# committed, so a workflow without that step publishes a plugin no registry
# install can build, and no other suite would notice.
#
# Covers:
#   1. Order      -> .github/workflows/publish.yml runs
#                    `bash scripts/bundle-rexlead.sh` in a step before the
#                    step that runs `tessl plugin publish`.
#   2. Condition  -> the bundle step runs whenever a publication is due, and
#                    the publish step's `if:` requires that same condition,
#                    so no publish runs without the bundle step.
#   3. Not ignored -> `git check-ignore` does not match the bundle's path:
#                    the publish client skips a git-ignored file.
#   4. Packed     -> .tesslignore, read with git's ignore-file matching in a
#                    scratch repository, does not exclude the bundle's path.
#   5. Matcher    -> the same check does report an ignore file that excludes
#                    the path by a directory glob, a parent wildcard or the
#                    bare file name.
#
# Run: bash scripts/tests/test_publish_bundles_rexlead.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "fatal: cannot resolve the repository root" >&2; exit 2; }
WORKFLOW="$ROOT/.github/workflows/publish.yml"
BUNDLE_PATH="skills/rex-teamlead/rexlead-source.txt"
[[ -f "$WORKFLOW" && -r "$WORKFLOW" ]] || { echo "fatal: workflow not readable at $WORKFLOW" >&2; exit 2; }

die() { echo "fatal: $*" >&2; exit 2; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# Prints "<line> <if-expression>" for the step whose `run:` is exactly <command>.
step_of() { # <command>
  awk -v want="$1" '
    /^      - name:/ { cond = "" }
    /^        if:/ { cond = $0; sub(/^        if:[ ]*/, "", cond) }
    /^        run:/ { run = $0; sub(/^        run:[ ]*/, "", run); if (run == want) { print NR " " cond; exit } }
  ' "$WORKFLOW"
}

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
  local bundle publish
  bundle="$(step_of "bash scripts/bundle-rexlead.sh")" || die "awk failed on $WORKFLOW"
  publish="$(step_of "tessl plugin publish")" || die "awk failed on $WORKFLOW"
  [[ -n "$publish" ]] || die "no step runs 'tessl plugin publish' in $WORKFLOW; update this test with the workflow"

  if [[ -n "$bundle" && "${bundle%% *}" -lt "${publish%% *}" ]]; then
    pass; else fail "order: expected a 'bash scripts/bundle-rexlead.sh' step before the publish step (bundle='$bundle' publish='$publish')"; fi

  local expected="steps.assemble.outputs.publish == 'true'"
  if [[ "${bundle#* }" == "$expected" && "${publish#* }" == "$expected"* ]]; then
    pass; else fail "condition: expected the bundle step under if: $expected and the publish step's if: to start with it (bundle='${bundle#* }' publish='${publish#* }')"; fi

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
