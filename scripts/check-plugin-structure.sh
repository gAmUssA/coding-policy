#!/usr/bin/env bash
# Fail when the plugin's manifests or declared artifacts are malformed.
#
# Replaces `tessl plugin lint` in CI (docs/adr/0064-stop-publishing-to-tessl.md):
# a deterministic structure check that needs no registry and no token.
#
# Checks, each reported as one error string:
#   - .native-plugin/plugin.json is valid JSON with a `<workspace>/<plugin>`
#     name, a MAJOR.MINOR.PATCH version and a non-empty description
#   - every `rules` entry names an existing regular file
#   - every `skills` entry names a directory whose SKILL.md opens with
#     front matter carrying `name:` equal to the directory name and a
#     `description:`
#   - .codex-plugin/plugin.json exists, is valid JSON and carries the same version
#   - `rules` and `skills` are arrays of strings; any other shape is an error
#   - a root agent-plugin.yaml, when present, carries the same version and every
#     `path:` it declares exists
#
# Usage:  scripts/check-plugin-structure.sh [repo-dir]
#   repo-dir  defaults to this script's repository; tests point it at a fixture.
# stdout: {"ok": bool, "errors": ["..."]}
# stderr: an actionable diagnostic on a setup error.
# Exit:   0 clean; 1 one or more errors; 2 setup error (jq absent or failing, no manifest).

set -euo pipefail

readonly NATIVE=".native-plugin/plugin.json"
readonly CODEX=".codex-plugin/plugin.json"
readonly ACR="agent-plugin.yaml"
readonly VERSION_RE='^[0-9]+\.[0-9]+\.[0-9]+$'
readonly NAME_RE='^[a-z0-9][a-z0-9._-]*/[a-z0-9][a-z0-9._-]*$'

ERRORS=()
err() { ERRORS+=("$1"); }

# front_matter_closed <file>: succeeds only when line 1 opens a front matter block that a later line closes
front_matter_closed() {
  awk 'NR == 1 && $0 != "---" { bad = 1; exit } NR > 1 && $0 == "---" { ok = 1; exit } END { exit !(ok && !bad) }' "$1"
}

# front_matter_field <file> <key> -> the key's resolved value: inline text, or the first
# non-blank indented line of a block scalar (`>`, `|`) or nested value; empty when none
front_matter_field() {
  awk -v key="$2" '
    NR == 1 { if ($0 != "---") exit; infm = 1; next }
    infm && $0 == "---" { exit }
    infm && !hit && index($0, key ":") == 1 {
      v = $0; sub("^" key ":[ ]*", "", v)
      if (v != "" && v !~ /^[>|][-+0-9]*$/) { print v; exit }
      hit = 1; next
    }
    infm && hit {
      if ($0 ~ /^[ \t]+[^ \t]/) { sub(/^[ \t]+/, ""); print; exit }
      if ($0 ~ /^[ \t]*$/) next
      exit
    }
  ' "$1"
}

check_skill() {
  local dir="$1" skill="$1/SKILL.md" fname fdesc
  if [[ ! -f "$skill" ]]; then err "skill ${dir}: SKILL.md is missing — add it or drop the entry from ${NATIVE}"; return 0; fi
  if ! front_matter_closed "$skill"; then
    err "skill ${dir}: SKILL.md front matter is missing or never closed — open and close it with '---' lines"
    return 0
  fi
  if ! fname=$(front_matter_field "$skill" name) || ! fdesc=$(front_matter_field "$skill" description); then
    err "skill ${dir}: SKILL.md cannot be read — check its permissions and re-run"
    return 0
  fi
  if [[ "$fname" != "$(basename "$dir")" ]]; then
    err "skill ${dir}: front matter name '${fname}' must equal the directory name '$(basename "$dir")'"
  fi
  if [[ -z "$fdesc" ]]; then err "skill ${dir}: front matter has no description — add 'description:' to ${skill}"; fi
  return 0
}

