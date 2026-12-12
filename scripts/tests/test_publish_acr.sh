#!/usr/bin/env bash
# Outcome-based tests for publish-acr.sh.
#
# Each case builds a throwaway repo with a bare "origin", an agent-plugin.yaml
# and a CHANGELOG, plus stubbed `acr` and `gh` on PATH. The `acr` stub logs its
# arguments; the `gh` stub answers the release list.
#
# Covers:
#   1. fresh release                    -> annotated tag with the CHANGELOG notes pushed, acr publish ran
#   2. version already released         -> published false, nothing tagged, acr not run
#   3. dirty worktree                   -> exit 1, nothing tagged
#   4. re-run, tag already at HEAD      -> acr publish runs again, tag not recreated
#   5. remote tag at another commit     -> exit 1, acr not run
#   6. another tag at HEAD              -> exit 1
#   7. acr publish fails                -> exit 1, tag remains, actionable stderr
#   8. --dry-run                        -> acr validate only, nothing tagged
#   8b. --check, version released / unreleased  -> publish false / true, nothing tagged or run
#   8d. HEAD is not the release commit           -> --check false; publish exits 1, nothing tagged
#   9. release list unreadable          -> exit 1, nothing tagged, acr not run
#   9b. git cannot read the local tag   -> exit 1, nothing tagged, acr not run
#  10. two version lines, bad usage     -> exit 1 / exit 2
#
# Run: bash scripts/tests/test_publish_acr.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/publish-acr.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }
command -v git >/dev/null 2>&1 || { echo "fatal: git required" >&2; exit 2; }

# Hermetic git: no user/system config.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.com GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@example.com

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
fatal() { echo "fatal: $1 — check that \$TMPDIR is writable and git works, then rerun" >&2; exit 2; }

# repo <dir> [releases-json] [acr-exit]: a repo at version 1.2.3 with a bare origin and stubs in <dir>/bin.
repo() {
  local d="$1" rel="${2:-[]}" acrx="${3:-0}"
  mkdir -p "$d/work" "$d/bin" || fatal "cannot create $d"
  git init -q --bare "$d/origin.git" || fatal "cannot init the bare origin"
  git -C "$d/work" init -q -b main || fatal "cannot init $d/work"
  git -C "$d/work" remote add origin "$d/origin.git" || fatal "cannot add the remote"
  printf 'schemaVersion: 2\nname: acme/demo\nversion: 1.2.3\n' > "$d/work/agent-plugin.yaml" || fatal "write manifest"
  printf '# Changelog\n\n## 1.2.3 — 2026-12-01\n\n### Fixed\n\n- a fix\n\n## 1.2.2 — 2026-11-01\n\n### Fixed\n\n- older\n' > "$d/work/CHANGELOG.md" || fatal "write changelog"
  { git -C "$d/work" add -A && git -C "$d/work" commit -q -m "chore(release): 1.2.3" && git -C "$d/work" push -q origin main; } || fatal "cannot commit and push"
  printf '#!/usr/bin/env bash\necho "$*" >> "%s/acr.log"\nexit %s\n' "$d" "$acrx" > "$d/bin/acr" || fatal "write acr stub"
  printf '%s' "$rel" > "$d/rel.json" || fatal "write releases"
  # shellcheck disable=SC2016  # ${GH_EXIT:-0} must expand when the stub runs, not here
  printf '#!/usr/bin/env bash\ncat "%s/rel.json"\nexit ${GH_EXIT:-0}\n' "$d" > "$d/bin/gh" || fatal "write gh stub"
  chmod +x "$d/bin/acr" "$d/bin/gh" || fatal "chmod stubs"
}

