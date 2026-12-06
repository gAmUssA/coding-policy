#!/usr/bin/env bash
# Static launch-readiness checks for a built web root, run at PR time.
# Scaffolded into the consumer by `scaffold.sh --web`; refresh it with
# `scaffold.sh --web --override` rather than editing by hand.
#
# The check ideas (document language, viewport, title, description, canonical,
# Open Graph, favicon, robots.txt, sitemap, error page, leftover debug code)
# follow the public list at https://preflight.sh/docs/checks/ (MIT). No code is
# copied and no preflight binary is needed. Checks that need a deployed URL
# (ssl, headers, redirects, health) are out of scope: a PR has no site to probe.
#
# Pass the BUILT output directory (dist, build, public), never raw templates.
# Each check reads the file text with fixed patterns; markup a pattern cannot
# read (a title set by script at runtime) reports as missing, never as passing.
#
# Usage: launch-readiness.sh <web-root>
# Out:   one JSON object on stdout:
#          {"root":"...","documents":N,
#           "summary":{"errors":N,"warnings":N},
#           "findings":[{"id","severity":"error|warning","file","message"}]}
# Exit:  0 no error finding (warnings are reported, never fail the run);
#        1 at least one error finding;
#        2 no verdict reachable: bad argument, missing root, or no HTML document
#          under it (an empty scan never passes).

set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: launch-readiness.sh <web-root> — pass the built output directory (dist, build, public)" >&2
  exit 2
fi
command -v jq >/dev/null 2>&1 \
  || { echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2; exit 2; }
ROOT="${1%/}"
[[ -d "$ROOT" ]] || { echo "error: web root '$ROOT' is not a directory — build the site first and pass its output directory" >&2; exit 2; }

FINDINGS=()
add() { # <id> <severity> <file> <message>
  FINDINGS+=("$(jq -nc --arg i "$1" --arg s "$2" --arg f "$3" --arg m "$4" '{id: $i, severity: $s, file: $f, message: $m}')")
}

# Text of a file on one line, so a tag split across lines still matches.
flat() { tr '\n\r' '  ' < "$1"; }

documents=0
while IFS= read -r -d '' file; do
  text="$(flat "$file")"
  # A fragment (partial, include) carries no <html> tag and is not a page.
  grep -Eiq '<html[[:space:]>]' <<<"$text" || continue
  documents=$((documents + 1))
  rel="${file#"$ROOT"/}"

  grep -Eiq '<html[^>]*[[:space:]]lang=["'\'']?[A-Za-z]' <<<"$text" \
    || add lang error "$rel" "the <html> tag has no lang attribute — add lang=\"en\" (or the page's language)"
  grep -Eiq '<meta[^>]*name=["'\'']viewport["'\'']' <<<"$text" \
    || add viewport error "$rel" "no viewport meta tag — add <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
  grep -Eiq '<title[^>]*>[^<]*[^<[:space:]][^<]*</title>' <<<"$text" \
    || add title error "$rel" "no non-empty <title> — add a page title"
  grep -Eio '<meta[^>]*name=["'\'']description["'\''][^>]*>' <<<"$text" | grep -Eiq 'content=["'\''][^"'\'']*[^"'\''[:space:]]' \
    || add description warning "$rel" "no meta description with content"
  grep -Eiq '<link[^>]*rel=["'\'']canonical["'\'']' <<<"$text" \
    || add canonical warning "$rel" "no canonical link"
  for prop in og:title og:description; do
    grep -Eiq "<meta[^>]*property=[\"']${prop}[\"']" <<<"$text" \
      || add "$prop" warning "$rel" "no ${prop} Open Graph tag"
  done
done < <(find "$ROOT" -type f -name '*.html' -not -path '*/node_modules/*' -not -path '*/.git/*' -print0 | sort -z)

if (( documents == 0 )); then
  echo "error: no HTML document under '$ROOT' — a scan that read nothing proves nothing; build the site and pass its output directory" >&2
  exit 2
fi

while IFS= read -r -d '' file; do
  rel="${file#"$ROOT"/}"
  if grep -Eq '(^|[^A-Za-z0-9_.])debugger[[:space:]]*;' "$file"; then
    add debugger error "$rel" "a debugger statement ships in the build — remove it"
  fi
  if grep -Eq '(^|[^A-Za-z0-9_$])console\.log[[:space:]]*\(' "$file"; then
    add console_log warning "$rel" "console.log call in shipped code — remove it or route it through a logger"
  fi
done < <(find "$ROOT" -type f \( -name '*.js' -o -name '*.mjs' -o -name '*.html' \) -not -path '*/node_modules/*' -not -path '*/.git/*' -print0 | sort -z)

[[ -f "$ROOT/robots.txt" ]] || add robots_txt warning "robots.txt" "no robots.txt at the web root"
[[ -f "$ROOT/sitemap.xml" ]] || add sitemap warning "sitemap.xml" "no sitemap.xml at the web root"
[[ -f "$ROOT/404.html" ]] || add error_page warning "404.html" "no 404.html at the web root"
if [[ ! -f "$ROOT/favicon.ico" ]]; then
  icon=0
  while IFS= read -r -d '' file; do
    if grep -Eiq '<link[^>]*rel=["'\''][^"'\'']*icon' <(flat "$file"); then icon=1; break; fi
  done < <(find "$ROOT" -maxdepth 1 -type f -name 'index.html' -print0)
  (( icon == 1 )) || add favicon warning "favicon.ico" "no favicon.ico and no icon link in index.html"
fi

if (( ${#FINDINGS[@]} > 0 )); then
  list="$(printf '%s\n' "${FINDINGS[@]}" | jq -sc '.')"
else
  list='[]'
fi
report="$(jq -n --arg root "$ROOT" --argjson docs "$documents" --argjson f "$list" \
  '{root: $root, documents: $docs,
    summary: {errors: ($f | map(select(.severity == "error")) | length), warnings: ($f | map(select(.severity == "warning")) | length)},
    findings: $f}')"
printf '%s\n' "$report"
if [[ "$(jq -r '.summary.errors' <<<"$report")" != "0" ]]; then exit 1; fi
