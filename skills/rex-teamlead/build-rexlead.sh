#!/usr/bin/env bash
# Build the Rust rexlead binary on first use into a private per-user cache
# and print where it is (docs/adr/0047-rexlead-in-rust.md). Not yet wired
# into rex-team.sh, which still runs the Python implementation.
#
# Contract:
#   argv  : none.
#   stdout: {"binary":"<absolute path>","built":<bool>} on success; built
#           is false when a cached binary for this source answered.
#   stderr: {"error":{"code","message"}} on failure, and nothing else:
#           cargo's own output goes to the build log the message names,
#           never to the terminal, as it may echo URLs with credentials.
#   exit  : 0 the binary is ready; 1 setup_error; 2 usage_error.
#   cache : ~/Library/Caches/coding-policy/rexlead (mode 0700). A binary
#           lives at <arch>-<key>/rexlead, keyed by the SHA-256 of
#           Cargo.toml, Cargo.lock, src/ and BUILD_RECIPE. The renamed
#           binary is the only ready marker; there is no metadata file.
#   writes: only under the cache. The plugin directory may be read-only.
#   env   : HOME locates the cache; PATH locates cargo. cargo runs from the
#           cache with `env -i` and the variables CARGO_PASSTHROUGH names,
#           so a consumer's .cargo/config.toml, rust-toolchain.toml,
#           RUSTFLAGS or wrapper never reaches the build.
# A warm cache needs no cargo and no network. A cold build needs cargo
# 1.100+ and, when the lock names crates the cache lacks, the network.
# Concurrent first runs each build in their own staging directory and
# publish with an atomic rename, so a reader never sees a partial binary.
# Runs under macOS /bin/bash 3.2.
set -euo pipefail

#: Bump when the build steps below change, so cached binaries rebuild.
readonly BUILD_RECIPE=1
#: The only platform rexlead builds on (ADR 0047): macOS on Apple Silicon.
readonly SUPPORTED_ARCH=arm64
readonly CARGO_TARGET_TRIPLE=aarch64-apple-darwin
#: Environment variables passed to cargo besides HOME, PATH and the cache's own.
readonly CARGO_PASSTHROUGH="TMPDIR USER LOGNAME LANG RUSTUP_HOME RUSTUP_TOOLCHAIN CARGO_NET_OFFLINE http_proxy https_proxy HTTP_PROXY HTTPS_PROXY all_proxy ALL_PROXY no_proxy NO_PROXY SSL_CERT_FILE SSL_CERT_DIR"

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

# Staging paths this run removes on exit.
STAGE=""
STAGED=""
cleanup() {
  if [[ -n "$STAGED" ]]; then rm -f "$STAGED"; fi
  if [[ -n "$STAGE" ]]; then rm -rf "$STAGE"; fi
  return 0
}

# The source files a build reads, relative to <source>, one per line, sorted.
source_files() { # <source>
  local src="$1" listing
  if ! listing="$(cd "$src" && find src -type f)"; then
    return 1
  fi
  printf '%s\n' Cargo.toml Cargo.lock
  printf '%s\n' "$listing" | LC_ALL=C sort
}

# The cache key of the files under <source> that <files> lists.
source_key() { # <source> <files>
  local src="$1" files="$2" f digest
  {
    printf 'recipe %s\n' "$BUILD_RECIPE"
    while IFS= read -r f; do
      if ! digest="$(shasum -a 256 < "$src/$f")"; then
        return 1
      fi
      printf '%s  %s\n' "${digest%% *}" "$f"
    done <<< "$files"
  } | shasum -a 256 | cut -d' ' -f1
}

# Runs cargo from <dir> with only the allowed environment; output to <log>.
run_cargo() { # <cargo> <cache> <dir> <log> <cargo args...>
  local cargo="$1" cache="$2" dir="$3" log="$4" name
  shift 4
  local -a env_args=("HOME=$HOME" "PATH=$PATH" "CARGO_HOME=$cache/cargo-home" "CARGO_TARGET_DIR=$dir/target")
  for name in $CARGO_PASSTHROUGH; do
    if [[ -n "${!name+set}" ]]; then env_args+=("$name=${!name}"); fi
  done
  (cd "$dir" && env -i "${env_args[@]}" "$cargo" "$@") >> "$log" 2>&1
}

