#!/usr/bin/env bash
# Outcome-based tests for skills/rex-teamlead/build-rexlead.sh.
#
# The script and the crate's sources are copied into a temp plugin per run,
# and every case uses its own temp HOME, so the real cache is never touched.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly and aborts with a fatal diagnostic on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Selection: cases 1-5 and 13-21 run on every host; a fake `uname` first on PATH
# reports the platform each needs. Cases 6-12 build with the real cargo and
# run only where `uname -s` is Darwin and `uname -m` is arm64, the one
# platform the script builds on; elsewhere the harness names them skipped.
# On that platform a missing cargo or jq fails the run, never skips it.
#
# Covers:
#   1. Usage            -> any argument but a lone --locate is usage_error, exit 2.
#   2. Platform         -> Linux and Intel macOS are setup_error, no cache.
#   3. Unwritable cache -> setup_error naming the cache, nothing written.
#   4. No cargo         -> setup_error naming cargo, no binary, no staging.
#   5. Missing source   -> setup_error naming the reinstall command.
#   6. Cold build       -> a read-only plugin builds into the 0700 cache, both
#                          binaries answer, the plugin tree is unchanged.
#   7. Warm cache       -> answers without cargo on PATH, built false; so
#                          does --locate.
#   8. New source       -> a changed source file builds under a new key.
#   9. Concurrent       -> three first runs all succeed with one binary and
#                          leave no staging directory.
#  10. Offline          -> a crate whose dependency is not cached fails the
#                          fetch step with a setup_error naming the log.
#  11. Compile error    -> fails the build step, publishes nothing.
#  12. Consumer config  -> a consumer's .cargo/config.toml, toolchain file
#                          and RUSTFLAGS do not reach the build.
#  13. Redaction        -> credentials cargo prints never reach the kept log
#                          or the envelope.
#  14. Unsafe cache     -> a group- or world-writable cache, a symlinked
#                          cache, a symlinked entry and a non-file binary are
#                          refused; nothing is written outside the cache.
#  15. One envelope     -> a failing uname, an unreadable source and an
#                          unwritable entry each leave one JSON object on
#                          stderr and exit 1.
#  16. Cleanup failure  -> a staging directory the exit cleanup cannot remove
#                          leaves the success exit and stdout intact and adds
#                          one cleanup_failed warning line naming it.
#  17. Staged leftover  -> a staged binary the exit cleanup cannot remove
#                          keeps the publish failure's exit and envelope,
#                          adds one cleanup_failed line, and the staging
#                          directory is still removed.
#  18. Log leftover     -> a build log a successful build cannot remove keeps
#                          exit 0 and the built answer and adds one
#                          cleanup_failed line naming the log.
#  19. Locate, not built -> not_built, exit 1; cargo never runs and nothing is
#                          created, not even the cache directory.
#  20. Locate, built    -> both binaries' paths, built false, cargo never runs
#                          and the cache is unchanged.
#  21. Locate, half     -> a cache holding rexlead without rexlead-stop is
#                          refused as unsafe, never answered.
# Cases 13-21 run everywhere, with a fake cargo whose build writes a script
# where each binary goes.
#
# Run: bash skills/rex-teamlead/tests/test_build_rexlead.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

#: The cases that need a real Apple Silicon build.
readonly MACOS_CASES=7

die() { echo "fatal: $*" >&2; exit 2; }

cleanup() {
  if [[ -n "${TMP:-}" ]]; then
    chmod -R u+w "$TMP" 2>/dev/null || echo "warn: could not make $TMP writable" >&2
    rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  fi
  return 0
}

pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

# A plugin copy: the script and the crate's build inputs, nothing else.
mk_plugin() { # <dir>
  local skill dir="$1"
  skill="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
  mkdir -p "$dir/rexlead" || die "could not create $dir"
  cp "$skill/build-rexlead.sh" "$dir/" || die "could not copy build-rexlead.sh into $dir"
  cp "$skill/rexlead/Cargo.toml" "$skill/rexlead/Cargo.lock" "$dir/rexlead/" || die "could not copy the manifests into $dir"
  cp -R "$skill/rexlead/src" "$dir/rexlead/src" || die "could not copy the sources into $dir"
}

