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

die() { echo "error: $1" >&2; exit 2; }

FINDINGS=()
add() { # <id> <severity> <file> <message>
  FINDINGS+=("$(jq -nc --arg i "$1" --arg s "$2" --arg f "$3" --arg m "$4" '{id: $i, severity: $s, file: $f, message: $m}')")
}

# has <ERE> <text>: 0 on a match, 1 on none. Any other grep status is a tool
# failure and ends the run with exit 2, never a pass or a finding.
has() {
  local rc=0
  grep -Eiq -- "$1" <<<"$2" || rc=$?
  case "$rc" in
    0) return 0 ;;
    1) return 1 ;;
    *) die "grep failed (exit $rc) on pattern '$1' — check that grep supports -E and the file system is readable, then re-run" ;;
  esac
}

# has_exact <ERE> <text>: as has, matching case-sensitively (code is).
has_exact() {
  local rc=0
  grep -Eq -- "$1" <<<"$2" || rc=$?
  case "$rc" in
    0) return 0 ;;
    1) return 1 ;;
    *) die "grep failed (exit $rc) on pattern '$1' — check that grep supports -E and the file system is readable, then re-run" ;;
  esac
}

# flat <file>: the file's text on one line, so a tag split across lines still matches.
flat() {
  local out
  out="$(tr '\n\r' '  ' < "$1")" || die "cannot read $1 — fix its permissions and re-run"
  printf '%s' "$out"
}

# list <root> <find expression...>: sorted NUL-separated paths into $LIST, or exit 2.
list() {
  local root="$1"; shift
  LIST="$(mktemp)" || die "mktemp failed — check that TMPDIR is writable and re-run"
  if ! find "$root" -type f "$@" -not -path '*/node_modules/*' -not -path '*/.git/*' -print0 | sort -z > "$LIST"; then
    die "could not list files under '$root' — check the directory's permissions and re-run"
  fi
}

# code_of <file> <text>: the script text of a file to scan for debug code. A
# .js or .mjs file is all code; an HTML page contributes only its <script>
# bodies, so a code sample in prose or a <pre> block never counts.
code_of() {
  case "$1" in
    *.html)
      awk '{
        s = $0; low = tolower(s)
        while (match(low, /<script[^>]*>/)) {
          rest = substr(s, RSTART + RLENGTH); lowrest = substr(low, RSTART + RLENGTH)
          e = index(lowrest, "</script>")
          if (e == 0) { print rest; break }
          print substr(rest, 1, e - 1)
          s = substr(rest, e + 9); low = substr(lowrest, e + 9)
        }
      }' <<<"$2" || die "could not read the script elements of $1 — re-run" ;;
    *) printf '%s' "$2" ;;
  esac
}

