#!/usr/bin/env bash
# Write the rexlead source bundle the published plugin carries
# (docs/adr/0055-rexlead-source-bundle.md).
#
# The Tessl registry serves an installed plugin without .rs, .toml and .lock
# files, so the crate under skills/rex-teamlead/rexlead never reaches a
# registry install. This packs the crate's build inputs into one .txt file
# beside build-rexlead.sh, which unpacks and verifies it before building.
#
# Contract:
#   argv  : none: write skills/rex-teamlead/rexlead-source.txt from the crate.
#           --check: write nothing; exit 1 when the committed bundle is
#           missing or differs from what the crate would produce.
#   stdout: {"bundle":"<path>","files":<n>,"changed":<bool>} on success;
#           with --check, changed is always false.
#   stderr: one {"error":{"code","message"}} line on failure.
#   exit  : 0 written or current; 1 stale (--check) or a read or write
#           failure; 2 usage_error.
#   format: line 1 `rexlead-source 1`; one `file <sha256> <bytes> <path>`
#           line per build input (Cargo.toml, Cargo.lock, then src/ sorted in
#           the C locale); a `data` line; then every file's bytes, in index
#           order, with nothing between them.
#   writes: only the bundle, replaced atomically.
# Runs under macOS /bin/bash 3.2 and Linux bash.
set -euo pipefail

readonly BUNDLE_FORMAT="rexlead-source 1"

fail() { # <code> <message>
  local message="${2//\\/\\\\}"
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "${message//\"/\\\"}" >&2
}

main() {
  local check=false
  if (( $# == 1 )) && [[ "$1" == --check ]]; then
    check=true
  elif (( $# > 0 )); then
    fail usage_error "bundle-rexlead: takes no argument but --check — run it as \`bash scripts/bundle-rexlead.sh\` or \`bash scripts/bundle-rexlead.sh --check\`"
    return 2
  fi

  local root skill crate bundle
  if ! root="$(dirname "${BASH_SOURCE[0]}")" || ! root="$(cd "$root/.." 2>/dev/null && pwd)"; then
    fail setup_error "bundle-rexlead: cannot resolve the repository root — run it from a clone as \`bash scripts/bundle-rexlead.sh\`"
    return 1
  fi
  skill="$root/skills/rex-teamlead"
  crate="$skill/rexlead"
  bundle="$skill/rexlead-source.txt"
  if [[ ! -f "$crate/Cargo.toml" || ! -f "$crate/Cargo.lock" || ! -d "$crate/src" ]]; then
    fail setup_error "bundle-rexlead: the crate is missing from ${crate} — run it from a clone of gAmUssA/coding-policy"
    return 1
  fi

  local listing files f
  if ! listing="$(cd "$crate" && find src -type f)"; then
    fail setup_error "bundle-rexlead: cannot list ${crate}/src — check its permissions"
    return 1
  fi
  files="$(printf '%s\n' Cargo.toml Cargo.lock; printf '%s\n' "$listing" | LC_ALL=C sort)"

  local tmp
  if ! tmp="$(mktemp "${bundle}.XXXXXX")"; then
    fail setup_error "bundle-rexlead: cannot create a temporary file beside ${bundle} — check that ${skill} is writable"
    return 1
  fi
  # shellcheck disable=SC2064 # the path is fixed now, on purpose
  trap "rm -f '$tmp'" EXIT

  local sha bytes count=0
  {
    printf '%s\n' "$BUNDLE_FORMAT"
    while IFS= read -r f; do
      sha="$(shasum -a 256 < "$crate/$f")"
      bytes="$(wc -c < "$crate/$f")"
      printf 'file %s %s %s\n' "${sha%% *}" "$(( bytes ))" "$f"
    done <<< "$files"
    printf 'data\n'
    while IFS= read -r f; do cat "$crate/$f"; done <<< "$files"
  } > "$tmp"
  count="$(printf '%s\n' "$files" | wc -l)"

  local changed=true
  if [[ -f "$bundle" ]] && cmp -s "$tmp" "$bundle"; then changed=false; fi
  if [[ "$check" == true ]]; then
    if [[ "$changed" == true ]]; then
      fail stale_bundle "bundle-rexlead: ${bundle} does not match the crate — run \`bash scripts/bundle-rexlead.sh\` and commit the result"
      return 1
    fi
  elif [[ "$changed" == true ]]; then
    chmod 644 "$tmp"
    mv -f "$tmp" "$bundle"
  fi
  printf '{"bundle":"%s","files":%s,"changed":%s}\n' "$bundle" "$(( count ))" "$([[ "$check" == true ]] && echo false || echo "$changed")"
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