main() {
  if (( $# > 0 )); then
    fail usage_error "build-rexlead: takes no arguments — run it as \`bash build-rexlead.sh\`"
    return 2
  fi
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"
  if [[ "$os" != Darwin || "$arch" != "$SUPPORTED_ARCH" ]]; then
    fail setup_error "build-rexlead: rexlead builds only on macOS on Apple Silicon (this is ${os} ${arch}) — run the team commands through rex-team.sh, which uses the Python implementation"
    return 1
  fi
  if [[ -z "${HOME:-}" ]]; then
    fail setup_error "build-rexlead: HOME is not set — run it from a login shell so the cache under ~/Library/Caches can be found"
    return 1
  fi

  local skill_dir src
  if ! skill_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; then
    fail setup_error "build-rexlead: cannot resolve the script's own directory — run it by its full path from the installed plugin"
    return 1
  fi
  src="${skill_dir}/rexlead-rs"
  if [[ ! -f "$src/Cargo.toml" || ! -f "$src/Cargo.lock" || ! -d "$src/src" ]]; then
    fail setup_error "build-rexlead: the Rust source is missing from ${src} — reinstall the plugin with \`tessl install gamussa/coding-policy\`"
    return 1
  fi

  local files key cache entry
  if ! files="$(source_files "$src")" || ! key="$(source_key "$src" "$files")"; then
    fail setup_error "build-rexlead: cannot read the Rust source under ${src} — check its permissions or reinstall the plugin"
    return 1
  fi
  cache="${HOME}/Library/Caches/coding-policy/rexlead"
  entry="${cache}/${arch}-${key}"
  if [[ -x "$entry/rexlead" ]]; then
    printf '{"binary":"%s","built":false}\n' "$(json_escape "$entry/rexlead")"
    return 0
  fi

  umask 077
  trap cleanup EXIT
  if ! mkdir -p "$cache" 2>/dev/null || ! STAGE="$(mktemp -d "$cache/.stage.XXXXXX" 2>/dev/null)"; then
    fail setup_error "build-rexlead: cannot write the cache ${cache} — make it writable by $(id -un) (\`ls -ld ${cache%/*}\`), then rerun"
    return 1
  fi

  local cargo
  if ! cargo="$(command -v cargo)"; then
    fail setup_error "build-rexlead: cargo not found on PATH — install Rust 1.100 or later (\`brew install rust\` or https://rustup.rs), then rerun; the binary builds once per plugin version"
    return 1
  fi

  local f snapshot="$STAGE/source" snapshot_key log
  while IFS= read -r f; do
    if ! mkdir -p "$snapshot/$(dirname "$f")" || ! cp "$src/$f" "$snapshot/$f"; then
      fail setup_error "build-rexlead: cannot copy ${src}/${f} into the cache ${cache} — check free space and permissions, then rerun"
      return 1
    fi
  done <<< "$files"
  if ! snapshot_key="$(source_key "$snapshot" "$files")" || [[ "$snapshot_key" != "$key" ]]; then
    fail setup_error "build-rexlead: the Rust source under ${src} changed while it was copied — rerun once the plugin update finishes"
    return 1
  fi

  # The log outlives a failed run so the message can name it; a success removes it.
  if ! log="$(mktemp "$cache/build-log.XXXXXX")"; then
    fail setup_error "build-rexlead: cannot write the cache ${cache} — check free space and permissions, then rerun"
    return 1
  fi
  if ! run_cargo "$cargo" "$cache" "$STAGE" "$log" --version; then
    fail setup_error "build-rexlead: \`${cargo} --version\` failed — set up a working Rust toolchain (\`rustup default stable\` for rustup), then rerun; cargo's output is in ${log}"
    return 1
  fi
  if ! run_cargo "$cargo" "$cache" "$STAGE" "$log" fetch --locked --manifest-path "$snapshot/Cargo.toml"; then
    fail setup_error "build-rexlead: cargo could not fetch the crates Cargo.lock names — the first build needs the network once; check the connection and proxy settings, then rerun; cargo's output is in ${log}"
    return 1
  fi
  if ! run_cargo "$cargo" "$cache" "$STAGE" "$log" build --release --locked --offline --target "$CARGO_TARGET_TRIPLE" --manifest-path "$snapshot/Cargo.toml"; then
    fail setup_error "build-rexlead: cargo could not build rexlead — it needs Rust 1.100 or later (\`cargo --version\`) and the Xcode command line tools (\`xcode-select -p\`); cargo's output is in ${log}"
    return 1
  fi

  local built="$STAGE/target/$CARGO_TARGET_TRIPLE/release/rexlead"
  if ! mkdir -p "$entry" || ! STAGED="$(mktemp "$entry/.rexlead.XXXXXX")" \
    || ! cp "$built" "$STAGED" || ! chmod 700 "$STAGED" || ! mv -f "$STAGED" "$entry/rexlead"; then
    fail setup_error "build-rexlead: cannot publish the binary into ${entry} — check free space and permissions under ${cache}, then rerun"
    return 1
  fi
  STAGED=""
  rm -f "$log"
  printf '{"binary":"%s","built":true}\n' "$(json_escape "$entry/rexlead")"
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