# A fake uname reporting <os> for -s and <arch> for -m, in <bindir>.
mk_uname() { # <bindir> <os> <arch>
  mkdir -p "$1" || die "could not create $1"
  cat > "$1/uname" <<UNAME || die "could not write $1/uname"
#!/bin/sh
case "\$1" in -s) echo $2 ;; -m) echo $3 ;; *) exit 64 ;; esac
UNAME
  chmod +x "$1/uname" || die "could not chmod $1/uname"
}

# Every path and file digest under <dir>, for before/after comparison.
tree_state() { # <dir>
  (cd "$1" && find . -print | LC_ALL=C sort && find . -type f -exec shasum -a 256 {} + | LC_ALL=C sort)
}

# Runs build-rexlead.sh of <plugin> with HOME=<home>; sets OUT, ERR, RC.
build() { # <plugin> <home> [env assignments...]
  local plugin="$1" home="$2"
  shift 2
  OUT="$(env HOME="$home" "$@" bash "$plugin/build-rexlead.sh" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

# True when ERR is one setup_error envelope whose message contains <text>.
setup_error_names() { # <text>
  printf '%s' "$ERR" | jq -e --arg t "$1" '.error.code == "setup_error" and (.error.message | contains($t))' >/dev/null 2>&1
}

portable_cases() {
  local plugin="$TMP/plugin" bin="$TMP/bin-darwin" home
  mk_plugin "$plugin"
  mk_uname "$bin" Darwin arm64

  local args bad=0
  for args in now "--locate now" "now --locate"; do
    # shellcheck disable=SC2086 # each case is a word list on purpose
    OUT="$(env HOME="$TMP/h1" PATH="$bin:$PATH" bash "$plugin/build-rexlead.sh" $args 2>"$TMP/err")"; RC=$?; ERR="$(cat "$TMP/err")"
    { [[ $RC -eq 2 && -z "$OUT" && ! -e "$TMP/h1" ]] && printf '%s' "$ERR" | jq -e '.error.code == "usage_error"' >/dev/null 2>&1; } || bad=1
  done
  if (( bad == 0 )); then
    pass; else fail "usage: expected exit 2 usage_error for every argument list, last rc=$RC out=$OUT err=$ERR"; fi

  local platform os arch
  for platform in "Linux x86_64" "Darwin x86_64"; do
    os="${platform% *}" arch="${platform#* }"
    mk_uname "$TMP/bin-$os-$arch" "$os" "$arch"
    home="$TMP/h2-$os-$arch"
    build "$plugin" "$home" PATH="$TMP/bin-$os-$arch:$PATH"
    if [[ $RC -eq 1 && -z "$OUT" && ! -e "$home" ]] && setup_error_names "macOS on Apple Silicon" && setup_error_names "$os $arch"; then
      pass; else fail "platform $platform: expected setup_error and no cache, got rc=$RC out=$OUT err=$ERR"; fi
  done

  home="$TMP/h3"
  mkdir -p "$home/Library/Caches" || die "could not create $home/Library/Caches"
  chmod 555 "$home/Library/Caches" || die "could not make $home/Library/Caches read-only"
  build "$plugin" "$home" PATH="$bin:$PATH"
  if [[ $RC -eq 1 && -z "$OUT" && ! -e "$home/Library/Caches/coding-policy" ]] && setup_error_names "cannot write the cache $home/Library/Caches/coding-policy/rexlead" \
    && setup_error_names "\`ls -ld $home/Library/Caches\`"; then
    pass; else fail "unwritable cache: expected setup_error naming the cache, got rc=$RC out=$OUT err=$ERR"; fi

  local dir
  for dir in /usr/bin /bin; do
    [[ ! -e "$dir/cargo" ]] || die "$dir/cargo exists, so a PATH without cargo cannot be built here"
  done
  home="$TMP/h4"
  build "$plugin" "$home" PATH="$bin:/usr/bin:/bin"
  local cache="$home/Library/Caches/coding-policy/rexlead"
  [[ -d "$cache" ]] || die "the no-cargo case expected the cache at $cache to exist"
  if [[ $RC -eq 1 && -z "$OUT" ]] && setup_error_names "cargo not found on PATH" \
    && [[ -z "$(find "$cache" -type f -name rexlead -o -name '.stage.*')" ]]; then
    pass; else fail "no cargo: expected setup_error naming cargo and nothing published, got rc=$RC out=$OUT err=$ERR"; fi

  local bare="$TMP/bare"
  mkdir -p "$bare" || die "could not create $bare"
  cp "$plugin/build-rexlead.sh" "$bare/" || die "could not copy build-rexlead.sh into $bare"
  build "$bare" "$TMP/h5" PATH="$bin:$PATH"
  if [[ $RC -eq 1 && -z "$OUT" ]] && setup_error_names "tessl install gamussa/coding-policy"; then
    pass; else fail "missing source: expected setup_error naming the reinstall, got rc=$RC out=$OUT err=$ERR"; fi
}

# A fake cargo in <bindir>: --version and fetch succeed, fetch prints
# credential placeholders and exits 7 when <mode> is fetch-leak, and build
# writes an executable script where the release binary goes; with <mode>
# pin-stage the build also leaves a read-only directory rm -rf cannot empty,
# and with dir-binary it writes a directory there, so publishing fails. cargo runs
# under `env -i`, so the mode is written into the script.
mk_fake_cargo() { # <bindir> <mode>
  mkdir -p "$1" || die "could not create $1"
  cat > "$1/cargo" <<CARGO || die "could not write $1/cargo"
#!/bin/sh
echo "\$*" >> "$1/cargo.log"
case "\$1" in
  fetch)
    if [ "$2" = fetch-leak ]; then
      echo "fetch https://probe-user:REVIEW_ONLY_PLACEHOLDER@registry.invalid/index"
      echo "error: token=PLACEHOLDER_TOKEN_TWO rejected" >&2
      echo "Authorization: Bearer PLACEHOLDER_BEARER_THREE" >&2
      exit 7
    fi ;;
  build)
    mkdir -p "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release"
    printf '#!/bin/sh\\necho fake-rexlead-stop\\n' > "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/rexlead-stop"
    chmod +x "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/rexlead-stop"
    if [ "$2" = dir-binary ]; then
      mkdir -p "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/rexlead"
    else
      printf '#!/bin/sh\\necho fake-rexlead\\n' > "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/rexlead"
      chmod +x "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/rexlead"
    fi
    if [ "$2" = pin-stage ]; then
      mkdir -p "\$CARGO_TARGET_DIR/pinned" && : > "\$CARGO_TARGET_DIR/pinned/f" && chmod 500 "\$CARGO_TARGET_DIR/pinned"
    fi ;;
