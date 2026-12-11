#!/usr/bin/env bash
# Write the rexlead source bundle the published plugin carries
# (docs/adr/0060-rexlead-source-bundle.md).
#
# The Tessl registry serves an installed plugin without .rs, .toml and .lock
# files, so the crate under skills/rex-teamlead/rexlead never reaches a
# registry install. This packs the crate's build inputs into one .txt file,
# which build-rexlead.sh unpacks and verifies before building. The publish
# workflow runs it just before `tessl plugin publish`; the bundle is never
# committed, and must never be git-ignored (the publish client skips ignored
# files).
#
# Contract:
#   argv  : none: write skills/rex-teamlead/rexlead-source.txt from the crate.
#           --output <file>: write there instead.
#   stdout: {"bundle":"<path>","files":<n>} on success.
#   stderr: one {"error":{"code","message"}} line on failure. A temporary
#           file the exit cleanup cannot remove adds one
#           {"warning":{"code":"cleanup_failed","message"}} line naming it,
#           on success or failure; it never changes the exit status.
#   exit  : 0 written; 1 a read or write failure (a stdout that cannot be
#           written included, the bundle then in place), or a source path
#           build-rexlead.sh would refuse; 2 usage_error.
#   format: line 1 `rexlead-source 1`; one `file <sha256> <bytes> <path>`
#           line per build input (Cargo.toml, Cargo.lock, then src/ sorted in
#           the C locale); a `data` line; then every file's bytes, in index
#           order, with nothing between them.
#   writes: the bundle, replaced atomically, and a temporary file beside it
#           that is removed on every exit.
# Runs under macOS /bin/bash 3.2 and Linux bash.
set -euo pipefail

readonly BUNDLE_FORMAT="rexlead-source 1"
#: A path skills/rex-teamlead/build-rexlead.sh accepts in an index line.
readonly BUNDLE_PATH='^(Cargo\.toml|Cargo\.lock|src/[A-Za-z0-9_./-]+)$'

# <text> as a JSON string body: quote, backslash and every control byte
# escaped. Bytes run in the C locale, so UTF-8 passes through unchanged.
json_escape() { # <text>
  local LC_ALL=C text="$1" out="" char code i
  for (( i = 0; i < ${#text}; i++ )); do
    char="${text:i:1}"
    case "$char" in
      '"') out+='\"' ;;
      "\\") out+="\\\\" ;;
      *)
        printf -v code '%d' "'$char"
        if (( code >= 0 && code < 32 || code == 127 )); then printf -v char '\\u%04x' "$code"; fi
        out+="$char"
        ;;
    esac
  done
  printf '%s' "$out"
}

fail() { # <code> <message>
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$(json_escape "$2")" >&2
}

warn() { # <code> <message>
  printf '{"warning":{"code":"%s","message":"%s"}}\n' "$1" "$(json_escape "$2")" >&2
}

TMP_BUNDLE=""
# Never changes the exit status: a leftover temp file is reported, not fatal.
cleanup() {
  if [[ -n "$TMP_BUNDLE" ]] && ! rm -f "$TMP_BUNDLE" 2>/dev/null; then
    warn cleanup_failed "bundle-rexlead: could not remove the temporary file ${TMP_BUNDLE} — remove it by hand (\`rm -f ${TMP_BUNDLE}\`)"
  fi
  return 0
}

