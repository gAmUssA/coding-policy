#!/usr/bin/env bash
# Outcome-based tests for push-release.sh.
#
# Each case builds a bare "origin" plus a clone in a fresh temp dir; a second
# clone stands in for a merge that lands after the release checkout. No
# network (rules/testing-standards.md Independence).
#
# Covers:
#   1. clean push              -> exit 0, origin/main is the release commit,
#                                 message `chore(release): <v>`, only the
#                                 release paths in it (a stray file stays out)
#   2. non-fast-forward        -> exit 0, the release commit lands on the new tip
#                                 (both commits on origin/main, landed_on_new_tip
#                                 true) while the checkout stays at the gated
#                                 source: HEAD and the working tree untouched
#   3. conflicting merge       -> exit 1, nothing pushed, origin unchanged, no
#                                 cherry-pick left half-done
#   4. nothing staged          -> exit 2
#   5. malformed version       -> exit 2
#
# Run: bash scripts/tests/test_push_release.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/push-release.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required" >&2; exit 2; }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }

# setup <dir>: bare origin with one commit; clone at <dir>/work.
setup() {
  local d="$1"
  mkdir -p "$d/seed/.native-plugin" "$d/seed/.codex-plugin" "$d/seed/changelog.d" || { echo "fatal: mkdir" >&2; exit 2; }
  printf '{\n  "version": "0.8.5"\n}\n' > "$d/seed/.native-plugin/plugin.json"
  printf '{\n  "version": "0.8.5"\n}\n' > "$d/seed/.codex-plugin/plugin.json"
  printf '# Changelog\n\n## 0.8.5 — 2026-10-14\n' > "$d/seed/CHANGELOG.md"
  printf -- '---\nbump: patch\n---\n### Fixed\n\n- a\n' > "$d/seed/changelog.d/a.md"
  printf 'readme\n' > "$d/seed/README.md"
  { git -C "$d/seed" init -q -b main && git -C "$d/seed" add -A && git -C "$d/seed" commit -qm base \
    && git clone -q --bare "$d/seed" "$d/origin.git" && git clone -q "$d/origin.git" "$d/work"; } \
    || { echo "fatal: git setup in $d" >&2; exit 2; }
}

# assemble <work>: the file changes an assembly makes, plus a stray edit.
assemble() {
  printf '{\n  "version": "0.8.6"\n}\n' > "$1/.native-plugin/plugin.json"
  printf '{\n  "version": "0.8.6"\n}\n' > "$1/.codex-plugin/plugin.json"
  printf '# Changelog\n\n## 0.8.6 — 2026-10-15\n\n### Fixed\n\n- a\n\n## 0.8.5 — 2026-10-14\n' > "$1/CHANGELOG.md"
  rm "$1/changelog.d/a.md"
  printf 'stray\n' >> "$1/README.md"
}

# other_merge <dir> <file> <content>: a second clone pushes a commit first.
other_merge() {
  { git clone -q "$1/origin.git" "$1/other" && printf '%s' "$3" > "$1/other/$2" \
    && git -C "$1/other" add -A && git -C "$1/other" commit -qm "merge other" && git -C "$1/other" push -q origin main; } \
    || { echo "fatal: other merge in $1" >&2; exit 2; }
}

run() { OUT="$(cd "$1/work" && bash "$SCRIPT" "$2" 2>"$1/err")"; RC=$?; ERR="$(cat "$1/err")" || { echo "fatal: could not read $1/err" >&2; exit 2; }; }

# g <git args...>: git, aborting the run on failure so a tool failure is never read as an assertion result.
g() {
  local out
  out="$(git "$@")" || { echo "fatal: git $* failed" >&2; exit 2; }
  printf '%s' "$out"
}