esac
CARGO
  chmod +x "$1/cargo" || die "could not chmod $1/cargo"
}

# True when ERR is exactly one line holding one JSON setup_error envelope.
one_envelope() {
  [[ -n "$ERR" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] \
    && printf '%s' "$ERR" | jq -e '.error.code == "setup_error"' >/dev/null 2>&1
}

hardening_cases() {
  local plugin="$TMP/hplugin" bin="$TMP/hbin" fake="$TMP/hfake" leak="$TMP/hleak" home cache entry log
  mk_plugin "$plugin"
  mk_uname "$bin" Darwin arm64
  mk_fake_cargo "$fake" build
  mk_fake_cargo "$leak" fetch-leak

  home="$TMP/h13"
  build "$plugin" "$home" PATH="$bin:$leak:/usr/bin:/bin"
  log="$(printf '%s' "$ERR" | jq -r '.error.message' 2>/dev/null | sed -n 's/.*output is in \(.*\)$/\1/p')"
  if [[ $RC -eq 1 && -s "$log" ]] && one_envelope && grep -q 'registry.invalid' "$log" \
    && ! grep -q 'PLACEHOLDER' "$log" && [[ "$ERR" != *PLACEHOLDER* ]]; then
    pass; else fail "redaction: expected a kept log without credentials, got rc=$RC err=$ERR log=$(cat "$log" 2>&1)"; fi

  home="$TMP/h14a"; cache="$home/Library/Caches/coding-policy/rexlead"
  { mkdir -p "$cache" && chmod 777 "$cache"; } || die "could not make $cache world-writable"
  : > "$fake/cargo.log" || die "could not reset $fake/cargo.log"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  local bad=0
  { [[ $RC -eq 1 && -z "$OUT" && ! -s "$fake/cargo.log" ]] && one_envelope && setup_error_names "$cache"; } || bad=1
  home="$TMP/h14b"; cache="$home/Library/Caches/coding-policy/rexlead"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  entry="$(printf '%s' "$OUT" | jq -r .binary 2>/dev/null)"; entry="${entry%/rexlead}"
  [[ $RC -eq 0 && -d "$entry" ]] || die "the fake build failed: rc=$RC out=$OUT err=$ERR"
  { rm -f "$entry/rexlead" && mkdir "$entry/rexlead"; } || die "could not plant a directory binary"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  { [[ $RC -eq 1 && -z "$OUT" ]] && one_envelope && setup_error_names "$entry/rexlead"; } || bad=1
  home="$TMP/h14c"; cache="$home/Library/Caches/coding-policy/rexlead"
  { mkdir -p "$cache" "$TMP/elsewhere" && ln -s "$TMP/elsewhere" "$cache/${entry##*/}"; } || die "could not plant a symlinked entry"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  { [[ $RC -eq 1 && -z "$OUT" && -z "$(ls -A "$TMP/elsewhere")" ]] && one_envelope; } || bad=1
  home="$TMP/h14d"
  { mkdir -p "$home/Library/Caches/coding-policy" "$TMP/elsewhere-cache" \
    && ln -s "$TMP/elsewhere-cache" "$home/Library/Caches/coding-policy/rexlead"; } || die "could not plant a symlinked cache"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  { [[ $RC -eq 1 && -z "$OUT" && -z "$(ls -A "$TMP/elsewhere-cache")" ]] && one_envelope; } || bad=1
  if (( bad == 0 )); then pass; else fail "unsafe cache: expected every unsafe cache refused with nothing written"; fi

  bad=0
  mkdir -p "$TMP/hbadbin" || die "could not create $TMP/hbadbin"
  { printf '#!/bin/sh\necho probe-uname-failure >&2\nexit 7\n' > "$TMP/hbadbin/uname" && chmod +x "$TMP/hbadbin/uname"; } || die "could not write the failing uname"
  build "$plugin" "$TMP/h15a" PATH="$TMP/hbadbin:$fake:/usr/bin:/bin"
  { [[ $RC -eq 1 && -z "$OUT" ]] && one_envelope; } || bad=1
  local unreadable="$TMP/hunreadable"
  mk_plugin "$unreadable"
  chmod 000 "$unreadable/rexlead/src/lib.rs" || die "could not make a source file unreadable"
  build "$unreadable" "$TMP/h15b" PATH="$bin:$fake:/usr/bin:/bin"
  chmod 644 "$unreadable/rexlead/src/lib.rs" || die "could not restore the source file"
  { [[ $RC -eq 1 && -z "$OUT" ]] && one_envelope; } || bad=1
  home="$TMP/h15c"; cache="$home/Library/Caches/coding-policy/rexlead"
  { mkdir -p "$cache/${entry##*/}" && chmod 700 "$home/Library/Caches/coding-policy" "$cache" && chmod 500 "$cache/${entry##*/}"; } || die "could not make the entry read-only"
  build "$plugin" "$home" PATH="$bin:$fake:/usr/bin:/bin"
  { [[ $RC -eq 1 && -z "$OUT" ]] && one_envelope; } || bad=1
  if (( bad == 0 )); then pass; else fail "one envelope: expected exit 1 and one JSON line for a failing uname, unreadable source and unwritable entry, last rc=$RC err=$ERR"; fi

  local pin="$TMP/hpin" stage
  mk_fake_cargo "$pin" pin-stage
  home="$TMP/h16"
  build "$plugin" "$home" PATH="$bin:$pin:/usr/bin:/bin"
  stage="$(find "$home/Library/Caches/coding-policy/rexlead" -maxdepth 1 -name '.stage.*' -print 2>/dev/null)"
  if [[ $RC -eq 0 && -n "$stage" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] \
    && printf '%s' "$OUT" | jq -e '.built == true' >/dev/null 2>&1 \
    && printf '%s' "$ERR" | jq -e --arg s "$stage" '.warning.code == "cleanup_failed" and (.warning.message | contains($s))' >/dev/null 2>&1; then
    pass; else fail "cleanup failure: expected exit 0, the built answer and one cleanup_failed warning, got rc=$RC out=$OUT err=$ERR"; fi

  # A fake rm first on PATH refuses the staged binary and removes anything else.
  local dirbin="$TMP/hdir" rmbin="$TMP/hrm" staged
  mk_fake_cargo "$dirbin" dir-binary
  mkdir -p "$rmbin" || die "could not create $rmbin"
  cat > "$rmbin/rm" <<'FAKERM' || die "could not write the fake rm"
#!/bin/sh
for a in "$@"; do case "$a" in */.rexlead.*) exit 9 ;; esac; done
exec /bin/rm "$@"
FAKERM
  chmod +x "$rmbin/rm" || die "could not chmod the fake rm"
  home="$TMP/h17"; cache="$home/Library/Caches/coding-policy/rexlead"
  build "$plugin" "$home" PATH="$rmbin:$bin:$dirbin:/usr/bin:/bin"
  staged="$(find "$cache" -name '.rexlead.*' -print 2>/dev/null)"
  if [[ $RC -eq 1 && -z "$OUT" && -n "$staged" && -z "$(find "$cache" -maxdepth 1 -name '.stage.*' -print 2>/dev/null)" ]] \
    && printf '%s' "$ERR" | jq -se --arg s "$staged" 'length == 2 and .[0].error.code == "setup_error" and (.[0].error.message | contains("cannot publish")) and .[1].warning.code == "cleanup_failed" and (.[1].warning.message | contains($s))' >/dev/null 2>&1; then
    pass; else fail "staged leftover: expected exit 1, the publish envelope, one cleanup_failed line and no staging directory, got rc=$RC out=$OUT err=$ERR"; fi

  # A fake rm first on PATH refuses the build log and removes anything else.
  local logrm="$TMP/hlogrm" kept
  mkdir -p "$logrm" || die "could not create $logrm"
  cat > "$logrm/rm" <<'FAKERM' || die "could not write the log-refusing rm"
#!/bin/sh
for a in "$@"; do case "$a" in */build-log.*) exit 9 ;; esac; done
exec /bin/rm "$@"
FAKERM
  chmod +x "$logrm/rm" || die "could not chmod the log-refusing rm"
  home="$TMP/h18"; cache="$home/Library/Caches/coding-policy/rexlead"
  build "$plugin" "$home" PATH="$logrm:$bin:$fake:/usr/bin:/bin"
  kept="$(find "$cache" -maxdepth 1 -name 'build-log.*' -print 2>/dev/null)"
  if [[ $RC -eq 0 && -n "$kept" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] \
    && printf '%s' "$OUT" | jq -e '.built == true' >/dev/null 2>&1 \
    && printf '%s' "$ERR" | jq -e --arg l "$kept" '.warning.code == "cleanup_failed" and (.warning.message | contains($l))' >/dev/null 2>&1; then
    pass; else fail "log leftover: expected exit 0, the built answer and one cleanup_failed line naming the log, got rc=$RC out=$OUT err=$ERR"; fi

  locate_cases "$plugin" "$bin"
}

# Runs build-rexlead.sh --locate of <plugin> with HOME=<home>; sets OUT, ERR, RC.
locate() { # <plugin> <home> [env assignments...]
  local plugin="$1" home="$2"
  shift 2
  OUT="$(env HOME="$home" "$@" bash "$plugin/build-rexlead.sh" --locate 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

locate_cases() { # <plugin> <uname bindir>
  local plugin="$1" bin="$2" rec="$TMP/lrec" home before entry
  mk_fake_cargo "$rec" build

  home="$TMP/h19"
  : > "$rec/cargo.log" || die "could not reset $rec/cargo.log"
  locate "$plugin" "$home" PATH="$bin:$rec:/usr/bin:/bin"
  if [[ $RC -eq 1 && -z "$OUT" && ! -e "$home" && ! -s "$rec/cargo.log" ]] \
    && printf '%s' "$ERR" | jq -e '.error.code == "not_built" and (.error.message | contains("rex-team.sh"))' >/dev/null 2>&1; then
    pass; else fail "locate, not built: expected not_built, no cache and no cargo call, got rc=$RC out=$OUT err=$ERR cargo=$(cat "$rec/cargo.log")"; fi

  home="$TMP/h20"
  build "$plugin" "$home" PATH="$bin:$rec:/usr/bin:/bin"
  [[ $RC -eq 0 ]] || die "the fake build for the locate case failed: rc=$RC err=$ERR"
  entry="$(printf '%s' "$OUT" | jq -er .binary)" && [[ "$entry" == "$home"/* ]] || die "the fake build named no binary under $home: $OUT"
  entry="${entry%/rexlead}"
  before="$(tree_state "$home")" || die "could not record $home"
  : > "$rec/cargo.log" || die "could not reset $rec/cargo.log"
  locate "$plugin" "$home" PATH="$bin:$rec:/usr/bin:/bin"
  if [[ $RC -eq 0 && -z "$ERR" && ! -s "$rec/cargo.log" && "$(tree_state "$home")" == "$before" ]] \
    && printf '%s' "$OUT" | jq -e --arg e "$entry" '.built == false and .binary == ($e + "/rexlead") and .stop == ($e + "/rexlead-stop")' >/dev/null 2>&1 \
    && [[ "$("$entry/rexlead-stop")" == fake-rexlead-stop ]]; then
    pass; else fail "locate, built: expected both paths, no cargo call and an unchanged cache, got rc=$RC out=$OUT err=$ERR"; fi

  rm -f "$entry/rexlead-stop" || die "could not remove $entry/rexlead-stop"
  locate "$plugin" "$home" PATH="$bin:$rec:/usr/bin:/bin"
  if [[ $RC -eq 1 && -z "$OUT" && ! -s "$rec/cargo.log" ]] && one_envelope && setup_error_names "$entry/rexlead-stop"; then
    pass; else fail "locate, half: expected the entry without rexlead-stop refused, got rc=$RC out=$OUT err=$ERR"; fi
}

macos_cases() {
  command -v cargo >/dev/null || { fail "cargo is required on macOS arm64 — install Rust 1.100+ (\`brew install rust\`)"; return; }
  # A rustup proxy finds its toolchains through RUSTUP_HOME, else $HOME/.rustup; each case runs under a temp HOME.
  if [[ -z "${RUSTUP_HOME:-}" ]] && command -v rustup >/dev/null; then
    RUSTUP_HOME="$(rustup show home)" || die "rustup show home failed — check the rustup installation"
    export RUSTUP_HOME
  fi
  local plugin="$TMP/mplugin" home="$TMP/m6" cache binary before
  mk_plugin "$plugin"
  before="$(tree_state "$plugin")" || die "could not record the state of $plugin"
  chmod -R a-w "$plugin" || die "could not make $plugin read-only"

  build "$plugin" "$home" PATH="$PATH"
  cache="$home/Library/Caches/coding-policy/rexlead"
  binary="$(printf '%s' "$OUT" | jq -r 'select(.built == true) | .binary' 2>/dev/null)"
  local answer mode stopped stop_rc=0
  answer="$(env -i HOME="$TMP/probe" REX_TEAM_HOME="$TMP/probe/state" "$binary" status --task t1 2>&1)"
  stopped="$(printf '{}' | env -i HOME="$TMP/probe" REX_TEAM_HOME="$TMP/probe/state" "${binary}-stop" 2>&1)" || stop_rc=$?
  mode="$(stat -f '%Lp' "$cache" 2>/dev/null)"
  if [[ $RC -eq 0 && -z "$ERR" && "$binary" == "$cache"/arm64-*/rexlead && "$mode" == 700 && $stop_rc -eq 0 && -z "$stopped" ]] \
    && printf '%s' "$OUT" | jq -e --arg b "$binary" '.stop == ($b + "-stop")' >/dev/null 2>&1 \
    && printf '%s' "$answer" | jq -e '.error.code == "no_task"' >/dev/null 2>&1 \
    && [[ "$(tree_state "$plugin")" == "$before" ]] \
    && [[ -z "$(find "$cache" -name '.stage.*' -o -name 'build-log.*' -o -name '.rexlead.*')" ]]; then
    pass; else fail "cold build: expected both binaries in the 0700 cache and an unchanged plugin, got rc=$RC out=$OUT err=$ERR mode=$mode answer=$answer stop=$stop_rc/$stopped"; fi

  build "$plugin" "$home" PATH="/usr/bin:/bin"
  local warm="$OUT"
  locate "$plugin" "$home" PATH="/usr/bin:/bin"
  if [[ $RC -eq 0 && -z "$ERR" && "$OUT" == "$warm" ]] && printf '%s' "$OUT" | jq -e --arg b "$binary" '.built == false and .binary == $b' >/dev/null 2>&1; then
    pass; else fail "warm cache: expected the cached binaries without cargo from both modes, got rc=$RC out=$OUT warm=$warm err=$ERR"; fi

  local changed="$TMP/mchanged"
  mk_plugin "$changed"
  printf '\n// A changed source file.\n' >> "$changed/rexlead/src/main.rs" || die "could not change $changed"
  build "$changed" "$home" PATH="$PATH"
  local second
  second="$(printf '%s' "$OUT" | jq -r 'select(.built == true) | .binary' 2>/dev/null)"
  if [[ $RC -eq 0 && -x "$second" && "$second" != "$binary" && -x "$binary" ]]; then
    pass; else fail "new source: expected a second binary under a new key, got rc=$RC out=$OUT err=$ERR"; fi

  home="$TMP/m9"
  local n
  for n in 1 2 3; do
    (env HOME="$home" bash "$plugin/build-rexlead.sh" > "$TMP/c$n.out" 2> "$TMP/c$n.err"; echo $? > "$TMP/c$n.rc") &
  done
  wait
  local paths ok=1
  for n in 1 2 3; do
    [[ "$(cat "$TMP/c$n.rc")" == 0 && ! -s "$TMP/c$n.err" ]] || ok=0
  done
  paths="$(cat "$TMP"/c[123].out | jq -r .binary 2>/dev/null | sort -u)"
  cache="$home/Library/Caches/coding-policy/rexlead"
  answer="$(env -i HOME="$TMP/probe" REX_TEAM_HOME="$TMP/probe/state" "$paths" status --task t1 2>&1)"
  if (( ok )) && [[ "$(printf '%s\n' "$paths" | wc -l | tr -d ' ')" == 1 && -x "$paths" ]] \
    && printf '%s' "$answer" | jq -e '.error.code == "no_task"' >/dev/null 2>&1 \
    && [[ -z "$(find "$cache" -name '.stage.*' -o -name 'build-log.*' -o -name '.rexlead.*')" ]]; then
    pass; else fail "concurrent: expected three successes on one binary and no staging left, got paths=$paths errs=$(cat "$TMP"/c[123].err)"; fi

  local offline="$TMP/moffline"
  mkdir -p "$offline/rexlead/src" || die "could not create $offline"
  cp "$plugin/build-rexlead.sh" "$offline/" || die "could not copy build-rexlead.sh into $offline"
  printf '[package]\nname = "rexlead"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\nitoa = "=1.0.11"\n' > "$offline/rexlead/Cargo.toml" || die "could not write the offline manifest"
  printf 'fn main() {}\n' > "$offline/rexlead/src/main.rs" || die "could not write the offline source"
  printf 'version = 4\n\n[[package]]\nname = "itoa"\nversion = "1.0.11"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "49f1f14873335454500d59611f1cf4a4b0f786f9ac11f4312a78e4cf2566673b"\n\n[[package]]\nname = "rexlead"\nversion = "0.1.0"\ndependencies = [\n "itoa",\n]\n' > "$offline/rexlead/Cargo.lock" || die "could not write the offline lock"
  home="$TMP/m10"
  build "$offline" "$home" PATH="$PATH" CARGO_NET_OFFLINE=true
  local log
  log="$(printf '%s' "$ERR" | jq -r '.error.message' 2>/dev/null | sed -n 's/.*output is in \(.*\)$/\1/p')"
  if [[ $RC -eq 1 && -z "$OUT" && -s "$log" ]] && setup_error_names "could not fetch" \
    && [[ -z "$(find "$home" -name rexlead -type f)" ]]; then
    pass; else fail "offline: expected a fetch setup_error naming a kept log, got rc=$RC out=$OUT err=$ERR"; fi

  local broken="$TMP/mbroken"
  mk_plugin "$broken"
  printf 'fn broken( {\n' >> "$broken/rexlead/src/main.rs" || die "could not break $broken"
  home="$TMP/m11"
  build "$broken" "$home" PATH="$PATH"
  if [[ $RC -eq 1 && -z "$OUT" ]] && setup_error_names "could not build rexlead" \
    && [[ -z "$(find "$home" -name rexlead -type f)" ]]; then
    pass; else fail "compile error: expected a build setup_error and nothing published, got rc=$RC out=$OUT err=$ERR"; fi

  local consumer="$TMP/consumer"
  mkdir -p "$consumer/.cargo" || die "could not create $consumer"
  printf '[build]\ntarget-dir = "%s"\nrustflags = ["--bogus-flag"]\n' "$consumer/redirected" > "$consumer/.cargo/config.toml" || die "could not write the consumer config"
  printf '[toolchain]\nchannel = "0.0.1"\n' > "$consumer/rust-toolchain.toml" || die "could not write the consumer toolchain file"
  home="$TMP/m12"
  OUT="$(cd "$consumer" && env HOME="$home" RUSTFLAGS="--bogus-flag" CARGO_TARGET_DIR="$consumer/redirected" bash "$plugin/build-rexlead.sh" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
  if [[ $RC -eq 0 && -z "$ERR" && ! -e "$consumer/redirected" ]] && printf '%s' "$OUT" | jq -e '.built == true' >/dev/null 2>&1; then
    pass; else fail "consumer config: expected a clean build ignoring the consumer's cargo settings, got rc=$RC out=$OUT err=$ERR"; fi
}

main() {
  command -v jq >/dev/null 2>&1 || die "jq is required — install it ('brew install jq' or 'apt install jq')"
  TMP="$(mktemp -d -t build-rexlead-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0

  portable_cases
  hardening_cases
  if [[ "$(uname -s)" == Darwin && "$(uname -m)" == arm64 ]]; then
    macos_cases
  else
    echo "note: skipped ${MACOS_CASES} cases that build with cargo; they run on macOS arm64 only" >&2
  fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
