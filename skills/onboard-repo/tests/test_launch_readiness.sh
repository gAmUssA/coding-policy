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
#   6b. a debugger in page content (a <pre> sample) passes; one in an inline <script> fails.
#   6c. an SVG <title> in the body is not the document title; a page with a doctype and no <html> tag is still checked.
#   7. no argument, a missing root, an empty root: exit 2.
#   8. minified markup with unquoted attributes passes.
#   8b. the description check reads one tag: bare content passes, an empty tag beside another tag's content does not.
#   9. an unreadable file or directory ends the run with exit 2, never a pass.
#
# Run: bash skills/onboard-repo/tests/test_launch_readiness.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SKILL_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SCRIPT="${SKILL_DIR}/templates/launch-readiness.sh"
[[ -f "$SCRIPT" ]] || { echo "fatal: launch-readiness.sh not found at $SCRIPT — run this suite from a checkout of the plugin" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required — install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu)" >&2; exit 2; }

PASS=0; FAIL=0; SKIP=0
pass() { PASS=$((PASS+1)); }
skip() { SKIP=$((SKIP+1)); echo "  - skipped: $1" >&2; }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && { ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; }; return 0; }

PAGE='<!doctype html><html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Hello</title><meta name="description" content="A page">
<link rel="canonical" href="https://example.test/"><link rel="icon" href="/i.png">
<meta property="og:title" content="Hello"><meta property="og:description" content="A page">
</head><body></body></html>'

# A fixture that fails to build would let a negative case pass for the wrong reason.
must() { "$@" || { echo "fatal: fixture setup failed: $* — check that TMPDIR is writable and has space" >&2; exit 2; }; }
complete_site() { # <dir>
  must mkdir -p "$1"; printf '%s\n' "$PAGE" > "$1/index.html" || must false "write $1/index.html"
  must touch "$1/robots.txt" "$1/sitemap.xml" "$1/404.html"
}
run() { OUT="$(bash "$SCRIPT" "$@" 2>"$TMP/err")"; RC=$?; ERR="$(cat "$TMP/err")"; }
ids() { jq -r '[.findings[].id] | sort | join(",")' <<<"$OUT"; }

