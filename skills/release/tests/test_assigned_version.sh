#!/usr/bin/env bash
# Outcome-based tests for assigned-version.sh.
#
# Covers:
#   1. a release commit after the merge       -> its version
#   2. two release commits                    -> the first (oldest) one
#   3. no release commit in the range         -> {"version":null}
#   4. a similar subject that is not a release -> null
#   5. unreadable range, bad usage            -> exit 1, exit 2
#
# Run: bash skills/release/tests/test_assigned_version.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/assigned-version.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required" >&2; exit 2; }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
fatal() { echo "fatal: $1 — check that \$TMPDIR is writable and git works, then rerun" >&2; exit 2; }

# repo <dir> <subject>...: a repo whose first commit is the merge and whose later commits carry the subjects.
repo() {
  local d="$1" s; shift
  { mkdir -p "$d" && git -C "$d" init -q -b main && git -C "$d" commit -q --allow-empty -m "merge"; } || fatal "cannot init $d"
  git -C "$d" tag merge || fatal "cannot tag merge"
  for s in "$@"; do git -C "$d" commit -q --allow-empty -m "$s" || fatal "cannot commit '$s'"; done
}

# run <args...> -> OUT, ERR, RC
run() { OUT="$(bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?; ERR="$(cat "$TMP/err")"; }

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT

  repo "$TMP/1" "chore(release): 1.2.3"; run merge HEAD "$TMP/1"
  if [[ $RC -eq 0 ]] && jq -e '.version == "1.2.3"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "one release: RC=$RC OUT=$OUT"; fi

  repo "$TMP/2" "chore(release): 1.2.3" "feat: x" "chore(release): 1.2.4"; run merge HEAD "$TMP/2"
  if [[ $RC -eq 0 ]] && jq -e '.version == "1.2.3"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "oldest first: RC=$RC OUT=$OUT"; fi

  repo "$TMP/3" "feat: x"; run merge HEAD "$TMP/3"
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "none: RC=$RC OUT=$OUT"; fi

  repo "$TMP/4" "chore(release): 1.2" "docs: chore(release): 1.2.3" "chore(release): 1.2.3-rc1"; run merge HEAD "$TMP/4"
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "lookalikes: RC=$RC OUT=$OUT"; fi

  # Two merges can precede the first assignment, as on #249 and #250.
  local d="$TMP/overlap"
  repo "$d"
  mkdir "$d/changelog.d" || fatal "fragment directory"
  touch "$d/changelog.d/README.md" "$d/changelog.d/older.md" || fatal "older fragment"
  { git -C "$d" add changelog.d && git -C "$d" commit -qm Older; } || fatal "older merge"
  touch "$d/changelog.d/current.md" || fatal "current fragment"
  { git -C "$d" add changelog.d && git -C "$d" commit -qm Current && git -C "$d" tag current; } || fatal "current merge"
  { git -C "$d" rm -q changelog.d/older.md && git -C "$d" commit -qm "chore(release): 3.14.0"; } || fatal "older release"
  run current HEAD "$d"
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null; then pass
  else fail "pending fragment must not inherit older release: $OUT $ERR"; fi
  { git -C "$d" rm -q changelog.d/current.md && git -C "$d" commit -qm "chore(release): 3.15.0"; } || fatal "current release"
  run current HEAD "$d"
  if [[ $RC -eq 0 ]] && jq -e '.version == "3.15.0"' <<<"$OUT" >/dev/null; then pass
  else fail "expected current fragment release 3.15.0: $OUT $ERR"; fi

  { git -C "$d" commit --allow-empty -qm "No fragment" && git -C "$d" tag none; } || fatal "empty change"
  touch "$d/changelog.d/a.md" "$d/changelog.d/b.md" || fatal "two fragments"
  { git -C "$d" add changelog.d && git -C "$d" commit -qm Both && git -C "$d" tag both; } || fatal "two fragment merge"
  { git -C "$d" rm -q changelog.d/a.md && git -C "$d" commit -qm "chore(release): 3.16.0"; } || fatal "first release"
  { git -C "$d" rm -q changelog.d/b.md && git -C "$d" commit -qm "chore(release): 3.17.0"; } || fatal "second release"
  run none HEAD "$d"
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null; then pass
  else fail "empty change inherited a release: $OUT $ERR"; fi
  run both HEAD "$d"
  if [[ $RC -eq 1 && -z $OUT && $ERR == *"conflicting releases"* ]]; then pass
  else fail "expected conflicting assignments to fail: $OUT $ERR"; fi

  touch "$d/changelog.d/odd\"name.md" || fatal "quoted path"
  { git -C "$d" add changelog.d && git -C "$d" commit -qm Quoted; } || fatal "quoted fragment"
  run HEAD HEAD "$d"
  if [[ $RC -eq 1 && -z $OUT && $ERR == *"quoted fragment"* ]]; then pass
  else fail "expected quoted fragment diagnostic: $OUT $ERR"; fi

  run nosuchref HEAD "$TMP/1"
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q 'cannot read' <<<"$ERR"; then pass; else fail "bad range: RC=$RC OUT=$OUT ERR=$ERR"; fi
  run onlyone
  if [[ $RC -eq 2 ]] && grep -q usage <<<"$ERR"; then pass; else fail "usage: RC=$RC ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
