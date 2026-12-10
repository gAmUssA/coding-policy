#!/usr/bin/env bash
# Outcome-based tests for check-gated-tip.sh, against a bare "origin" in a fresh temp dir (no network).
#
# Covers:
#   1. tip is the gated commit -> exit 0, {"ok": true, "sha": <sha>, "tip": <sha>}
#   2. a merge landed after the pin -> exit 0, the tip named in the JSON
#   3. a release commit is on the tip after the pin (a failed-jobs re-run) -> exit 1, "re-run ALL jobs"
#   4. malformed SHA, no such branch or remote, a rewritten branch -> exit 2
#
# Run: bash scripts/tests/test_check_gated_tip.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/check-gated-tip.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT — restore scripts/check-gated-tip.sh and re-run" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required — install it ('brew install jq' or 'apt install jq') and re-run" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required — install git and re-run" >&2; exit 2; }

die() { echo "fatal: $* — check the temporary directory and git setup, then re-run" >&2; exit 2; }
PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

TMP="$(mktemp -d)" || die "mktemp failed"
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
trap cleanup EXIT

export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t GIT_CONFIG_NOSYSTEM=1

# rev <dir> [ref]: the commit of <ref> (default HEAD) in <dir>/work; aborts the run on failure.
rev() {
  local out
  out="$(git -C "$1/work" rev-parse "${2:-HEAD}")" || die "git rev-parse ${2:-HEAD} in $1 failed"
  printf '%s' "$out"
}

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
  ERR="$(cat "$dir/err")" || die "could not read $dir/err"
}

main() {
  local sha

  setup "$TMP/1"; sha="$(rev "$TMP/1")" || exit 2
  run "$TMP/1" "$sha"
  if [[ $RC -eq 0 ]] && jq -e --arg s "$sha" '.ok == true and .sha == $s and .tip == $s' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "tip is gated: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/2"; sha="$(rev "$TMP/2")" || exit 2
  land "$TMP/2" b two
  run "$TMP/2" "$sha"
  local tip2; tip2="$(rev "$TMP/2")" || exit 2
  if [[ $RC -eq 0 ]] && jq -e --arg s "$sha" --arg t "$tip2" '.ok == true and .sha == $s and .tip == $t' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "merge after the pin: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/3"; sha="$(rev "$TMP/3")" || exit 2
  land "$TMP/3" r "chore(release): 1.0.0"
  local n
  for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30; do
    git -C "$TMP/3/work" commit -q --allow-empty -m "later $n" || die "empty commit $n failed"
  done
  git -C "$TMP/3/work" push -q origin HEAD:main || die "push of the later commits failed"
  run "$TMP/3" "$sha"
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q "re-run ALL jobs" <<<"$ERR"; then pass; else fail "release commit on the tip: RC=$RC OUT=$OUT ERR=$ERR"; fi

  setup "$TMP/4"
  run "$TMP/4" "not-a-sha"
  if [[ $RC -eq 2 ]] && grep -q "not a full commit SHA" <<<"$ERR"; then pass; else fail "malformed SHA: RC=$RC ERR=$ERR"; fi
  sha="$(rev "$TMP/4")" || exit 2
  run "$TMP/4" "$sha" origin nobranch
  if [[ $RC -eq 2 ]] && grep -q "could not fetch" <<<"$ERR"; then pass; else fail "no such branch: RC=$RC ERR=$ERR"; fi
  run "$TMP/4" "$sha" "$TMP/4/missing.git"
  if [[ $RC -eq 2 ]] && grep -q "could not fetch" <<<"$ERR"; then pass; else fail "no such remote: RC=$RC ERR=$ERR"; fi

  # the gated commit is no ancestor of the tip (history rewritten) -> exit 2
  setup "$TMP/5"; sha="$(rev "$TMP/5")" || exit 2
  git -C "$TMP/5/work" reset -q --hard HEAD~0 || die "reset failed"
  git -C "$TMP/5/work" commit -q --allow-empty --amend -m rewritten || die "amend failed"
  git -C "$TMP/5/work" push -q -f origin HEAD:main || die "force push failed"
  run "$TMP/5" "$sha"
  if [[ $RC -eq 2 ]] && grep -q "not an ancestor" <<<"$ERR"; then pass; else fail "rewritten branch: RC=$RC OUT=$OUT ERR=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
