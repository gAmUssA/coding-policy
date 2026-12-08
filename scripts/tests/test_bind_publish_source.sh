#!/usr/bin/env bash
# Outcome-based tests for bind-publish-source.sh, each on a fresh repository
# in a temp dir (no network).
#
# Covers:
#   1. HEAD is the validated commit                     -> validated
#   2. A re-run after the release was pushed: HEAD is one release commit on
#      the validated commit -> released; the re-run's assembly finds no
#      fragment and publishes the committed version
#   3. HEAD is a merge's commit on the validated commit  -> moved, stderr says so
#   4. A release commit that also changes another file   -> moved
#   5. A release commit two commits past the validated one -> moved
#   6. No argument, or a commit git cannot resolve       -> exit 2
#
# Run: bash scripts/tests/test_bind_publish_source.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPTS="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)" || { echo "fatal: cannot resolve scripts/" >&2; exit 2; }
SCRIPT="$SCRIPTS/bind-publish-source.sh"
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
die() { echo "fatal: $*" >&2; exit 2; }

# setup <dir>: a repository at a validated commit holding one pending fragment.
setup() {
  mkdir -p "$1/.tessl-plugin" "$1/.codex-plugin" "$1/changelog.d" || die "mkdir $1"
  printf '{\n  "name": "w/p",\n  "version": "0.8.5"\n}\n' > "$1/.tessl-plugin/plugin.json" || die "write manifest"
  printf '{\n  "version": "0.8.5"\n}\n' > "$1/.codex-plugin/plugin.json" || die "write manifest"
  printf '# Changelog\n\n## 0.8.5 — 2026-10-14\n' > "$1/CHANGELOG.md" || die "write CHANGELOG"
  printf -- '---\nbump: patch\n---\n### Fixed\n\n- a\n' > "$1/changelog.d/a.md" || die "write fragment"
  printf 'readme\n' > "$1/README.md" || die "write README"
  { git -C "$1" init -q -b main && git -C "$1" add -A && git -C "$1" commit -qm base; } || die "git setup in $1"
}

commit_all() { # <dir> <message>
  { git -C "$1" add -A && git -C "$1" commit -qm "$2"; } || die "commit in $1"
}

run() { OUT="$(cd "$1" && bash "$SCRIPT" "$2" 2>"$1.err")"; RC=$?; ERR="$(cat "$1.err")"; }

binding() { jq -r .binding <<<"$OUT" 2>/dev/null; }

main() {
  TMP="$(mktemp -d)" || die "mktemp"
  trap cleanup EXIT
  local v registry assembled

  # 1. HEAD is the validated commit
  setup "$TMP/1"; v=$(git -C "$TMP/1" rev-parse HEAD) || die "rev-parse"
  run "$TMP/1" "$v"
  if [[ $RC -eq 0 && "$(binding)" == validated && -z "$ERR" ]]; then pass; else fail "validated: RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 2. a re-run after this run's push: released, and the re-run publishes the committed version
  setup "$TMP/2"; v=$(git -C "$TMP/2" rev-parse HEAD) || die "rev-parse"
  registry="$TMP/registry.sh"
  { printf '#!/bin/sh\necho %s\n' "'{\"version\":\"0.8.5\"}'" > "$registry" && chmod +x "$registry"; } || die "fake registry"
  assembled="$(bash "$SCRIPTS/assemble-release.sh" --root "$TMP/2" --date 2026-10-15 --registry-cmd "$registry" 2>"$TMP/2.assemble")" \
    || die "the first assembly failed: $(cat "$TMP/2.assemble")"
  commit_all "$TMP/2" "chore(release): 0.8.6"
  run "$TMP/2" "$v"
  assembled="$(bash "$SCRIPTS/assemble-release.sh" --root "$TMP/2" --date 2026-10-16 --registry-cmd "$registry" 2>"$TMP/2.assemble")" \
    || die "the re-run's assembly failed: $(cat "$TMP/2.assemble")"
  if [[ $RC -eq 0 && "$(binding)" == released ]] \
    && jq -e '.assembled == false and .version == "0.8.6" and .publish == true' <<<"$assembled" >/dev/null 2>&1; then pass
  else fail "released: RC=$RC OUT=$OUT ERR=$ERR assembled=$assembled"; fi

  # 3. a merge landed on the validated commit
  setup "$TMP/3"; v=$(git -C "$TMP/3" rev-parse HEAD) || die "rev-parse"
  printf 'merged\n' >> "$TMP/3/README.md" || die "edit"; commit_all "$TMP/3" "merge other"
  run "$TMP/3" "$v"
  if [[ $RC -eq 0 && "$(binding)" == moved ]] && grep -q 'queued for' <<<"$ERR"; then pass; else fail "merge: RC=$RC OUT=$OUT ERR=$ERR"; fi

  # 4. a "release" commit that also changes source
  setup "$TMP/4"; v=$(git -C "$TMP/4" rev-parse HEAD) || die "rev-parse"
  { rm "$TMP/4/changelog.d/a.md" && printf 'sneaked\n' >> "$TMP/4/README.md"; } || die "edit"
  commit_all "$TMP/4" "chore(release): 0.8.6"
  run "$TMP/4" "$v"
  if [[ $RC -eq 0 && "$(binding)" == moved ]]; then pass; else fail "release plus source: RC=$RC OUT=$OUT"; fi

  # 5. a release commit on a merge that followed the validated commit
  setup "$TMP/5"; v=$(git -C "$TMP/5" rev-parse HEAD) || die "rev-parse"
  printf 'merged\n' >> "$TMP/5/README.md" || die "edit"; commit_all "$TMP/5" "merge other"
  rm "$TMP/5/changelog.d/a.md" || die "edit"; commit_all "$TMP/5" "chore(release): 0.8.6"
  run "$TMP/5" "$v"
  if [[ $RC -eq 0 && "$(binding)" == moved ]]; then pass; else fail "two past: RC=$RC OUT=$OUT"; fi

  # 6. usage
  run "$TMP/1" ""
  local empty=$RC
  OUT="$(cd "$TMP/1" && bash "$SCRIPT" 2>/dev/null)"; RC=$?
  local none=$RC
  run "$TMP/1" "0000000000000000000000000000000000000000"
  if [[ $empty -eq 2 && $none -eq 2 && $RC -eq 2 && -z "$OUT" ]]; then pass; else fail "usage: empty=$empty none=$none unknown=$RC OUT=$OUT"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