main() {
  local root="${1:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
  command -v jq >/dev/null 2>&1 \
    || { echo "error: jq is not installed; install with 'brew install jq' or 'apt install jq' and re-run" >&2; return 2; }
  cd "$root" || { echo "error: cannot enter ${root}" >&2; return 2; }
  [[ -f "$NATIVE" ]] || { echo "error: ${NATIVE} not found under $(pwd) — run from the plugin repo root or pass its path" >&2; return 2; }

  local version="" name desc p field codex_version
  if ! jq -e . "$NATIVE" >/dev/null 2>&1; then
    err "${NATIVE} is not valid JSON"
  else
    if ! name=$(jq -r '.name // empty' "$NATIVE") || ! version=$(jq -r '.version // empty' "$NATIVE") \
      || ! desc=$(jq -r '.description // empty' "$NATIVE"); then
      echo "error: jq could not read name, version and description from ${NATIVE} — check the file is a JSON object and re-run" >&2
      return 2
    fi
    [[ "$name" =~ $NAME_RE ]] || err "${NATIVE}: name '${name}' is not <workspace>/<plugin> in lower case"
    [[ "$version" =~ $VERSION_RE ]] || err "${NATIVE}: version '${version}' is not MAJOR.MINOR.PATCH"
    [[ -n "$desc" ]] || err "${NATIVE}: description is empty"
    local list
    for field in rules skills; do
      # A wrong-typed field is an error, never an empty list: the check must reach a verdict.
      if ! jq -e --arg f "$field" '(.[$f] // []) | type == "array" and all(type == "string")' "$NATIVE" >/dev/null 2>&1; then
        err "${NATIVE}: '${field}' must be an array of path strings"
        continue
      fi
      list=$(jq -r --arg f "$field" '(.[$f] // [])[]' "$NATIVE") \
        || { err "${NATIVE}: cannot read '${field}'"; continue; }
      while IFS= read -r p; do
        [[ -z "$p" ]] && continue
        if [[ "$field" == rules ]]; then
          [[ -f "$p" ]] || err "${NATIVE}: rule '${p}' is not a file"
        else
          check_skill "$p"
        fi
      done <<<"$list"
    done
  fi

  if [[ ! -f "$CODEX" ]]; then
    err "${CODEX} is missing — the release assembler writes both manifests; restore it"
  elif ! jq -e . "$CODEX" >/dev/null 2>&1; then
    err "${CODEX} is not valid JSON"
  elif ! codex_version=$(jq -r '.version // empty' "$CODEX"); then
    echo "error: jq could not read the version from ${CODEX} — check the file is a JSON object and re-run" >&2
    return 2
  elif [[ "$codex_version" != "$version" ]]; then
    err "${CODEX}: version '${codex_version}' differs from ${NATIVE} '${version}'"
  fi

  if [[ -f "$ACR" ]]; then
    local acr_version acr_paths
    # An unreadable manifest is an error, never an empty scan: the check must reach a verdict.
    if ! acr_version=$(awk '/^version: / { print $2; exit }' "$ACR") \
      || ! acr_paths=$(awk '/^ *(- )?path: / { sub(/^ *(- )?path: */, ""); print }' "$ACR"); then
      err "${ACR}: cannot be read — check its permissions and re-run"
    else
      [[ "$acr_version" == "$version" ]] || err "${ACR}: version '${acr_version}' differs from ${NATIVE} '${version}'"
      while IFS= read -r p; do
        [[ -z "$p" ]] && continue
        [[ -e "$p" ]] || err "${ACR}: declared path '${p}' does not exist"
      done <<<"$acr_paths"
    fi
  fi

  local out
  if (( ${#ERRORS[@]} == 0 )); then
    jq -n '{ok: true, errors: []}' || { echo "error: jq could not write the report" >&2; return 2; }
    return 0
  fi
  if ! out=$(printf '%s\n' "${ERRORS[@]}" | jq -R . | jq -s '{ok: false, errors: .}'); then
    echo "error: jq could not assemble the report — the errors follow on stderr" >&2
    printf '%s\n' "${ERRORS[@]}" >&2
    return 2
  fi
  printf '%s\n' "$out"
  printf '%s\n' "${ERRORS[@]}" >&2
  return 1
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
