#!/usr/bin/env bash
# publish-plugin.sh — publish the plugin from a staging copy that also holds
# the rexlead source bundle.
#
# The one entry point .github/workflows/publish.yml publishes through
# (docs/adr/0060-rexlead-source-bundle.md): the registry serves an install
# without Rust sources, so a version published without the bundle cannot build
# the team lead. The bundle is written into a copy of the tracked files in a
# temporary directory and `tessl plugin publish` runs there; the checkout is
# never written.
#
# Contract:
#   argv  : none: publish. --dry-run: stage, write the bundle and run
#           `tessl plugin publish --dry-run`, which publishes nothing.
#   stdout: {"published":<bool>,"files":<n>} on success; published is false
#           for a dry run, files counts the bundled source files.
#   stderr: everything scripts/bundle-rexlead.sh and `tessl plugin publish`
#           print, then one {"error":{"code","message"}} line on failure. A
#           staging directory the exit cleanup cannot remove adds one
#           {"warning":{"code":"cleanup_failed","message"}} line.
#   exit  : 0 published, or the dry run passed; 1 the staging copy or the
#           bundle was not written (tessl is never run), tessl or git is
#           missing, the publish failed, or it succeeded and stdout cannot be
#           written (publish_unreported: never rerun the publish);
#           2 usage_error.
#   staged: every tracked file as it is on disk, uncommitted edits included;
#           a tracked file deleted on disk is left out.
#   writes: a temporary directory, removed on every exit; whatever
#           `tessl plugin publish` sends.
# Runs under macOS /bin/bash 3.2 and Linux bash.
set -euo pipefail

readonly BUNDLE_REL="skills/rex-teamlead/rexlead-source.txt"
STAGE=""

fail() { # <code> <message>, the message free of quotes, backslashes and control bytes
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$2" >&2
}

# Never changes the exit status: a leftover staging directory is reported, not fatal.
cleanup() {
  if [[ -n "$STAGE" ]] && ! rm -rf "$STAGE" 2>/dev/null; then
    printf '{"warning":{"code":"cleanup_failed","message":"publish-plugin: could not remove the staging directory — remove the publish-plugin directory under the temp directory by hand"}}\n' >&2
  fi
  return 0
}

# Copies every tracked file present on disk under <root> into <dest>.
stage_tree() { # <root> <dest>
  local root="$1" dest="$2" f
  git -C "$root" ls-files -z > "$STAGE/tracked" 2>/dev/null || return 1
  : > "$STAGE/present" || return 1
  while IFS= read -r -d '' f; do
    if [[ -e "$root/$f" ]]; then
      printf '%s\0' "$f" >> "$STAGE/present" || return 1
    fi
  done < "$STAGE/tracked"
  [[ -s "$STAGE/present" ]] || return 1
  mkdir "$dest" || return 1
  tar -C "$root" --null -T "$STAGE/present" -cf "$STAGE/tree.tar" 2>/dev/null || return 1
  tar -C "$dest" -xf "$STAGE/tree.tar" 2>/dev/null || return 1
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
  local root out files rc=0
  if ! root="$(dirname "${BASH_SOURCE[0]}")" || ! root="$(cd "$root/.." 2>/dev/null && pwd)"; then
    fail setup_error "publish-plugin: cannot resolve the repository root — run it from a clone as: bash scripts/publish-plugin.sh"
    return 1
  fi
  if ! command -v tessl >/dev/null 2>&1; then
    fail setup_error "publish-plugin: tessl is not on PATH — install the Tessl CLI (tesslio/setup-tessl in CI), then rerun"
    return 1
  fi
  if ! command -v git >/dev/null 2>&1; then
    fail setup_error "publish-plugin: git is not on PATH, so the tracked files cannot be staged and nothing was published — install git, then rerun"
    return 1
  fi
  trap cleanup EXIT
  if ! STAGE="$(mktemp -d -t publish-plugin.XXXXXX 2>/dev/null)"; then
    STAGE=""
    fail setup_error "publish-plugin: cannot create a staging directory, so nothing was published — check TMPDIR, free space and permissions, then rerun"
    return 1
  fi
  local tree="$STAGE/plugin"
  if ! stage_tree "$root" "$tree"; then
    fail setup_error "publish-plugin: cannot copy the tracked files of ${root} into the staging directory, so nothing was published — run it from a git clone with free space under TMPDIR, then rerun"
    return 1
  fi
  out="$(bash "$root/scripts/bundle-rexlead.sh" --output "$tree/$BUNDLE_REL")" || rc=$?
  if (( rc != 0 )) || [[ ! -f "$tree/$BUNDLE_REL" ]]; then
    fail setup_error "publish-plugin: the rexlead source bundle was not written (bundle-rexlead.sh exited ${rc}), so nothing was published — fix the error above, then rerun"
    return 1
  fi
  files="${out##*\"files\":}"
  files="${files%\}}"
  if [[ ! "$files" =~ ^[1-9][0-9]*$ ]]; then
    fail setup_error "publish-plugin: bundle-rexlead.sh did not report its file count, so nothing was published — run bash scripts/bundle-rexlead.sh --output <file> and read its answer, then rerun"
    return 1
  fi
  if ! cd "$tree" 2>/dev/null; then
    fail setup_error "publish-plugin: cannot enter the staging directory, so nothing was published — check TMPDIR permissions, then rerun"
    return 1
  fi
  tessl "${publish_args[@]}" >&2 || rc=$?
  if (( rc != 0 )); then
    fail publish_failed "publish-plugin: tessl ${publish_args[*]} exited ${rc}, so the version is not confirmed published — read its output above, then rerun the publish"
    return 1
  fi
  # In a subshell: a printf that fails leaves its text in this shell's buffer, to surface in the error below.
  if ! ( printf '{"published":%s,"files":%s}\n' "$published" "$files" ) 2>/dev/null; then
    fail publish_unreported "publish-plugin: tessl ${publish_args[*]} exited 0 but the answer cannot be written to stdout — do not rerun the publish; read the registry version to confirm it"
    return 1
  fi
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
