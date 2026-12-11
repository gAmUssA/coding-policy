#!/usr/bin/env bash
# Publish the plugin with the rexlead source bundle in it
# (docs/adr/0060-rexlead-source-bundle.md).
#
# The bundle is never committed, so a publish that skips the bundle step
# ships a plugin no registry install can build. This is the one entry point
# the publish workflow calls: it writes the bundle, then publishes, and never
# publishes without it.
#
# Contract:
#   argv  : none: publish. --dry-run: write the bundle and run
#           `tessl plugin publish --dry-run`, which publishes nothing.
#   stdout: {"published":<bool>,"bundle":"<path>","files":<n>} on success;
#           published is false for a dry run.
#   stderr: everything scripts/bundle-rexlead.sh and `tessl plugin publish`
#           print, then one {"error":{"code","message"}} line on failure.
#   exit  : 0 published, or the dry run passed; 1 the bundle was not written (tessl is never run),
#           tessl is missing, the publish failed, or it succeeded and stdout
#           cannot be written (publish_unreported: never rerun the publish);
#           2 usage_error.
#   writes: skills/rex-teamlead/rexlead-source.txt, through
#           scripts/bundle-rexlead.sh; whatever `tessl plugin publish` sends.
# Runs under macOS /bin/bash 3.2 and Linux bash.
set -euo pipefail

fail() { # <code> <message>, the message free of quotes, backslashes and control bytes
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$2" >&2
}

main() {
  local published=true
  local -a publish_args=(plugin publish)
  if (( $# == 1 )) && [[ "$1" == --dry-run ]]; then
    published=false
    publish_args+=(--dry-run)
  elif (( $# > 0 )); then
    fail usage_error "publish-plugin: takes no argument but --dry-run — run it as: bash scripts/publish-plugin.sh [--dry-run]"
    return 2
  fi
  local root out rc=0
  if ! root="$(dirname "${BASH_SOURCE[0]}")" || ! root="$(cd "$root/.." 2>/dev/null && pwd)"; then
    fail setup_error "publish-plugin: cannot resolve the repository root — run it from a clone as: bash scripts/publish-plugin.sh"
    return 1
  fi
  if ! command -v tessl >/dev/null 2>&1; then
    fail setup_error "publish-plugin: tessl is not on PATH — install the Tessl CLI (tesslio/setup-tessl in CI), then rerun"
    return 1
  fi
  out="$(bash "$root/scripts/bundle-rexlead.sh")" || rc=$?
  if (( rc != 0 )) || [[ ! -f "$root/skills/rex-teamlead/rexlead-source.txt" ]]; then
    fail setup_error "publish-plugin: the rexlead source bundle was not written (bundle-rexlead.sh exited ${rc}), so nothing was published — fix the error above, then rerun"
    return 1
  fi
  if ! cd "$root" 2>/dev/null; then
    fail setup_error "publish-plugin: cannot enter the repository root, so nothing was published — check its permissions, then rerun"
    return 1
  fi
  tessl "${publish_args[@]}" >&2 || rc=$?
  if (( rc != 0 )); then
    fail publish_failed "publish-plugin: tessl ${publish_args[*]} exited ${rc}, so the version is not confirmed published — read its output above, then rerun the publish"
    return 1
  fi
  # In a subshell: a printf that fails leaves its text in this shell's buffer, to surface in the error below.
  if ! ( printf '{"published":%s,%s\n' "$published" "${out#\{}" ) 2>/dev/null; then
    fail publish_unreported "publish-plugin: tessl ${publish_args[*]} exited 0 but the answer cannot be written to stdout — do not rerun the publish; read the registry version to confirm it"
    return 1
  fi
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
