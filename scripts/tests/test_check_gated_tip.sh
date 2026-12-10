#!/usr/bin/env bash
# Outcome-based tests for check-gated-tip.sh, against a bare "origin" in a fresh temp dir (no network).
#
# Covers:
#   1. tip is the gated commit -> exit 0, {"ok": true, "sha": <sha>}
#   2. a merge landed after the pin -> exit 1, names the new tip and "re-run ALL jobs"
#   3. the release commit is already on the tip (a failed-jobs re-run) -> exit 1 the same way
#   4. malformed SHA, no such branch, no such remote -> exit 2
#
# Run: bash scripts/tests/test_check_gated_tip.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/check-gated-tip.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required" >&2; exit 2; }

die() { echo "fatal: $*" >&2; exit 2; }
PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

TMP="$(mktemp -d)" || die "mktemp failed"
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
trap cleanup EXIT

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t GIT_CONFIG_NOSYSTEM=1

# land <dir> <file> <message>: a commit of <file> on main, pushed from <dir>/work.
land() {
  printf '%s\n' "$2" > "$1/work/$2" || die "write $2 failed"
  git -C "$1/work" add "$2" || die "add $2 failed"
  git -C "$1/work" commit -qm "$3" || die "commit $3 failed"
  git -C "$1/work" push -q origin HEAD:main || die "push $3 failed"
}

# setup <dir>: a bare origin with one commit on main, and a clone in <dir>/work.
setup() {
  mkdir -p "$1" || die "mkdir $1 failed"
  git init -q --bare -b main "$1/origin.git" || die "init bare failed"
  git clone -q "$1/origin.git" "$1/work" 2>/dev/null || die "clone failed"
  land "$1" a one
}

# run <dir> <args...>: sets OUT, ERR, RC.
run() {
  local dir="$1"; shift
  OUT="$(cd "$dir/work" && bash "$SCRIPT" "$@" 2>"$dir/err")"; RC=$?
  ERR="$(cat "$dir/err")"
}

main() {
  local sha

  setup "$TMP/1"; sha=$(git -C "$TMP/1/work" rev-parse HEAD)
  run "$TMP/1" "$sha"
  if [[ $RC -eq 0 ]] && jq -e --arg s "$sha" '.ok == true and .sha == $s' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "tip is gated: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/2"; sha=$(git -C "$TMP/2/work" rev-parse HEAD)
  land "$TMP/2" b two
  run "$TMP/2" "$sha"
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q "re-run ALL jobs" <<<"$ERR" && grep -q "$(git -C "$TMP/2/work" rev-parse HEAD)" <<<"$ERR"; then pass; else fail "merge after the pin: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/3"; sha=$(git -C "$TMP/3/work" rev-parse HEAD)
  land "$TMP/3" r "chore(release): 1.0.0"
  run "$TMP/3" "$sha"
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q "re-run ALL jobs" <<<"$ERR"; then pass; else fail "release commit on the tip: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/4"
  run "$TMP/4" "not-a-sha"
  if [[ $RC -eq 2 ]] && grep -q "not a full commit SHA" <<<"$ERR"; then pass; else fail "malformed SHA: RC=$RC ERR=$ERR"; fi
  sha=$(git -C "$TMP/4/work" rev-parse HEAD)
  run "$TMP/4" "$sha" origin nobranch
  if [[ $RC -eq 2 ]] && grep -q "no branch nobranch" <<<"$ERR"; then pass; else fail "no such branch: RC=$RC ERR=$ERR"; fi
  run "$TMP/4" "$sha" "$TMP/4/missing.git"
  if [[ $RC -eq 2 ]] && grep -q "could not read" <<<"$ERR"; then pass; else fail "no such remote: RC=$RC ERR=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
