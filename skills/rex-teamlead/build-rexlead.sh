#!/usr/bin/env bash
# Build the Rust rexlead binaries on first use into a private per-user
# cache and print where they are (docs/adr/0047-rexlead-in-rust.md).
# rex-team.sh runs it before every command; hooks/rex-team-stop.sh runs it
# with --locate and hooks/rex-team-status.sh with --locate --path, never
# building.
#
# Source: the crate under rexlead/ beside this script when it is there (a
# clone, a local-source install), else the bundle rexlead-source.txt beside
# it (docs/adr/0060-rexlead-source-bundle.md): the Tessl registry serves an
# installed plugin without .rs, .toml and .lock files, so a registry install
# carries the crate only as that bundle. scripts/publish-plugin.sh writes it
# into its staging copy with scripts/bundle-rexlead.sh; it is never committed.
#
# Contract:
#   argv  : none; --unpack <dir>: write the crate's build inputs, verified,
#           into the existing directory <dir> and answer
#           {"unpacked":"<dir>","files":<n>} without building; <dir> is
#           empty, or already holds exactly this source (a repeat changes
#           nothing), and anything else in it is usage_error;
#           --locate: answer only binaries already built and
#           private, never running cargo, creating or removing anything,
#           or taking a lock; none ready answers the code `not_built`;
#           --locate --path: the same lookup and answer, plus the bare
#           path on descriptor 3, which must be open (else usage_error).
#   stdout: {"binary":"<absolute path>","stop":"<absolute path>","built":<bool>}
#           on success: `binary` is rexlead, `stop` is rexlead-stop, the
#           Stop gate; built is false when cached binaries answered.
#           With --unpack: {"unpacked":"<dir>","files":<n>} instead.
#   fd 3  : with --locate --path, on success only: the rexlead path and a
#           newline, unescaped, so a shell caller without a JSON parser
#           takes it whole from `$(... 3>&1 1>/dev/null)`.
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
#   exit  : 0 the binaries are ready, or with --unpack the source is in
#           <dir>; 1 setup_error or not_built; 2 usage_error. A failed
#           --unpack leaves <dir> empty, so a rerun starts over.
#   cache : ~/Library/Caches/coding-policy/rexlead (mode 0700). The
#           binaries live at <arch>-<key>/rexlead and rexlead-stop, keyed by
#           the SHA-256 of Cargo.toml, Cargo.lock, src/ and BUILD_RECIPE, or
#           of the bundle and BUILD_RECIPE when the bundle is the source.
#           rexlead-stop is published first and rexlead last, so a present
#           rexlead is the only ready marker; there is no metadata file.
#           Every cache directory and the binary must belong to this user,
#           be no symlink and be writable by nobody else; anything else is
#           refused, never repaired or used.
#   writes: only under the cache, and with --unpack only under <dir> and a
#           temporary directory removed on exit. The
#           plugin directory may be read-only.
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
readonly BUILD_RECIPE=2
#: The only platform rexlead builds on (ADR 0047): macOS on Apple Silicon.
readonly SUPPORTED_ARCH=arm64
readonly CARGO_TARGET_TRIPLE=aarch64-apple-darwin
#: First line of a source bundle this script reads (ADR 0060).
readonly BUNDLE_FORMAT="rexlead-source 1"
#: One index line: `file <sha256> <bytes> <path>`, the path a build input.
readonly BUNDLE_INDEX_LINE='^file [0-9a-f]{64} (0|[1-9][0-9]{0,11}) (Cargo\.toml|Cargo\.lock|src/[A-Za-z0-9_./-]+)$'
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
# An empty --unpack directory being filled: emptied again unless the unpack finished.
UNPACKING=""
# Under `set -e` a failing rm here would end the trap with rm's status.
cleanup() {
  if [[ -n "$UNPACKING" ]] && ! rm -rf "$UNPACKING/Cargo.toml" "$UNPACKING/Cargo.lock" "$UNPACKING/src" 2>/dev/null; then
    warn cleanup_failed "build-rexlead: could not empty the half-written ${UNPACKING} — empty it by hand or pass a new directory, then rerun"
  fi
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

# The cache key of the files under <source> that <files> lists: one
# shasum run over every file, so --locate stays cheap on every stop.
source_key() { # <source> <files>
  local src="$1" files="$2" digests f
  local -a list=()
  while IFS= read -r f; do list+=("$f"); done <<< "$files"
  if ! digests="$(cd "$src" 2>/dev/null && shasum -a 256 -- "${list[@]}" 2>/dev/null)"; then
    return 1
  fi
  printf 'recipe %s\n%s\n' "$BUILD_RECIPE" "$digests" | shasum -a 256 | cut -d' ' -f1
}

# The index lines of <bundle>, one per line, after checking the format line,
# every index line and the `data` marker. Fails on anything else.
bundle_index() { # <bundle>
  local LC_ALL=C line seen_format=false
  # The braces carry the redirect: a failed `<` reports from the shell itself.
  { while IFS= read -r line; do
    if [[ "$seen_format" == false ]]; then
      [[ "$line" == "$BUNDLE_FORMAT" ]] || return 1
      seen_format=true
      continue
    fi
    if [[ "$line" == data ]]; then return 0; fi
    [[ "$line" =~ $BUNDLE_INDEX_LINE && "$line" != *..* ]] || return 1
    printf '%s\n' "$line"
  done < "$1"; } 2>/dev/null
  return 1
}

# The cache key of <bundle>: its digest and the recipe.
bundle_key() { # <bundle>
  local digest
  if ! { digest="$(shasum -a 256 < "$1")"; } 2>/dev/null; then
    return 1
  fi
  printf 'recipe %s\nbundle %s\n' "$BUILD_RECIPE" "${digest%% *}" | shasum -a 256 | cut -d' ' -f1
}

# Writes every file <bundle> holds under <dest>, each checked against the
# digest its index line names; the bundle must hold both manifests, a source
# file and not one byte more than the index accounts for.
unpack_bundle() { # <bundle> <dest>
  local LC_ALL=C bundle="$1" dest="$2" index line sha bytes path got size
  local offset has_toml=false has_lock=false has_src=false
  if ! index="$(bundle_index "$bundle")" || [[ -z "$index" ]]; then
    return 1
  fi
  offset=$(( ${#BUNDLE_FORMAT} + 1 + 5 ))
  while IFS= read -r line; do offset=$(( offset + ${#line} + 1 )); done <<< "$index"
  while IFS=' ' read -r _ sha bytes path; do
    case "$path" in
      Cargo.toml) has_toml=true ;;
      Cargo.lock) has_lock=true ;;
      *) has_src=true ;;
    esac
    if ! mkdir -p "$dest/$(dirname "$path")" 2>/dev/null \
      || ! head -c "$(( offset + bytes ))" "$bundle" 2>/dev/null | tail -c "$bytes" > "$dest/$path" 2>/dev/null; then
      return 1
    fi
    if (( bytes == 0 )) && ! : > "$dest/$path" 2>/dev/null; then return 1; fi
    if ! { got="$(shasum -a 256 < "$dest/$path")"; } 2>/dev/null || [[ "${got%% *}" != "$sha" ]]; then
      return 1
    fi
    offset=$(( offset + bytes ))
  done <<< "$index"
  if ! { size="$(wc -c < "$bundle")"; } 2>/dev/null || (( size != offset )); then
    return 1
  fi
  [[ "$has_toml" == true && "$has_lock" == true && "$has_src" == true ]]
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

# The success answer for the binaries in <entry>.
answer() { # <entry> <built>
  printf '{"binary":"%s","stop":"%s","built":%s}\n' "$(json_escape "$1/rexlead")" "$(json_escape "$1/rexlead-stop")" "$2"
}

main() {
  local locate=false path_only=false unpack_to="" f
  if (( $# == 2 )) && [[ "$1" == --unpack && -n "$2" ]]; then
    unpack_to="$2"
  elif (( $# == 1 )) && [[ "$1" == --locate ]]; then
    locate=true
  elif (( $# == 2 )) && [[ "$1" == --locate && "$2" == --path ]]; then
    locate=true
    path_only=true
    if ! { : >&3; } 2>/dev/null; then
      fail usage_error "build-rexlead: --locate --path writes the path to descriptor 3, which is not open — run it as \`bash build-rexlead.sh --locate --path 3>&1 1>/dev/null\` to read the path"
      return 2
    fi
  elif (( $# > 0 )); then
    fail usage_error "build-rexlead: takes no argument but --locate, --locate --path or --unpack <dir> — run it as \`bash build-rexlead.sh\`, \`bash build-rexlead.sh --locate\`, \`bash build-rexlead.sh --locate --path\` or \`bash build-rexlead.sh --unpack <dir>\`"
    return 2
  fi
  local os arch
  if ! os="$(uname -s 2>/dev/null)" || ! arch="$(uname -m 2>/dev/null)"; then
    fail setup_error "build-rexlead: uname failed, so the platform is unknown — check that /usr/bin/uname runs, then rerun"
    return 1
  fi
  if [[ "$os" != Darwin || "$arch" != "$SUPPORTED_ARCH" ]]; then
    fail setup_error "build-rexlead: rexlead builds and runs only on macOS on Apple Silicon (this is ${os} ${arch}) — run the Rex team lead from a Mac with Apple Silicon"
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
  src="${skill_dir}/rexlead"
  local bundle="${skill_dir}/rexlead-source.txt" from_bundle=false
  if [[ ! -f "$src/Cargo.toml" || ! -f "$src/Cargo.lock" || ! -d "$src/src" ]]; then
    if [[ ! -f "$bundle" ]]; then
      fail setup_error "build-rexlead: the Rust source is missing: neither ${src} nor the bundle ${bundle} is there — reinstall the plugin with \`tessl install gamussa/coding-policy\`"
      return 1
    fi
    from_bundle=true
  fi

  local files="" key base cache entry dir
  if [[ "$from_bundle" == true ]]; then
    if ! key="$(bundle_key "$bundle")" || [[ -z "$key" ]]; then
      fail setup_error "build-rexlead: cannot read the Rust source bundle ${bundle} — check its permissions or reinstall the plugin with \`tessl install gamussa/coding-policy\`"
      return 1
    fi
  elif ! files="$(source_files "$src")" || ! key="$(source_key "$src" "$files")"; then
    fail setup_error "build-rexlead: cannot read the Rust source under ${src} — check its permissions or reinstall the plugin"
    return 1
  fi

  if [[ -n "$unpack_to" ]]; then
    if [[ ! -d "$unpack_to" || -L "$unpack_to" ]]; then
      fail usage_error "build-rexlead: --unpack needs an existing directory, and ${unpack_to} is not one — create it first (\`mkdir -p ${unpack_to}\`), then rerun"
      return 2
    fi
    # Unpacked into a private directory first: nothing is written through
    # whatever <dir> already holds.
    trap cleanup EXIT
    if ! STAGE="$(mktemp -d 2>/dev/null)" || ! mkdir "$STAGE/source" 2>/dev/null; then
      fail setup_error "build-rexlead: cannot create a temporary directory — check TMPDIR (${TMPDIR:-/tmp}) and free space, then rerun"
      return 1
    fi
    local tree="$STAGE/source" unpacked entries links count
    if [[ "$from_bundle" == true ]]; then
      if ! unpack_bundle "$bundle" "$tree"; then
        fail setup_error "build-rexlead: the Rust source bundle ${bundle} is damaged — reinstall the plugin with \`tessl install gamussa/coding-policy\`, then rerun"
        return 1
      fi
    else
      while IFS= read -r f; do
        if ! mkdir -p "$tree/$(dirname "$f")" 2>/dev/null || ! cp "$src/$f" "$tree/$f" 2>/dev/null; then
          fail setup_error "build-rexlead: cannot copy ${src}/${f} into ${tree} — check free space and permissions, then rerun"
          return 1
        fi
      done <<< "$files"
    fi
    if ! unpacked="$(cd "$tree" 2>/dev/null && find . -type f 2>/dev/null)" || ! count="$(printf '%s\n' "$unpacked" | wc -l)"; then
      fail setup_error "build-rexlead: cannot list the unpacked source under ${tree} — check TMPDIR and free space, then rerun"
      return 1
    fi
    if ! entries="$(ls -A "$unpack_to" 2>/dev/null)" || ! links="$(find "$unpack_to" -type l 2>/dev/null)"; then
      fail usage_error "build-rexlead: cannot list ${unpack_to} — check its permissions or pass a new directory (\`mktemp -d\`), then rerun"
      return 2
    fi
    if [[ -z "$entries" ]]; then
      UNPACKING="$unpack_to"
      while IFS= read -r f; do
        if ! mkdir -p "$unpack_to/$(dirname "$f")" 2>/dev/null || ! cp "$tree/$f" "$unpack_to/$f" 2>/dev/null; then
          fail setup_error "build-rexlead: cannot write ${f#./} into ${unpack_to} — check free space and permissions, then rerun"
          return 1
        fi
      done <<< "$unpacked"
    else
      # Holding exactly this source already is a finished unpack; anything else is refused unread.
      local same=0
      if [[ -z "$links" ]]; then
        diff -r -q "$tree" "$unpack_to" >/dev/null 2>&1 || same=$?
      fi
      if (( same > 1 )); then
        fail setup_error "build-rexlead: cannot compare ${unpack_to} with the source (\`diff\` exited ${same}) — check its permissions or pass a new directory (\`mktemp -d\`), then rerun"
        return 1
      fi
      if [[ -n "$links" ]] || (( same == 1 )); then
        fail usage_error "build-rexlead: --unpack needs an empty directory or one holding exactly this source, and ${unpack_to} is neither — pass a new one (\`mktemp -d\`), then rerun"
        return 2
      fi
    fi
    # In a subshell: a printf that fails leaves its text in this shell's buffer, to surface in the error below.
    local answer_line
    printf -v answer_line '{"unpacked":"%s","files":%s}' "$(json_escape "$unpack_to")" "$(( count ))"
    if ! ( printf '%s\n' "$answer_line" ) 2>/dev/null; then
      fail setup_error "build-rexlead: cannot write the answer to stdout, so the unpack is not confirmed and a directory it filled was emptied again — rerun with stdout open"
      return 1
    fi
    UNPACKING=""
    return 0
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
    for f in rexlead rexlead-stop; do
      if ! private_binary "$entry/$f"; then
        unsafe "$entry/$f"
        return 1
      fi
    done
    if [[ "$path_only" == true ]] && ! { printf '%s\n' "$entry/rexlead" >&3; } 2>/dev/null; then
      fail setup_error "build-rexlead: could not write the rexlead path to descriptor 3 — keep descriptor 3 open and readable until the script exits"
      return 1
    fi
    answer "$entry" false
    return 0
  fi
  if [[ "$locate" == true ]]; then
    fail not_built "build-rexlead: rexlead is not built for this plugin version yet — run any \`rex-team.sh\` command once to build it"
    return 1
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

  local snapshot="$STAGE/source" snapshot_key
  if [[ "$from_bundle" == true ]]; then
    if ! mkdir -p "$snapshot" 2>/dev/null || ! unpack_bundle "$bundle" "$snapshot"; then
      fail setup_error "build-rexlead: the Rust source bundle ${bundle} is damaged, or the cache ${cache} is full or not writable — reinstall the plugin with \`tessl install gamussa/coding-policy\`, then rerun"
      return 1
    fi
    if ! snapshot_key="$(bundle_key "$bundle")" || [[ "$snapshot_key" != "$key" ]]; then
      fail setup_error "build-rexlead: the Rust source bundle ${bundle} changed while it was unpacked — rerun once the plugin update finishes"
      return 1
    fi
  else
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
  fi

  # The staging snapshot is gone after exit, so the by-hand command reads
  # the plugin's manifest and writes its target outside the plugin. It clears
  # the environment as run_cargo does, naming variables unexpanded so no value
  # (a proxy's credentials) is printed.
  local q_cache q_cargo q_manifest by_hand name rc=0
  printf -v q_cache '%q' "$cache"
  printf -v q_cargo '%q' "$cargo"
  printf -v q_manifest '%q' "$src/Cargo.toml"
  by_hand=""
  if [[ "$from_bundle" == true ]]; then
    # No manifest exists on disk in bundle mode: the command unpacks one first.
    local q_script
    printf -v q_script '%q' "$skill_dir/build-rexlead.sh"
    # shellcheck disable=SC2016 # printed for the operator's shell to expand, not this one
    q_manifest='"$src"/Cargo.toml'
    by_hand="src=\"\$(mktemp -d)\" && bash ${q_script} --unpack \"\$src\" >/dev/null && "
  fi
  by_hand+="cd ${q_cache} && env -i HOME=\"\$HOME\" PATH=\"\$PATH\" CARGO_HOME=${q_cache}/cargo-home"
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

  local built="$STAGE/target/$CARGO_TARGET_TRIPLE/release"
  if [[ -e "$entry" || -L "$entry" ]] && ! private_dir "$entry"; then
    unsafe "$entry"
    return 1
  fi
  for f in rexlead-stop rexlead; do
    if [[ -e "$entry/$f" || -L "$entry/$f" ]] && ! private_binary "$entry/$f"; then
      unsafe "$entry/$f"
      return 1
    fi
  done
  if ! mkdir -p "$entry" 2>/dev/null || ! private_dir "$entry"; then
    fail setup_error "build-rexlead: cannot publish the binaries into ${entry} — check free space and permissions under ${cache}, then rerun"
    return 1
  fi
  # rexlead goes last: its presence is the ready marker.
  for f in rexlead-stop rexlead; do
    if ! STAGED="$(mktemp "$entry/.${f}.XXXXXX" 2>/dev/null)" || ! cp "$built/$f" "$STAGED" 2>/dev/null \
      || ! chmod 700 "$STAGED" 2>/dev/null || ! mv -f "$STAGED" "$entry/$f" 2>/dev/null; then
      fail setup_error "build-rexlead: cannot publish ${f} into ${entry} — check free space and permissions under ${cache}, then rerun"
      return 1
    fi
    STAGED=""
  done
  answer "$entry" true
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