main() {
  local output=""
  if (( $# == 2 )) && [[ "$1" == --output && -n "$2" ]]; then
    output="$2"
  elif (( $# > 0 )); then
    fail usage_error "bundle-rexlead: takes no argument but --output <file> — run it as \`bash scripts/bundle-rexlead.sh\` or \`bash scripts/bundle-rexlead.sh --output <file>\`"
    return 2
  fi

  local root crate bundle
  if ! root="$(dirname "${BASH_SOURCE[0]}")" || ! root="$(cd "$root/.." 2>/dev/null && pwd)"; then
    fail setup_error "bundle-rexlead: cannot resolve the repository root — run it from a clone as \`bash scripts/bundle-rexlead.sh\`"
    return 1
  fi
  crate="$root/skills/rex-teamlead/rexlead"
  bundle="${output:-$root/skills/rex-teamlead/rexlead-source.txt}"
  if [[ ! -f "$crate/Cargo.toml" || ! -f "$crate/Cargo.lock" || ! -d "$crate/src" ]]; then
    fail setup_error "bundle-rexlead: the crate is missing from ${crate} — run it from a clone of gAmUssA/coding-policy"
    return 1
  fi

  local listing files f
  if ! listing="$(cd "$crate" 2>/dev/null && find src -type f 2>/dev/null)" || [[ -z "$listing" ]]; then
    fail setup_error "bundle-rexlead: cannot list the sources under ${crate}/src — check its permissions"
    return 1
  fi
  if ! listing="$(printf '%s\n' "$listing" | LC_ALL=C sort)"; then
    fail setup_error "bundle-rexlead: cannot sort the source listing of ${crate}/src — check that \`sort\` is on PATH, then rerun"
    return 1
  fi
  files="Cargo.toml"$'\n'"Cargo.lock"$'\n'"$listing"
  while IFS= read -r f; do
    if [[ ! "$f" =~ $BUNDLE_PATH || "$f" == *..* ]]; then
      fail setup_error "bundle-rexlead: the source path ${f} holds a character build-rexlead.sh refuses in a bundle — rename it to letters, digits, \`_\`, \`.\`, \`-\` and \`/\` only, then rerun"
      return 1
    fi
  done <<< "$files"

  if [[ -d "$bundle" ]]; then
    fail setup_error "bundle-rexlead: ${bundle} is a directory — pass --output a file path, such as ${bundle%/}/rexlead-source.txt"
    return 1
  fi

  trap cleanup EXIT
  if ! TMP_BUNDLE="$(mktemp "${bundle}.XXXXXX" 2>/dev/null)"; then
    fail setup_error "bundle-rexlead: cannot create a temporary file beside ${bundle} — check that its directory exists and is writable"
    return 1
  fi

  local sha bytes count=0 index=""
  while IFS= read -r f; do
    # The braces carry the redirect: a failed `<` reports from the shell
    # itself, outside the command's own 2>/dev/null.
    if ! { sha="$(shasum -a 256 < "$crate/$f")" && bytes="$(wc -c < "$crate/$f")"; } 2>/dev/null; then
      fail setup_error "bundle-rexlead: cannot read ${crate}/${f} — check its permissions"
      return 1
    fi
    index+="file ${sha%% *} $(( bytes )) ${f}"$'\n'
    count=$(( count + 1 ))
  done <<< "$files"

  if ! printf '%s\n%sdata\n' "$BUNDLE_FORMAT" "$index" > "$TMP_BUNDLE" 2>/dev/null; then
    fail setup_error "bundle-rexlead: cannot write ${TMP_BUNDLE} — check free space and permissions"
    return 1
  fi
  while IFS= read -r f; do
    if ! cat "$crate/$f" >> "$TMP_BUNDLE" 2>/dev/null; then
      fail setup_error "bundle-rexlead: cannot copy ${crate}/${f} into ${TMP_BUNDLE} — check free space and permissions"
      return 1
    fi
  done <<< "$files"

  if ! chmod 644 "$TMP_BUNDLE" 2>/dev/null || ! mv -f "$TMP_BUNDLE" "$bundle" 2>/dev/null; then
    fail setup_error "bundle-rexlead: cannot move the bundle into place at ${bundle} — check that it is writable"
    return 1
  fi
  TMP_BUNDLE=""
  # In a subshell: a printf that fails leaves its text in this shell's buffer, to surface in the error below.
  local answer_line
  printf -v answer_line '{"bundle":"%s","files":%s}' "$(json_escape "$bundle")" "$count"
  if ! ( printf '%s\n' "$answer_line" ) 2>/dev/null; then
    fail setup_error "bundle-rexlead: wrote ${bundle} but cannot write the answer to stdout — rerun with stdout open"
    return 1
  fi
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