# run <dir> <args...> -> OUT, ERR, RC   (runs inside <dir>/work)
run() {
  local d="$1"; shift
  OUT="$(cd "$d/work" && PATH="$d/bin:$PATH" bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}
acr_log() { if [[ -f "$1/acr.log" ]]; then cat "$1/acr.log"; fi; }
remote_has() { git -C "$1/origin.git" rev-parse -q --verify "refs/tags/$2" >/dev/null 2>&1; }

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT

  repo "$TMP/1"; run "$TMP/1" acme demo
  local msg; msg="$(git -C "$TMP/1/work" tag -l --format='%(contents)' v1.2.3 2>/dev/null)"
  if [[ $RC -eq 0 ]] && jq -e '.published == true and .tag == "v1.2.3"' <<<"$OUT" >/dev/null 2>&1 \
    && remote_has "$TMP/1" v1.2.3 && grep -q 'publish' <<<"$(acr_log "$TMP/1")" \
    && grep -q '### Fixed' <<<"$msg" && grep -q 'a fix' <<<"$msg" && ! grep -q older <<<"$msg"; then pass; else fail "fresh: RC=$RC OUT=$OUT ERR=$ERR LOG=$(acr_log "$TMP/1") MSG=$msg"; fi

  repo "$TMP/2" '[{"tag_name":"v1.2.3","draft":false,"assets":[{"state":"uploaded"}]}]'; run "$TMP/2" acme demo
  if [[ $RC -eq 0 ]] && jq -e '.published == false and (.reason | test("already released"))' <<<"$OUT" >/dev/null 2>&1 \
    && ! remote_has "$TMP/2" v1.2.3 && [[ -z "$(acr_log "$TMP/2")" ]]; then pass; else fail "already released: RC=$RC OUT=$OUT"; fi

  repo "$TMP/3"; printf 'x\n' > "$TMP/3/work/stray.txt" || fatal "write stray"; run "$TMP/3" acme demo
  if [[ $RC -eq 1 && -z "$(git -C "$TMP/3/work" tag)" ]] && grep -q 'not clean' <<<"$ERR"; then pass; else fail "dirty: RC=$RC ERR=$ERR"; fi

  repo "$TMP/4"; run "$TMP/4" acme demo; rm -f "$TMP/4/acr.log"; run "$TMP/4" acme demo
  if [[ $RC -eq 0 ]] && jq -e '.published == true' <<<"$OUT" >/dev/null 2>&1 && [[ "$(git -C "$TMP/4/work" tag | wc -l | tr -d ' ')" == 1 ]] \
    && grep -q 'publish' <<<"$(acr_log "$TMP/4")"; then pass; else fail "re-run: RC=$RC OUT=$OUT ERR=$ERR"; fi

  repo "$TMP/5"
  if ! { git -C "$TMP/5/work" commit -q --allow-empty -m "chore(release): 1.2.3" && git -C "$TMP/5/work" tag v1.2.3 HEAD~1 \
    && git -C "$TMP/5/work" push -q origin v1.2.3 && git -C "$TMP/5/work" tag -d v1.2.3 >/dev/null; }; then fatal "fixture 5"; fi
  run "$TMP/5" acme demo
  if [[ $RC -eq 1 && -z "$(acr_log "$TMP/5")" ]] && grep -q 'remote tag v1.2.3 points at another commit' <<<"$ERR"; then pass; else fail "remote tag elsewhere: RC=$RC ERR=$ERR"; fi

  repo "$TMP/6"; git -C "$TMP/6/work" tag stray-tag || fatal "fixture 6"; run "$TMP/6" acme demo
  if [[ $RC -eq 1 && -z "$(acr_log "$TMP/6")" ]] && grep -q 'not v1.2.3' <<<"$ERR"; then pass; else fail "stray tag: RC=$RC ERR=$ERR"; fi

  repo "$TMP/7" '[]' 3; run "$TMP/7" acme demo
  if [[ $RC -eq 1 ]] && grep -q 'acr publish failed' <<<"$ERR" && remote_has "$TMP/7" v1.2.3; then pass; else fail "acr fails: RC=$RC ERR=$ERR"; fi

  repo "$TMP/9b"
  real_git=$(command -v git) || fatal "git path"
  # shellcheck disable=SC2016 # the stub script body must reach the file unexpanded
  printf '#!/usr/bin/env bash\nif [[ "${1:-}" == for-each-ref ]]; then echo "fatal: simulated failure" >&2; exit 128; fi\nexec "%s" "$@"\n' "$real_git" > "$TMP/9b/bin/git" || fatal "git stub"
  chmod +x "$TMP/9b/bin/git" || fatal "chmod git stub"
  run "$TMP/9b" acme demo
  if [[ $RC -eq 1 && -z "$(acr_log "$TMP/9b")" ]] && grep -q 'cannot read local tag v1.2.3' <<<"$ERR" && ! remote_has "$TMP/9b" v1.2.3; then pass; else fail "git tag read fails: RC=$RC ERR=$ERR"; fi

  repo "$TMP/8"; run "$TMP/8" acme demo --dry-run
  if [[ $RC -eq 0 ]] && jq -e '.published == false' <<<"$OUT" >/dev/null 2>&1 && [[ -z "$(git -C "$TMP/8/work" tag)" ]] \
    && [[ "$(acr_log "$TMP/8")" == "validate ." ]]; then pass; else fail "dry run: RC=$RC OUT=$OUT LOG=$(acr_log "$TMP/8")"; fi

  repo "$TMP/8b" '[{"tag_name":"v1.2.3","draft":false,"assets":[{"state":"uploaded"}]}]'; run "$TMP/8b" acme demo --check
  if [[ $RC -eq 0 ]] && jq -e '.publish == false' <<<"$OUT" >/dev/null 2>&1 && [[ -z "$(git -C "$TMP/8b/work" tag)" && -z "$(acr_log "$TMP/8b")" ]]; then pass; else fail "check released: RC=$RC OUT=$OUT"; fi
  repo "$TMP/8c" '[{"tag_name":"v1.2.2","draft":false,"assets":[{"state":"uploaded"}]}]'; run "$TMP/8c" acme demo --check
  if [[ $RC -eq 0 ]] && jq -e '.publish == true' <<<"$OUT" >/dev/null 2>&1 && [[ -z "$(git -C "$TMP/8c/work" tag)" && -z "$(acr_log "$TMP/8c")" ]]; then pass; else fail "check unreleased: RC=$RC OUT=$OUT"; fi

  repo "$TMP/8d"; git -C "$TMP/8d/work" commit -q --allow-empty -m "feat: later merge" || fatal "fixture 8d"
  run "$TMP/8d" acme demo --check
  if [[ $RC -eq 0 ]] && jq -e '.publish == false and (.reason | test("not the release commit"))' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "check not release commit: RC=$RC OUT=$OUT"; fi
  run "$TMP/8d" acme demo
  if [[ $RC -eq 1 && -z "$(git -C "$TMP/8d/work" tag)" && -z "$(acr_log "$TMP/8d")" ]] && grep -q 'HEAD is not the' <<<"$ERR"; then pass; else fail "publish not release commit: RC=$RC ERR=$ERR"; fi

  repo "$TMP/9"; GH_EXIT=1 run "$TMP/9" acme demo
  if [[ $RC -eq 1 && -z "$(git -C "$TMP/9/work" tag)" && -z "$(acr_log "$TMP/9")" ]] && grep -q 'cannot read the published releases' <<<"$ERR"; then pass; else fail "release list: RC=$RC ERR=$ERR"; fi

  repo "$TMP/10"; printf 'version: 1.2.3\nversion: 1.2.4\n' > "$TMP/10/work/agent-plugin.yaml"; run "$TMP/10" acme demo
  if [[ $RC -eq 1 ]] && grep -q "exactly one top-level 'version:'" <<<"$ERR"; then pass; else fail "two versions: RC=$RC ERR=$ERR"; fi
  run "$TMP/10" onlyone
  if [[ $RC -eq 2 ]] && grep -q usage <<<"$ERR"; then pass; else fail "usage: RC=$RC ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
