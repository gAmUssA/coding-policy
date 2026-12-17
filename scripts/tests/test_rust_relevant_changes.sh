#!/usr/bin/env bash
# Outcome-based tests for rust-relevant-changes.sh.
#
# Each case builds a throwaway repo with a base commit and a head commit, then
# asks whether the head's changes touch a Rust input.
#
# Covers:
#   1. a crate source file changed              -> rust true, the file listed
#   2. only docs, beans, fragments, evals, rules -> rust false
#   3. a rex-teamlead skill document changed    -> rust true
#   4. the rust-checks action changed           -> rust true
#   5. tests.yml changed                        -> rust true
#   6. a script and the plugin manifest          -> rust true (outside the skip list)
#   6b. a crate file renamed out of the crate   -> rust true (the source path counts)
#   6c. hooks/ and the two guard scripts          -> rust true
#   6e. --github-output                          -> rust=true / rust=false lines
#   7. --always                                 -> rust true
#   8. unreadable base ref                      -> rust true with a warning (never a skip)
#   9. usage error                              -> exit 2
#
# Run: bash scripts/tests/test_rust_relevant_changes.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/rust-relevant-changes.sh"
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

# repo <dir> <path>...: a repo whose base commit is empty and whose head commit adds each path.
repo() {
  local d="$1" p; shift
  { mkdir -p "$d" && git -C "$d" init -q -b main && git -C "$d" commit -q --allow-empty -m base; } || fatal "cannot init $d"
  git -C "$d" tag base || fatal "cannot tag base in $d"
  for p in "$@"; do
    { mkdir -p "$d/$(dirname "$p")" && printf 'x\n' > "$d/$p"; } || fatal "cannot write $p"
  done
  { git -C "$d" add -A && git -C "$d" commit -q -m head; } || fatal "cannot commit head in $d"
}

# run <args...> -> OUT, ERR, RC
run() {
  OUT="$(bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT

  repo "$TMP/1" skills/rex-teamlead/rexlead/src/main.rs README.md; run base HEAD "$TMP/1"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true and .files == ["skills/rex-teamlead/rexlead/src/main.rs"]' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "crate file: RC=$RC OUT=$OUT"; fi

  repo "$TMP/2" README.md rules/boy-scout.md docs/adr/0001-x.md .beans/b.md changelog.d/x.md evals/s/c.json; run base HEAD "$TMP/2"
  if [[ $RC -eq 0 ]] && jq -e '.rust == false and .files == []' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "docs only: RC=$RC OUT=$OUT"; fi

  repo "$TMP/3" skills/rex-teamlead/SKILL.md; run base HEAD "$TMP/3"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "skill doc: RC=$RC OUT=$OUT"; fi

  repo "$TMP/4" .github/actions/rust-checks/action.yml; run base HEAD "$TMP/4"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "action: RC=$RC OUT=$OUT"; fi

  repo "$TMP/5" .github/workflows/tests.yml; run base HEAD "$TMP/5"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "tests.yml: RC=$RC OUT=$OUT"; fi

  # anything outside the skip list runs the jobs: a script, a workflow, a manifest
  repo "$TMP/6" scripts/check-rules-budget.sh .native-plugin/plugin.json; run base HEAD "$TMP/6"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true and (.files | length == 2)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "path outside the skip list: RC=$RC OUT=$OUT"; fi

  # a rename out of the crate lists the source path too (rename detection off)
  repo "$TMP/6b" skills/rex-teamlead/rexlead/src/foo.rs
  if ! { git -C "$TMP/6b" mv skills/rex-teamlead/rexlead/src/foo.rs docs-foo.rs && git -C "$TMP/6b" commit -q -m move; }; then fatal "fixture 6b"; fi
  run HEAD~1 HEAD "$TMP/6b"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true and (.files | index("skills/rex-teamlead/rexlead/src/foo.rs") != null)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "rename out: RC=$RC OUT=$OUT"; fi

  run --always
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "--always: RC=$RC OUT=$OUT"; fi

  repo "$TMP/8" README.md; run no-such-ref HEAD "$TMP/8"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1 && grep -q 'running the Rust jobs' <<<"$ERR"; then pass; else fail "unreadable base: RC=$RC OUT=$OUT ERR=$ERR"; fi

  # hooks and the two guard scripts are Rust inputs
  repo "$TMP/6c" hooks/rex-team-stop.sh; run base HEAD "$TMP/6c"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "hooks: RC=$RC OUT=$OUT"; fi
  repo "$TMP/6d" scripts/check-rust-suite.sh scripts/rust-relevant-changes.sh; run base HEAD "$TMP/6d"
  if [[ $RC -eq 0 ]] && jq -e '.rust == true and (.files | length == 2)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "guard scripts: RC=$RC OUT=$OUT"; fi

  # --github-output: the line a workflow appends to $GITHUB_OUTPUT, for both answers
  run base HEAD "$TMP/2" --github-output
  if [[ $RC -eq 0 && "$OUT" == "rust=false" ]]; then pass; else fail "github-output false: RC=$RC OUT=$OUT ERR=$ERR"; fi
  run base HEAD "$TMP/1" --github-output
  if [[ $RC -eq 0 && "$OUT" == "rust=true" ]]; then pass; else fail "github-output true: RC=$RC OUT=$OUT ERR=$ERR"; fi
  run --always --github-output
  if [[ $RC -eq 0 && "$OUT" == "rust=true" ]]; then pass; else fail "github-output always: RC=$RC OUT=$OUT ERR=$ERR"; fi

  run onlyone
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q 'usage' <<<"$ERR"; then pass; else fail "usage: RC=$RC OUT=$OUT ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
