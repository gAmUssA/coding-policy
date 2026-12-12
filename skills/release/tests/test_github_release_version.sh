#!/usr/bin/env bash
# Outcome-based tests for github-release-version.sh with a stubbed `gh`.
#
# Covers:
#   1. mixed releases           -> highest vX.Y.Z by number, not by text (v1.10.0 over v1.9.0)
#   2. drafts and odd tags      -> ignored
#   3. no releases              -> {"version":null}
#   4. several pages            -> the pages are joined
#   5. gh fails                 -> exit 1, empty stdout, never "none"
#   6. gh prints a non-list     -> exit 1, empty stdout
#   7. assets missing or not uploaded -> not released
#   8. usage                    -> exit 2
#
# Run: bash skills/release/tests/test_github_release_version.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/github-release-version.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
fatal() { echo "fatal: $1 — check that \$TMPDIR is writable, then rerun" >&2; exit 2; }

# stub <body-file> <exit>: a `gh` that prints the file and exits with the code.
stub() {
  mkdir -p "$TMP/bin" || fatal "cannot create the stub dir"
  printf '#!/usr/bin/env bash\ncat "%s"\nexit %s\n' "$1" "$2" > "$TMP/bin/gh" || fatal "cannot write the stub"
  chmod +x "$TMP/bin/gh" || fatal "cannot chmod the stub"
}

# run <args...> -> OUT, ERR, RC
run() {
  OUT="$(PATH="$TMP/bin:$PATH" bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

body() { printf '%s' "$2" > "$TMP/$1" || fatal "cannot write $1"; }

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT

  body b1 '[{"tag_name":"v1.9.0","draft":false,"assets":[{"state":"uploaded"}]},{"tag_name":"v1.10.0","draft":false,"assets":[{"state":"uploaded"}]},{"tag_name":"v0.2.1","draft":false,"assets":[{"state":"uploaded"}]}]'
  stub "$TMP/b1" 0; run o r
  if [[ $RC -eq 0 ]] && jq -e '.version == "1.10.0"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "highest: RC=$RC OUT=$OUT ERR=$ERR"; fi

  body b2 '[{"tag_name":"v9.9.9","draft":true,"assets":[{"state":"uploaded"}]},{"tag_name":"nightly","draft":false,"assets":[{"state":"uploaded"}]},{"tag_name":"v2.0.0-rc1","draft":false,"assets":[{"state":"uploaded"}]},{"tag_name":"v1.0.0","draft":false,"assets":[{"state":"uploaded"}]}]'
  stub "$TMP/b2" 0; run o r
  if [[ $RC -eq 0 ]] && jq -e '.version == "1.0.0"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "drafts and odd tags: RC=$RC OUT=$OUT"; fi

  body b3 '[]'
  stub "$TMP/b3" 0; run o r
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "none: RC=$RC OUT=$OUT"; fi

  body b4 '[{"tag_name":"v1.0.0","draft":false,"assets":[{"state":"uploaded"}]}][{"tag_name":"v1.1.0","draft":false,"assets":[{"state":"uploaded"}]}]'
  stub "$TMP/b4" 0; run o r
  if [[ $RC -eq 0 ]] && jq -e '.version == "1.1.0"' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "pages: RC=$RC OUT=$OUT"; fi

  body b5 'HTTP 502: bad gateway'
  stub "$TMP/b5" 1; run o r
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q 'could not list releases' <<<"$ERR"; then pass; else fail "gh fails: RC=$RC OUT=$OUT ERR=$ERR"; fi

  body b6 '{"message":"Not Found"}'
  stub "$TMP/b6" 0; run o r
  if [[ $RC -eq 1 && -z "$OUT" ]] && grep -q 'not readable' <<<"$ERR"; then pass; else fail "non-list: RC=$RC OUT=$OUT ERR=$ERR"; fi

  body b7 '[{"tag_name":"v3.0.0","draft":false,"assets":[]},{"tag_name":"v2.9.0","draft":false,"assets":[{"state":"uploaded"},{"state":"starter"}]},{"tag_name":"v2.8.0","draft":false}]'
  stub "$TMP/b7" 0; run o r
  if [[ $RC -eq 0 ]] && jq -e '.version == null' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "incomplete assets: RC=$RC OUT=$OUT"; fi

  run onlyone
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q usage <<<"$ERR"; then pass; else fail "usage: RC=$RC OUT=$OUT ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