main() {
  TMP="$(mktemp -d)" || { echo "fatal: mktemp failed — check that TMPDIR is writable" >&2; exit 2; }
  trap cleanup EXIT

  # 1. accept: a complete site
  complete_site "$TMP/good"; run "$TMP/good"
  if [[ $RC -eq 0 && "$(jq -c '.summary' <<<"$OUT")" == '{"errors":0,"warnings":0}' && "$(jq '.documents' <<<"$OUT")" == 1 ]]; then pass; else fail "complete site: RC=$RC OUT=$OUT"; fi

  # 2. reject: a bare page names every error
  must mkdir -p "$TMP/bare"; printf '<html><head></head><body></body></html>\n' > "$TMP/bare/index.html"; run "$TMP/bare"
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
  must mkdir -p "$TMP/onlyfrag"; printf '<nav>menu</nav>\n' > "$TMP/onlyfrag/nav.html"; run "$TMP/onlyfrag"
  if [[ $frag_ok -eq 1 && $RC -eq 2 && -z "$OUT" ]] && grep -q 'no HTML document' <<<"$ERR"; then pass; else fail "fragments: frag_ok=$frag_ok RC=$RC ERR=$ERR"; fi

  # 6. debugger fails, console.log warns
  complete_site "$TMP/dbg"; printf 'function f(){ debugger; }\n' > "$TMP/dbg/app.js"; run "$TMP/dbg"
  dbg_ok=0; [[ $RC -eq 1 && "$(ids)" == "debugger" ]] && dbg_ok=1
  complete_site "$TMP/log"; printf 'console.log("x");\n' > "$TMP/log/app.js"; run "$TMP/log"
  if [[ $dbg_ok -eq 1 && $RC -eq 0 && "$(ids)" == "console_log" ]]; then pass; else fail "debug code: dbg_ok=$dbg_ok RC=$RC ids=$(ids)"; fi

  # 6b. a code sample in page content is not shipped debug code; an inline script is
  complete_site "$TMP/sample"; printf '%s\n' "${PAGE/<body><\/body>/<body><pre><code>function f(){ debugger; }</code></pre></body>}" > "$TMP/sample/docs.html" || must false "write sample"
  grep -q 'debugger;' "$TMP/sample/docs.html" || must false "sample fixture lacks its debugger text"
  run "$TMP/sample"; sample_ok=0; [[ $RC -eq 0 && "$(ids)" == "" ]] && sample_ok=1
  complete_site "$TMP/inline"; printf '%s\n' "${PAGE/<body><\/body>/<body><script>if (a<b) { debugger; }</script></body>}" > "$TMP/inline/page.html" || must false "write inline"
  grep -q 'debugger;' "$TMP/inline/page.html" || must false "inline fixture lacks its debugger text"
  run "$TMP/inline"; inline_ok=0; [[ $RC -eq 1 && "$(ids)" == "debugger" ]] && inline_ok=1
  if [[ $sample_ok -eq 1 && $inline_ok -eq 1 ]]; then pass; else fail "code sample vs inline script: sample=$sample_ok inline=$inline_ok"; fi

  # 6c. title must be the document's; a doctype-only page is a page
  complete_site "$TMP/svg"; printf '%s\n' '<!doctype html><html lang="en"><head><meta name="viewport" content="width=device-width"></head><body><svg><title>Close</title></svg></body></html>' > "$TMP/svg/index.html" || must false "write svg"
  run "$TMP/svg"; svg_ok=0; [[ $RC -eq 1 && "$(jq -r '[.findings[]|select(.severity=="error")|.id]|join(",")' <<<"$OUT")" == "title" ]] && svg_ok=1
  complete_site "$TMP/nohtml"; printf '%s\n' '<!doctype html><head><title>x</title></head><body></body>' > "$TMP/nohtml/extra.html" || must false "write nohtml"
  run "$TMP/nohtml"; nohtml_ok=0; [[ $RC -eq 1 && "$(jq -r '[.findings[]|select(.severity=="error")|.id]|sort|join(",")' <<<"$OUT")" == "lang,viewport" ]] && nohtml_ok=1
  if [[ $svg_ok -eq 1 && $nohtml_ok -eq 1 ]]; then pass; else fail "title scope: svg=$svg_ok nohtml=$nohtml_ok"; fi

  # 7. no verdict reachable
  run; none_rc=$RC
  run "$TMP/does-not-exist"; missing_rc=$RC
  must mkdir -p "$TMP/empty"; run "$TMP/empty"; empty_rc=$RC
  if [[ $none_rc -eq 2 && $missing_rc -eq 2 && $empty_rc -eq 2 && -z "$OUT" ]]; then pass; else fail "no verdict: none=$none_rc missing=$missing_rc empty=$empty_rc"; fi

  # 8. minifier output drops attribute quotes; the tags are still present
  must mkdir -p "$TMP/min"; must touch "$TMP/min/robots.txt" "$TMP/min/sitemap.xml" "$TMP/min/404.html"
  printf '<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>Hi</title><meta name=description content="A page"><link rel=canonical href=https://example.test/><link rel=icon href=/i.png><meta property=og:title content=Hi><meta property=og:description content=Hi>\n' > "$TMP/min/index.html"
  run "$TMP/min"
  if [[ $RC -eq 0 && "$(jq -c '.summary' <<<"$OUT")" == '{"errors":0,"warnings":0}' ]]; then pass; else fail "minified: RC=$RC OUT=$OUT"; fi

  # 8b. description: bare content is a description; an empty description tag is not rescued by the next tag's content
  complete_site "$TMP/desc-bare"
  printf '<html lang=en><meta name=viewport content=x><title>T</title><meta name=description content=Welcome><link rel=canonical href=/><link rel=icon href=/i><meta property=og:title content=T><meta property=og:description content=T>\n' > "$TMP/desc-bare/index.html"
  run "$TMP/desc-bare"; bare_ok=0; [[ $RC -eq 0 && "$(ids)" == "" ]] && bare_ok=1
  complete_site "$TMP/desc-empty"
  printf '<html lang=en><meta name=viewport content=x><title>T</title><meta name=description><meta property=og:title content=T><link rel=canonical href=/><link rel=icon href=/i><meta property=og:description content=T>\n' > "$TMP/desc-empty/index.html"
  run "$TMP/desc-empty"; empty_ok=0; [[ $RC -eq 0 && "$(ids)" == "description" ]] && empty_ok=1
  if [[ $bare_ok -eq 1 && $empty_ok -eq 1 ]]; then pass; else fail "description: bare=$bare_ok empty=$empty_ok ids=$(ids)"; fi

  # 9. a read failure is no verdict (root ignores mode bits, so skip there)
  if [[ "$(id -u)" == "0" ]]; then
    skip "read-failure case: root ignores mode bits"
  else
    complete_site "$TMP/unreadable-file"; printf 'x\n' > "$TMP/unreadable-file/app.js"; must chmod 000 "$TMP/unreadable-file/app.js"
    run "$TMP/unreadable-file"; file_rc=$RC; file_out="$OUT"
    complete_site "$TMP/unreadable-dir"; must mkdir "$TMP/unreadable-dir/sub"; must chmod 000 "$TMP/unreadable-dir/sub"
    run "$TMP/unreadable-dir"; dir_rc=$RC; dir_out="$OUT"
    chmod 755 "$TMP/unreadable-dir/sub"; chmod 644 "$TMP/unreadable-file/app.js"
    if [[ $file_rc -eq 2 && -z "$file_out" && $dir_rc -eq 2 && -z "$dir_out" ]]; then pass; else fail "read failure: file=$file_rc dir=$dir_rc"; fi
  fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks (${SKIP} skipped)"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