main() {
  TMP="$(mktemp -d)" || { echo "fatal: mktemp" >&2; exit 2; }
  trap cleanup EXIT
  local files

  # 1. clean push
  setup "$TMP/1"; assemble "$TMP/1/work"
  run "$TMP/1" 0.8.6
  files="$(g -C "$TMP/1/origin.git" show --name-only --format= main | LC_ALL=C sort | tr '\n' ' ')" || exit 2
  local subj1 main1; subj1="$(g -C "$TMP/1/origin.git" log -1 --format='%s|%an' main)" || exit 2; main1="$(g -C "$TMP/1/origin.git" rev-parse main)" || exit 2
  if [[ $RC -eq 0 && "$subj1" == "chore(release): 0.8.6|github-actions[bot]" \
    && "$files" == ".codex-plugin/plugin.json .native-plugin/plugin.json CHANGELOG.md changelog.d/a.md " ]] \
    && jq -e --arg c "$main1" '.pushed and .landed_on_new_tip == false and .commit == $c' <<<"$OUT" >/dev/null 2>&1; then pass
  else fail "clean push: RC=$RC OUT=$OUT ERR=$ERR files=$files"; fi

  # 1a. an ACR manifest whose version the assembler moved rides in the release commit
  setup "$TMP/1a"
  printf 'schemaVersion: 2\nversion: 0.8.5\n' > "$TMP/1a/seed/agent-plugin.yaml"
  { git -C "$TMP/1a/seed" add -A && git -C "$TMP/1a/seed" commit -qm acr && git -C "$TMP/1a/seed" push -q "$TMP/1a/origin.git" main && git -C "$TMP/1a/work" pull -q; } \
    || { echo "fatal: cannot seed the ACR manifest in $TMP/1a — check git is usable" >&2; exit 2; }
  assemble "$TMP/1a/work"; printf 'schemaVersion: 2\nversion: 0.8.6\n' > "$TMP/1a/work/agent-plugin.yaml"
  run "$TMP/1a" 0.8.6
  files="$(g -C "$TMP/1a/origin.git" show --name-only --format= main | LC_ALL=C sort | tr '\n' ' ')" || exit 2
  if [[ $RC -eq 0 && "$files" == ".codex-plugin/plugin.json .native-plugin/plugin.json CHANGELOG.md agent-plugin.yaml changelog.d/a.md " \
    && "$(g -C "$TMP/1a/origin.git" show main:agent-plugin.yaml)" == $'schemaVersion: 2\nversion: 0.8.6' ]]; then pass
  else fail "acr manifest in the release commit: RC=$RC ERR=$ERR files=$files"; fi

  # 1b. a stray path staged before the run stays out of the release commit
  setup "$TMP/1b"; assemble "$TMP/1b/work"
  printf 'staged stray\n' > "$TMP/1b/work/STRAY.md"; git -C "$TMP/1b/work" add STRAY.md || { echo "fatal: stage stray" >&2; exit 2; }
  run "$TMP/1b" 0.8.6
  files="$(g -C "$TMP/1b/origin.git" show --name-only --format= main | LC_ALL=C sort | tr '\n' ' ')" || exit 2
  if [[ $RC -eq 0 && "$files" == ".codex-plugin/plugin.json .native-plugin/plugin.json CHANGELOG.md changelog.d/a.md " && -f "$TMP/1b/work/STRAY.md" ]]; then pass
  else fail "pre-staged stray: RC=$RC files=$files ERR=$ERR"; fi

  # 2. non-fast-forward -> the release commit lands on the new tip; the checkout is never moved
  setup "$TMP/2"; other_merge "$TMP/2" changelog.d/b.md $'---\nbump: minor\n---\n### Added\n\n- b\n'; assemble "$TMP/2/work"
  local base2 log2 main2 head2 parent2
  base2="$(g -C "$TMP/2/work" rev-parse HEAD)" || exit 2
  run "$TMP/2" 0.8.6
  log2="$(g -C "$TMP/2/origin.git" log -2 --format=%s main | tr '\n' '|')" || exit 2
  main2="$(g -C "$TMP/2/origin.git" rev-parse main)" || exit 2
  head2="$(g -C "$TMP/2/work" log -1 --format=%s)" || exit 2
  parent2="$(g -C "$TMP/2/work" rev-parse HEAD~1)" || exit 2
  if [[ $RC -eq 0 && "$log2" == "chore(release): 0.8.6|merge other" && "$head2" == "chore(release): 0.8.6" && "$parent2" == "$base2" && ! -e "$TMP/2/work/changelog.d/b.md" ]] \
    && jq -e --arg c "$main2" '.landed_on_new_tip == true and .commit == $c' <<<"$OUT" >/dev/null 2>&1; then pass
  else fail "non-ff: RC=$RC OUT=$OUT log=$log2 ERR=$ERR"; fi

  # 3. a merge that touches a release file -> refused, nothing pushed, origin unchanged
  setup "$TMP/3"; other_merge "$TMP/3" CHANGELOG.md $'# Changelog\n\n## 0.9.0 — 2026-10-15\n'; assemble "$TMP/3/work"
  local before after3 head3 trees3
  before="$(g -C "$TMP/3/origin.git" rev-parse main)" || exit 2
  run "$TMP/3" 0.8.6
  after3="$(g -C "$TMP/3/origin.git" rev-parse main)" || exit 2
  head3="$(g -C "$TMP/3/work" log -1 --format=%s)" || exit 2
  trees3="$(g -C "$TMP/3/work" worktree list | grep -c .)" || exit 2
  if [[ $RC -eq 1 && -z "$OUT" && "$after3" == "$before" && "$head3" == "chore(release): 0.8.6" && "$trees3" == 1 ]] \
    && grep -q 're-run ALL jobs' <<<"$ERR"; then pass
  else fail "conflict: RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 4. nothing staged -> exit 2
  setup "$TMP/4"
  run "$TMP/4" 0.8.6
  if [[ $RC -eq 2 ]] && grep -q 'nothing staged' <<<"$ERR"; then pass; else fail "nothing staged: RC=$RC ERR=$ERR"; fi

  # 5. malformed version -> exit 2
  setup "$TMP/5"; assemble "$TMP/5/work"
  run "$TMP/5" v0.8.6
  if [[ $RC -eq 2 ]]; then pass; else fail "bad version: RC=$RC ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