# attr <name> <value>: a tag attribute with the value quoted or bare, as minifiers write it.
attr() { printf '%s=["'\'']?%s(["'\''[:space:]>/]|$)' "$1" "$2"; }

main() {
  if [[ $# -ne 1 ]]; then
    echo "usage: launch-readiness.sh <web-root> — pass the built output directory (dist, build, public)" >&2
    exit 2
  fi
  command -v jq >/dev/null 2>&1 \
    || die "jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run"
  local ROOT="${1%/}"
  [[ -d "$ROOT" ]] || die "web root '$ROOT' is not a directory — build the site first and pass its output directory"

  local documents=0 file text rel prop tags tag described head
  list "$ROOT" -name '*.html'
  while IFS= read -r -d '' file; do
    text="$(flat "$file")"
    # A fragment (partial, include) carries no <html> tag and is not a page.
    has '<html[[:space:]>]|<!doctype[[:space:]]+html' "$text" || continue
    documents=$((documents + 1))
    rel="${file#"$ROOT"/}"

    has "<html[^>]*[[:space:]]lang=[\"']?[A-Za-z]" "$text" \
      || add lang error "$rel" "the <html> tag has no lang attribute — add lang=\"en\" (or the page's language)"
    has "<meta[^>]*[[:space:]]$(attr name viewport)" "$text" \
      || add viewport error "$rel" "no viewport meta tag — add <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">"
    head="$(sed -E 's/<[Bb][Oo][Dd][Yy].*//' <<<"$text")" || die "could not read the head of $rel — re-run"
    has '<title[^>]*>[^<]*[^<[:space:]][^<]*</title>' "$head" \
      || add title error "$rel" "no non-empty <title> — add a page title"
    tags="$(grep -Eio -- '<meta[^>]*>' <<<"$text")" || [[ $? -eq 1 ]] \
      || die "grep failed reading the meta tags of $rel — re-run"
    described=0
    while IFS= read -r tag; do
      [[ -n "$tag" ]] || continue
      has "[[:space:]]$(attr name description)" "$tag" || continue
      if has "[[:space:]]content=(\"[^\"]*[^\"[:space:]]|'[^']*[^'[:space:]]|[^\"'[:space:]>])" "$tag"; then described=1; fi
    done <<<"$tags"
    (( described == 1 )) || add description warning "$rel" "no meta description with content"
    has "<link[^>]*[[:space:]]$(attr rel canonical)" "$text" \
      || add canonical warning "$rel" "no canonical link"
    for prop in og:title og:description; do
      has "<meta[^>]*[[:space:]]$(attr property "$prop")" "$text" \
        || add "$prop" warning "$rel" "no ${prop} Open Graph tag"
    done
  done < "$LIST"
  rm -f "$LIST"

  if (( documents == 0 )); then
    die "no HTML document under '$ROOT' — a scan that read nothing proves nothing; build the site and pass its output directory"
  fi

  list "$ROOT" \( -name '*.js' -o -name '*.mjs' -o -name '*.html' \)
  while IFS= read -r -d '' file; do
    rel="${file#"$ROOT"/}"
    text="$(flat "$file")"
    text="$(code_of "$file" "$text")"
    if has_exact '(^|[^A-Za-z0-9_.])debugger[[:space:]]*;' "$text"; then
      add debugger error "$rel" "a debugger statement ships in the build — remove it"
    fi
    if has_exact '(^|[^A-Za-z0-9_$])console\.log[[:space:]]*\(' "$text"; then
      add console_log warning "$rel" "console.log call in shipped code — remove it or route it through a logger"
    fi
  done < "$LIST"
  rm -f "$LIST"

  [[ -f "$ROOT/robots.txt" ]] || add robots_txt warning "robots.txt" "no robots.txt at the web root"
  [[ -f "$ROOT/sitemap.xml" ]] || add sitemap warning "sitemap.xml" "no sitemap.xml at the web root"
  [[ -f "$ROOT/404.html" ]] || add error_page warning "404.html" "no 404.html at the web root"
  if [[ ! -f "$ROOT/favicon.ico" ]]; then
    local icon=0
    if [[ -f "$ROOT/index.html" ]] && has "<link[^>]*[[:space:]]rel=[\"']?[^\"' >]*icon" "$(flat "$ROOT/index.html")"; then icon=1; fi
    (( icon == 1 )) || add favicon warning "favicon.ico" "no favicon.ico and no icon link in index.html"
  fi

  local list_json='[]' report
  if (( ${#FINDINGS[@]} > 0 )); then list_json="$(printf '%s\n' "${FINDINGS[@]}" | jq -sc '.')"; fi
  report="$(jq -n --arg root "$ROOT" --argjson docs "$documents" --argjson f "$list_json" \
    '{root: $root, documents: $docs,
      summary: {errors: ($f | map(select(.severity == "error")) | length), warnings: ($f | map(select(.severity == "warning")) | length)},
      findings: $f}')"
  printf '%s\n' "$report"
  if [[ "$(jq -r '.summary.errors' <<<"$report")" != "0" ]]; then exit 1; fi
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
