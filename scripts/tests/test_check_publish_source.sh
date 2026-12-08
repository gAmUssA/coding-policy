#!/usr/bin/env bash
# Outcome-based tests for check-publish-source.sh, run against real git and
# the real scripts/push-release.sh: a bare "origin", the publish run's clone,
# and a second clone standing in for a merge that lands mid-run.
#
# Covers:
#   1. nothing assembled           -> HEAD is the validated commit: bound
#   2. release pushed cleanly      -> HEAD is its release commit: bound
#   3. main advanced, push retried -> the rebased release holds an
#                                     unvalidated merge: not bound, exit 1
#   4. usage                       -> no argument or an unknown commit: exit 2
#
# Run: bash scripts/tests/test_check_publish_source.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPTS="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CHECK="$SCRIPTS/check-publish-source.sh"
[[ -f "$CHECK" && -f "$SCRIPTS/push-release.sh" ]] || { echo "fatal: scripts not found under $SCRIPTS" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required" >&2; exit 2; }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }

# setup <dir>: bare origin with one commit; the run's clone at <dir>/work.
setup() {
  local d="$1"
  mkdir -p "$d/seed/.tessl-plugin" "$d/seed/.codex-plugin" "$d/seed/changelog.d" "$d/seed/skills" || die "mkdir $d"
  printf '{\n  "version": "1.0.0"\n}\n' > "$d/seed/.tessl-plugin/plugin.json"
  printf '{\n  "version": "1.0.0"\n}\n' > "$d/seed/.codex-plugin/plugin.json"
  printf '# Changelog\n' > "$d/seed/CHANGELOG.md"
  printf -- '---\nbump: patch\n---\n### Fixed\n\n- a\n' > "$d/seed/changelog.d/a.md"
  printf 'one\n' > "$d/seed/skills/a.sh"
  { git -C "$d/seed" init -q -b main && git -C "$d/seed" add -A && git -C "$d/seed" commit -qm base \
    && git clone -q --bare "$d/seed" "$d/origin.git" && git clone -q "$d/origin.git" "$d/work"; } || die "git setup in $d"
}

# assemble <work>: the file changes scripts/assemble-release.sh makes.
assemble() {
  printf '{\n  "version": "1.0.1"\n}\n' > "$1/.tessl-plugin/plugin.json"
  printf '{\n  "version": "1.0.1"\n}\n' > "$1/.codex-plugin/plugin.json"
  printf '# Changelog\n\n## 1.0.1\n' > "$1/CHANGELOG.md"
  rm "$1/changelog.d/a.md" || die "rm fragment"
}

# check <work> <validated>; sets OUT, ERR, RC.
check() { OUT="$(cd "$1" && bash "$CHECK" "$2" 2>"$TMP/err")"; RC=$?; ERR="$(cat "$TMP/err")"; }

main() {
  TMP="$(mktemp -d)" || die "mktemp failed"
  trap cleanup EXIT
  local work validated

  setup "$TMP/1"; work="$TMP/1/work"; validated="$(git -C "$work" rev-parse HEAD)"
  check "$work" "$validated"
  if [[ $RC -eq 0 ]] && jq -e --arg v "$validated" '.bound and .head == $v' <<<"$OUT" >/dev/null; then
    pass; else fail "nothing assembled: expected bound, got rc=$RC out=$OUT err=$ERR"; fi

  setup "$TMP/2"; work="$TMP/2/work"; validated="$(git -C "$work" rev-parse HEAD)"
  assemble "$work"
  (cd "$work" && bash "$SCRIPTS/push-release.sh" 1.0.1 >/dev/null 2>&1) || die "clean push-release failed"
  check "$work" "$validated"
  if [[ $RC -eq 0 ]] && jq -e '.bound' <<<"$OUT" >/dev/null; then
    pass; else fail "clean release: expected bound, got rc=$RC out=$OUT err=$ERR"; fi

  setup "$TMP/3"; work="$TMP/3/work"; validated="$(git -C "$work" rev-parse HEAD)"
  { git clone -q "$TMP/3/origin.git" "$TMP/3/other" && printf 'two\n' > "$TMP/3/other/skills/a.sh" \
    && git -C "$TMP/3/other" commit -qam "merge other" && git -C "$TMP/3/other" push -q origin main; } || die "other merge"
  assemble "$work"
  local pushed
  pushed="$(cd "$work" && bash "$SCRIPTS/push-release.sh" 1.0.1 2>/dev/null)" || die "retried push-release failed"
  jq -e '.retried' <<<"$pushed" >/dev/null || die "push-release did not retry: $pushed"
  check "$work" "$validated"
  if [[ $RC -eq 1 && "$ERR" == *"main advanced while this run validated"* ]] && jq -e '.bound == false' <<<"$OUT" >/dev/null; then
    pass; else fail "main advanced: expected not bound, got rc=$RC out=$OUT err=$ERR"; fi

  local bad=0
  check "$TMP/1/work" ""; [[ $RC -eq 2 ]] || bad=1
  OUT="$(cd "$TMP/1/work" && bash "$CHECK" 2>/dev/null)"; RC=$?; [[ $RC -eq 2 && -z "$OUT" ]] || bad=1
  check "$TMP/1/work" 0000000000000000000000000000000000000000; [[ $RC -eq 2 ]] || bad=1
  if (( bad == 0 )); then pass; else fail "usage: expected exit 2 without a resolvable commit"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
