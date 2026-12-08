#!/usr/bin/env bash
# Build the Rust rexlead binary on first use into a private per-user cache
# and print where it is (docs/adr/0047-rexlead-in-rust.md). Not yet wired
# into rex-team.sh, which still runs the Python implementation.
#
# Contract:
#   argv  : none.
#   stdout: {"binary":"<absolute path>","built":<bool>} on success; built
#           is false when a cached binary for this source answered.
#   stderr: one {"error":{"code","message"}} line on failure, and nothing
#           else: tool diagnostics are dropped for the message's own advice.
#           A failed cargo step's message names the step, cargo's exit
#           status and the command to run by hand to see cargo's output,
#           under the same cleared environment; it names variables such as
#           "$HOME" unexpanded, so it prints no variable's value.
#           A staging path the exit cleanup cannot remove adds one
#           {"warning":{"code":"cleanup_failed","message"}} line naming it,
#           on success or failure; it never changes the exit status.
#   output: cargo's stdout and stderr go to /dev/null. No file, cache entry
#           or envelope ever holds them, so a credential cargo prints is
#           never persisted.
#   exit  : 0 the binary is ready; 1 setup_error; 2 usage_error.
#   cache : ~/Library/Caches/coding-policy/rexlead (mode 0700). A binary
#           lives at <arch>-<key>/rexlead, keyed by the SHA-256 of
#           Cargo.toml, Cargo.lock, src/ and BUILD_RECIPE. The renamed
#           binary is the only ready marker; there is no metadata file.
#           Every cache directory and the binary must belong to this user,
#           be no symlink and be writable by nobody else; anything else is
#           refused, never repaired or used.
#   writes: only under the cache. The plugin directory may be read-only.
#   env   : HOME locates the cache; PATH locates cargo. cargo runs from the
#           cache with `env -i` and the variables CARGO_PASSTHROUGH names,
#           so the calling project's .cargo/config.toml and
#           rust-toolchain.toml, RUSTFLAGS and wrappers never reach the
#           build. Config on the cache's own ancestor path still does: cargo
#           and rustup search every parent of the cache, so
#           ~/.cargo/config.toml, a ~/rust-toolchain.toml and rustup's
#           default and directory overrides apply.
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

warn() { # <code> <message>
  printf '{"warning":{"code":"%s","message":"%s"}}\n' "$1" "$(json_escape "$2")" >&2
}

# A directory this user alone controls: not a symlink, owned by the user,
# writable by neither group nor others.
private_dir() { # <path>
  [[ -d "$1" && ! -L "$1" && -O "$1" ]] && not_shared "$1"
}

# A cached binary: a regular executable file this user alone controls.
private_binary() { # <path>
  [[ -f "$1" && ! -L "$1" && -O "$1" && -x "$1" ]] && not_shared "$1"
}

# True when <path> is writable by neither group nor others.
not_shared() { # <path>
  local loose
  if ! loose="$(find "$1" -maxdepth 0 \( -perm -020 -o -perm -002 \) -print 2>/dev/null)"; then
    return 1
  fi
  [[ -z "$loose" ]]
}

