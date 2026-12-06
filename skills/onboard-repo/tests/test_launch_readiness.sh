#!/usr/bin/env bash
# Outcome tests for templates/launch-readiness.sh, run through its CLI entry
# point against fixture sites built in a throwaway directory — no network.
#
# Covers:
#   1. a complete site passes: exit 0, no findings.
#   2. a bare page is rejected: exit 1, every error id reported.
#   3. warnings alone never fail the run: exit 0 with warnings counted.
#   4. a tag split across lines is read; an empty <title> is not a title.
#   5. a fragment with no <html> tag is not a page; a site of only fragments has no verdict (exit 2).
#   6. a debugger statement in a script fails; console.log only warns.
#   7. no argument, a missing root, an empty root: exit 2.
#
# Run: bash skills/onboard-repo/tests/test_launch_readiness.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SKILL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCRIPT="${SKILL_DIR}/templates/launch-readiness.sh"
[[ -f "$SCRIPT" ]] || { echo "fatal: launch-readiness.sh not found at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && { ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; }; return 0; }

PAGE='<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Hello</title><meta name="description" content="A page">
<link rel="canonical" href="https://example.test/"><link rel="icon" href="/i.png">
<meta property="og:title" content="Hello"><meta property="og:description" content="A page">
</head><body></body></html>'

complete_site() { # <dir>
  mkdir -p "$1" && printf '%s\n' "$PAGE" > "$1/index.html" && : > "$1/robots.txt" && : > "$1/sitemap.xml" && : > "$1/404.html"
}
run() { OUT="$(bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?; ERR="$(cat "$TMP/err")"; }
ids() { jq -r '[.findings[].id] | sort | join(",")' <<<"$OUT"; }

main() {
  TMP="$(mktemp -d)" || { echo "fatal: mktemp" >&2; exit 2; }
  trap cleanup EXIT

  # 1. accept: a complete site
  complete_site "$TMP/good"; run "$TMP/good"
  if [[ $RC -eq 0 && "$(jq -c '.summary' <<<"$OUT")" == '{"errors":0,"warnings":0}' && "$(jq '.documents' <<<"$OUT")" == 1 ]]; then pass; else fail "complete site: RC=$RC OUT=$OUT"; fi

  # 2. reject: a bare page names every error
  mkdir -p "$TMP/bare"; printf '<html><head></head><body></body></html>\n' > "$TMP/bare/index.html"; run "$TMP/bare"
  errs="$(jq -r '[.findings[] | select(.severity == "error") | .id] | sort | join(",")' <<<"$OUT")"
  if [[ $RC -eq 1 && "$errs" == "lang,title,viewport" ]]; then pass; else fail "bare page: RC=$RC errors=$errs"; fi

  # 3. warnings alone pass
  complete_site "$TMP/warn"; rm "$TMP/warn/robots.txt" "$TMP/warn/sitemap.xml"; run "$TMP/warn"
  if [[ $RC -eq 0 && "$(ids)" == "robots_txt,sitemap" && "$(jq '.summary.warnings' <<<"$OUT")" == 2 ]]; then pass; else fail "warnings only: RC=$RC ids=$(ids)"; fi

  # 4. a split tag is read; an empty title is missing
  complete_site "$TMP/split"
  printf '<html\n  lang="en"><head><meta\n name="viewport"\n content="width=device-width"><title>   </title></head></html>\n' > "$TMP/split/index.html"; run "$TMP/split"
  errs="$(jq -r '[.findings[] | select(.severity == "error") | .id] | join(",")' <<<"$OUT")"
  if [[ $RC -eq 1 && "$errs" == "title" ]]; then pass; else fail "split tag / empty title: RC=$RC errors=$errs"; fi

  # 5. fragments are not pages
  complete_site "$TMP/frag"; printf '<nav>menu</nav>\n' > "$TMP/frag/nav.html"; run "$TMP/frag"
  frag_ok=0; [[ $RC -eq 0 && "$(jq '.documents' <<<"$OUT")" == 1 ]] && frag_ok=1
  mkdir -p "$TMP/onlyfrag"; printf '<nav>menu</nav>\n' > "$TMP/onlyfrag/nav.html"; run "$TMP/onlyfrag"
  if [[ $frag_ok -eq 1 && $RC -eq 2 && -z "$OUT" ]] && grep -q 'no HTML document' <<<"$ERR"; then pass; else fail "fragments: frag_ok=$frag_ok RC=$RC ERR=$ERR"; fi

  # 6. debugger fails, console.log warns
  complete_site "$TMP/dbg"; printf 'function f(){ debugger; }\n' > "$TMP/dbg/app.js"; run "$TMP/dbg"
  dbg_ok=0; [[ $RC -eq 1 && "$(ids)" == "debugger" ]] && dbg_ok=1
  complete_site "$TMP/log"; printf 'console.log("x");\n' > "$TMP/log/app.js"; run "$TMP/log"
  if [[ $dbg_ok -eq 1 && $RC -eq 0 && "$(ids)" == "console_log" ]]; then pass; else fail "debug code: dbg_ok=$dbg_ok RC=$RC ids=$(ids)"; fi

  # 7. no verdict reachable
  run; none_rc=$RC
  run "$TMP/does-not-exist"; missing_rc=$RC
  mkdir -p "$TMP/empty"; run "$TMP/empty"; empty_rc=$RC
  if [[ $none_rc -eq 2 && $missing_rc -eq 2 && $empty_rc -eq 2 && -z "$OUT" ]]; then pass; else fail "no verdict: none=$none_rc missing=$missing_rc empty=$empty_rc"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

main "$@"
