#!/usr/bin/env bash
# Install a pinned `acr` release into a directory, checksum-verified.
#
# Downloads the release's tarball for this machine and `checksums.txt` with
# `gh release download`, checks the tarball's SHA-256 against checksums.txt,
# unpacks the `acr` binary into <dest> and confirms `acr version` reports the
# pinned version. A mismatch or a missing asset installs nothing.
#
# Usage: scripts/install-acr.sh <version> <dest-dir>
#   version   a release tag of jbaruch/agentic-context-registry, `vMAJOR.MINOR.PATCH`
#   dest-dir  created when absent; receives `acr`
# stdout: {"installed": true, "version": "<version>", "path": "<dest>/acr"}
# stderr: an actionable diagnostic on failure.
# Exit:   0 installed; 1 download, checksum, unpack or version check failed;
#         2 usage error or a missing tool or an unsupported platform.
set -euo pipefail

readonly ACR_REPO="jbaruch/agentic-context-registry"
TMPD=""

cleanup() {
  if [[ -n "$TMPD" ]] && ! rm -rf "$TMPD"; then echo "warning: could not remove ${TMPD}" >&2; fi
  return 0
}

main() {
  if [[ $# -ne 2 ]]; then echo "usage: $0 <version> <dest-dir>" >&2; return 2; fi
  local version="$1" dest="$2" os arch asset sum want got
  [[ "$version" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] \
    || { echo "error: version '${version}' is not a vMAJOR.MINOR.PATCH release tag" >&2; return 2; }
  for t in gh jq tar; do
    command -v "$t" >/dev/null 2>&1 || { echo "error: ${t} is not installed — install it and re-run" >&2; return 2; }
  done
  case "$(uname -s)" in Linux) os=linux ;; Darwin) os=darwin ;; *) echo "error: unsupported OS $(uname -s) — acr ships linux and darwin builds" >&2; return 2 ;; esac
  case "$(uname -m)" in x86_64|amd64) arch=amd64 ;; arm64|aarch64) arch=arm64 ;; *) echo "error: unsupported CPU $(uname -m)" >&2; return 2 ;; esac
  asset="acr-${os}-${arch}.tar.gz"
  if command -v sha256sum >/dev/null 2>&1; then sum="sha256sum"; elif command -v shasum >/dev/null 2>&1; then sum="shasum -a 256"; else
    echo "error: neither sha256sum nor shasum is installed" >&2; return 2
  fi

  TMPD=$(mktemp -d) || { echo "error: cannot create a temp directory" >&2; return 1; }
  trap cleanup EXIT
  gh release download "$version" --repo "$ACR_REPO" --pattern "$asset" --pattern checksums.txt --dir "$TMPD" >&2 \
    || { echo "error: cannot download ${asset} and checksums.txt of ${ACR_REPO} ${version} — check the tag exists and gh is authenticated" >&2; return 1; }
  want=$(awk -v a="$asset" '$2 == a { print $1; exit }' "$TMPD/checksums.txt") \
    || { echo "error: cannot read checksums.txt" >&2; return 1; }
  [[ -n "$want" ]] || { echo "error: checksums.txt lists no digest for ${asset} — the release is incomplete; do not install" >&2; return 1; }
  got=$($sum "$TMPD/$asset" | awk '{ print $1 }') || { echo "error: cannot hash ${asset}" >&2; return 1; }
  [[ "$got" == "$want" ]] || { echo "error: ${asset} digest ${got} differs from checksums.txt ${want} — nothing installed" >&2; return 1; }
  mkdir -p "$dest" || { echo "error: cannot create ${dest}" >&2; return 1; }
  tar -xzf "$TMPD/$asset" -C "$dest" acr \
    || { echo "error: ${asset} holds no 'acr' binary — nothing installed" >&2; return 1; }
  chmod +x "$dest/acr" || { echo "error: cannot make ${dest}/acr executable" >&2; return 1; }
  got=$("$dest/acr" version) || { echo "error: the installed acr does not run" >&2; return 1; }
  got="${got%% *}"
  [[ "v${got#v}" == "$version" ]] \
    || { echo "error: the installed acr reports '${got}', expected ${version}" >&2; return 1; }
  jq -n --arg v "$version" --arg p "$dest/acr" '{installed: true, version: $v, path: $p}'
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