# The nearest existing ancestor of <path>, for an unwritable-cache hint.
existing_ancestor() { # <path>
  local dir="$1"
  while [[ ! -e "$dir" && "$dir" == */* ]]; do dir="${dir%/*}"; done
  printf '%s' "${dir:-/}"
}

# Refuses a cache path that is not private to this user.
unsafe() { # <path>
  fail setup_error "build-rexlead: ${1} is not private to $(id -un 2>/dev/null) (a symlink, another owner, not the expected file type, or writable by group or others), so nothing there can be trusted — remove it (\`rm -rf ${1}\`), then rerun"
}

# Staging paths this run removes on exit.
STAGE=""
STAGED=""
# Under `set -e` a failing rm here would end the trap with rm's status.
cleanup() {
  if [[ -n "$STAGED" ]] && ! rm -f "$STAGED" 2>/dev/null; then
    warn cleanup_failed "build-rexlead: could not remove the staged binary ${STAGED} — remove it by hand (\`rm -f ${STAGED}\`)"
  fi
  if [[ -n "$STAGE" ]] && ! rm -rf "$STAGE" 2>/dev/null; then
    warn cleanup_failed "build-rexlead: could not remove the staging directory ${STAGE} — remove it by hand (\`chmod -R u+w ${STAGE} && rm -rf ${STAGE}\`)"
  fi
  return 0
}

# The source files a build reads, relative to <source>, one per line, sorted.
source_files() { # <source>
  local src="$1" listing
  if ! listing="$(cd "$src" 2>/dev/null && find src -type f 2>/dev/null)"; then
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
      if ! digest="$( { shasum -a 256 < "$src/$f"; } 2>/dev/null)"; then
        return 1
      fi
      printf '%s  %s\n' "${digest%% *}" "$f"
    done <<< "$files"
  } | shasum -a 256 | cut -d' ' -f1
}

# Runs cargo from <dir> with only the allowed environment, its output discarded.
run_cargo() { # <cargo> <cache> <dir> <cargo args...>
  local cargo="$1" cache="$2" dir="$3" name
  shift 3
  local -a env_args=("HOME=$HOME" "PATH=$PATH" "CARGO_HOME=$cache/cargo-home" "CARGO_TARGET_DIR=$dir/target")
  for name in $CARGO_PASSTHROUGH; do
    if [[ -n "${!name+set}" ]]; then env_args+=("$name=${!name}"); fi
  done
  (cd "$dir" && env -i "${env_args[@]}" "$cargo" "$@") > /dev/null 2>&1
}

main() {
  if (( $# > 0 )); then
    fail usage_error "build-rexlead: takes no arguments — run it as \`bash build-rexlead.sh\`"
    return 2
  fi
  local os arch
  if ! os="$(uname -s 2>/dev/null)" || ! arch="$(uname -m 2>/dev/null)"; then
    fail setup_error "build-rexlead: uname failed, so the platform is unknown — check that /usr/bin/uname runs, then rerun"
    return 1
  fi
  if [[ "$os" != Darwin || "$arch" != "$SUPPORTED_ARCH" ]]; then
    fail setup_error "build-rexlead: rexlead builds only on macOS on Apple Silicon (this is ${os} ${arch}) — run the team commands through rex-team.sh, which uses the Python implementation"
    return 1
  fi
  if [[ -z "${HOME:-}" ]]; then
    fail setup_error "build-rexlead: HOME is not set — run it from a login shell so the cache under ~/Library/Caches can be found"
    return 1
  fi

  local skill_dir src
  if ! skill_dir="$(dirname "${BASH_SOURCE[0]}")" || ! skill_dir="$(cd "$skill_dir" 2>/dev/null && pwd)"; then
    fail setup_error "build-rexlead: cannot resolve the script's own directory — run it by its full path from the installed plugin"
    return 1
  fi
  src="${skill_dir}/rexlead-rs"
  if [[ ! -f "$src/Cargo.toml" || ! -f "$src/Cargo.lock" || ! -d "$src/src" ]]; then
    fail setup_error "build-rexlead: the Rust source is missing from ${src} — reinstall the plugin with \`tessl install gamussa/coding-policy\`"
    return 1
  fi

  local files key base cache entry dir
  if ! files="$(source_files "$src")" || ! key="$(source_key "$src" "$files")"; then
    fail setup_error "build-rexlead: cannot read the Rust source under ${src} — check its permissions or reinstall the plugin"
    return 1
  fi
  base="${HOME}/Library/Caches/coding-policy"
  cache="${base}/rexlead"
  entry="${cache}/${arch}-${key}"
  for dir in "$base" "$cache" "$cache/cargo-home" "$entry"; do
    if [[ -e "$dir" || -L "$dir" ]] && ! private_dir "$dir"; then
      unsafe "$dir"
      return 1
    fi
  done
  if [[ -e "$entry/rexlead" || -L "$entry/rexlead" ]]; then
    if ! private_binary "$entry/rexlead"; then
      unsafe "$entry/rexlead"
      return 1
    fi
    printf '{"binary":"%s","built":false}\n' "$(json_escape "$entry/rexlead")"
    return 0
  fi

  umask 077
  trap cleanup EXIT
  if ! mkdir -p "$cache" 2>/dev/null || ! STAGE="$(mktemp -d "$cache/.stage.XXXXXX" 2>/dev/null)"; then
    fail setup_error "build-rexlead: cannot write the cache ${cache} — make it writable by $(id -un 2>/dev/null) (\`ls -ld $(existing_ancestor "$cache")\`), then rerun"
    return 1
  fi
  for dir in "$base" "$cache"; do
    if ! private_dir "$dir"; then
      unsafe "$dir"
      return 1
    fi
  done

  local cargo
  if ! cargo="$(command -v cargo)"; then
    fail setup_error "build-rexlead: cargo not found on PATH — install Rust 1.100 or later (\`brew install rust\` or https://rustup.rs), then rerun; the binary builds once per plugin version"
    return 1
  fi

  local f snapshot="$STAGE/source" snapshot_key
  while IFS= read -r f; do
    if ! mkdir -p "$snapshot/$(dirname "$f")" 2>/dev/null || ! cp "$src/$f" "$snapshot/$f" 2>/dev/null; then
      fail setup_error "build-rexlead: cannot copy ${src}/${f} into the cache ${cache} — check free space and permissions, then rerun"
      return 1
    fi
  done <<< "$files"
  if ! snapshot_key="$(source_key "$snapshot" "$files")" || [[ "$snapshot_key" != "$key" ]]; then
    fail setup_error "build-rexlead: the Rust source under ${src} changed while it was copied — rerun once the plugin update finishes"
    return 1
  fi

  # The staging snapshot is gone after exit, so the by-hand command reads
  # the plugin's manifest and writes its target outside the plugin. It clears
  # the environment as run_cargo does, naming variables unexpanded so no value
  # (a proxy's credentials) is printed.
  local q_cache q_cargo q_manifest by_hand name rc=0
  printf -v q_cache '%q' "$cache"
  printf -v q_cargo '%q' "$cargo"
  printf -v q_manifest '%q' "$src/Cargo.toml"
  by_hand="cd ${q_cache} && env -i HOME=\"\$HOME\" PATH=\"\$PATH\" CARGO_HOME=${q_cache}/cargo-home"
  for name in $CARGO_PASSTHROUGH; do
    if [[ -n "${!name+set}" ]]; then by_hand+=" ${name}=\"\$${name}\""; fi
  done
  by_hand+=" ${q_cargo}"
  run_cargo "$cargo" "$cache" "$STAGE" --version || rc=$?
  if (( rc != 0 )); then
    fail setup_error "build-rexlead: the toolchain check failed: \`cargo --version\` exited ${rc} — set up a working Rust toolchain (\`rustup default stable\` for rustup), then rerun; to see cargo's output, run \`${by_hand} --version\`"
    return 1
  fi
  run_cargo "$cargo" "$cache" "$STAGE" fetch --locked --manifest-path "$snapshot/Cargo.toml" || rc=$?
  if (( rc != 0 )); then
    fail setup_error "build-rexlead: the fetch step failed: \`cargo fetch\` exited ${rc}, so cargo could not fetch the crates Cargo.lock names — the first build needs the network once; check the connection and proxy settings, then rerun; to see cargo's output, run \`${by_hand} fetch --locked --manifest-path ${q_manifest}\`"
    return 1
  fi
  run_cargo "$cargo" "$cache" "$STAGE" build --release --locked --offline --target "$CARGO_TARGET_TRIPLE" --manifest-path "$snapshot/Cargo.toml" || rc=$?
  if (( rc != 0 )); then
    fail setup_error "build-rexlead: the build step failed: \`cargo build\` exited ${rc}, so cargo could not build rexlead — it needs Rust 1.100 or later (\`cargo --version\`) and the Xcode command line tools (\`xcode-select -p\`); to see cargo's output, run \`${by_hand} build --release --locked --offline --target ${CARGO_TARGET_TRIPLE} --manifest-path ${q_manifest} --target-dir \"\$(mktemp -d)\"\`"
    return 1
  fi

  local built="$STAGE/target/$CARGO_TARGET_TRIPLE/release/rexlead"
  if [[ -e "$entry" || -L "$entry" ]] && ! private_dir "$entry"; then
    unsafe "$entry"
    return 1
  fi
  if [[ -e "$entry/rexlead" || -L "$entry/rexlead" ]] && ! private_binary "$entry/rexlead"; then
    unsafe "$entry/rexlead"
    return 1
  fi
  if ! mkdir -p "$entry" 2>/dev/null || ! private_dir "$entry" || ! STAGED="$(mktemp "$entry/.rexlead.XXXXXX" 2>/dev/null)" \
    || ! cp "$built" "$STAGED" 2>/dev/null || ! chmod 700 "$STAGED" 2>/dev/null || ! mv -f "$STAGED" "$entry/rexlead" 2>/dev/null; then
    fail setup_error "build-rexlead: cannot publish the binary into ${entry} — check free space and permissions under ${cache}, then rerun"
    return 1
  fi
  STAGED=""
  printf '{"binary":"%s","built":true}\n' "$(json_escape "$entry/rexlead")"
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
