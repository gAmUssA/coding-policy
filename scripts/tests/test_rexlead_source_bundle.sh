#!/usr/bin/env bash
# Outcome-based tests for the rexlead source bundle as a consumer meets it:
# the build-rexlead.sh paths that read skills/rex-teamlead/rexlead-source.txt
# (docs/adr/0060-rexlead-source-bundle.md). The bundle is written once per
# run by scripts/bundle-rexlead.sh into the temp directory; none is committed.
#
# Every case runs a temp plugin under its own temp HOME with a fake `uname`
# reporting macOS on Apple Silicon and a fake cargo whose build writes a
# script where each binary goes, so the suite runs on every host and never
# touches the real cache. The harness drops `set -e` to aggregate results;
# every fixture-setup command is checked and aborts on failure
# (rules/error-handling.md aggregate-reporting carve-out).
#
# Covers:
#   1. Round trip      -> --unpack of a bundle-only plugin writes every build
#                         input byte-for-byte equal to the crate's.
#   2. Bundle build    -> a plugin with the bundle and no rexlead/ builds,
#                         both binaries answer, cargo was given a manifest
#                         that exists; --locate then answers built false.
#   3. Flipped byte    -> one changed data byte is setup_error naming the
#                         damaged bundle; nothing is published.
#   4. Short bundle    -> a truncated bundle is refused.
#   5. Long bundle     -> a byte beyond what the index accounts for is refused.
#   6. Path escape     -> an index line naming ../x is refused and writes
#                         nothing outside the destination.
#   7. Wrong format    -> an unknown first line is refused.
#   8. Tree wins       -> with rexlead/ present, a corrupt bundle is ignored.
#   9. Neither         -> setup_error naming the reinstall command.
#  10. Unpack usage    -> --unpack to a missing directory is usage_error,
#                         exit 2, nothing created.
#  12. Unreadable      -> an unreadable bundle is one JSON setup_error line.
#  13. Unpack non-empty -> --unpack into a directory holding a symlinked src/
#                         is usage_error and writes nothing through it.
#  14. Bad counts      -> an index line with a leading-zero or 20-digit byte
#                         count is refused like any damaged bundle.
#  15. Unpack repeat   -> a second --unpack into the same directory succeeds
#                         with the same answer; an edited file there is
#                         usage_error and stays as edited.
#  16. Unpack partial  -> a copy that fails part-way is setup_error and
#                         leaves the directory empty; a rerun succeeds.
#  17. Unpack no stdout -> an answer that cannot be written is setup_error
#                         and leaves the directory empty.
#  11. By-hand command -> a failed build step in bundle mode names a command
#                         that unpacks the source first.
#
# Run: bash scripts/tests/test_rexlead_source_bundle.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $* — check TMPDIR (${TMPDIR:-/tmp}), free space and permissions, then rerun" >&2; exit 2; }
# True when find prints nothing; a find that fails aborts the harness, never reads as "nothing".
none_found() { # <find args...>
  local found
  found="$(find "$@")" || die "find failed: find $*"
  [[ -z "$found" ]]
}
# True only when the two files differ; a comparison that fails aborts the harness.
differs() { # <a> <b>
  local rc=0
  cmp -s "$1" "$2" || rc=$?
  (( rc <= 1 )) || die "cmp exited $rc on $1 and $2"
  (( rc == 1 ))
}
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

cleanup() {
  if [[ -n "${TMP:-}" ]]; then
    chmod -R u+w "$TMP" 2>/dev/null || echo "warn: could not make $TMP writable" >&2
    rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  fi
  return 0
}

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || die "cannot resolve the repository root"
SKILL="$ROOT/skills/rex-teamlead"
BUNDLE=""

# A plugin as the registry installs it: the script and the bundle, no crate.
mk_bundle_plugin() { # <dir>
  mkdir -p "$1" || die "could not create $1"
  cp "$SKILL/build-rexlead.sh" "$1/" || die "could not copy the script into $1"
  cp "$BUNDLE" "$1/rexlead-source.txt" || die "could not copy the bundle into $1"
}

mk_uname() { # <bindir>
  mkdir -p "$1" || die "could not create $1"
  # shellcheck disable=SC2016 # the fake's own $1, expanded when it runs
  printf '#!/bin/sh\ncase "$1" in -s) echo Darwin ;; -m) echo arm64 ;; *) exit 64 ;; esac\n' > "$1/uname" || die "could not write $1/uname"
  chmod +x "$1/uname" || die "could not chmod $1/uname"
}

# A cargo that records its arguments and whether each --manifest-path it was
# given exists, and whose build writes both binaries. <mode> fail-build makes
# the build step exit 7.
mk_fake_cargo() { # <bindir> <mode>
  mkdir -p "$1" || die "could not create $1"
  cat > "$1/cargo" <<CARGO || die "could not write $1/cargo"
#!/bin/sh
echo "\$*" >> "$1/cargo.log"
prev=""
for a in "\$@"; do
  if [ "\$prev" = --manifest-path ]; then
    if [ -f "\$a" ]; then echo manifest-present >> "$1/cargo.log"; else echo manifest-missing >> "$1/cargo.log"; fi
  fi
  prev="\$a"
done
if [ "\$1" = build ]; then
  if [ "$2" = fail-build ]; then exit 7; fi
  mkdir -p "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release"
  for b in rexlead rexlead-stop; do
    printf '#!/bin/sh\\necho fake-%s\\n' "\$b" > "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/\$b"
    chmod +x "\$CARGO_TARGET_DIR/aarch64-apple-darwin/release/\$b"
  done
fi
CARGO
  chmod +x "$1/cargo" || die "could not chmod $1/cargo"
}

# Runs build-rexlead.sh of <plugin> with HOME=<home> and <args>; sets OUT, ERR, RC.
run() { # <plugin> <home> <path> [args...]
  local plugin="$1" home="$2" path="$3"
  shift 3
  OUT="$(env HOME="$home" PATH="$path" bash "$plugin/build-rexlead.sh" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

error_names() { # <code> <text>
  printf '%s' "$ERR" | jq -e --arg c "$1" --arg t "$2" '.error.code == $c and (.error.message | contains($t))' >/dev/null 2>&1
}

# True when a binary was published under <home>. A home that was never
# created holds none; a find that fails is a harness failure, never "none".
published() { # <home>
  local found
  [[ -e "$1" ]] || return 1
  found="$(find "$1" -type f \( -name rexlead -o -name rexlead-stop \))" || die "find failed under $1"
  [[ -n "$found" ]]
}

main() {
  command -v jq >/dev/null 2>&1 || { echo "fatal: jq is required — install it ('brew install jq' or 'apt install jq')" >&2; exit 2; }
  TMP="$(mktemp -d -t rexlead-bundle-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0
  BUNDLE="$TMP/rexlead-source.txt"
  bash "$ROOT/scripts/bundle-rexlead.sh" --output "$BUNDLE" > /dev/null || die "scripts/bundle-rexlead.sh could not write the bundle"

  local bin="$TMP/bin" fake="$TMP/fake" failing="$TMP/failing"
  mk_uname "$bin"
  mk_fake_cargo "$fake" build
  mk_fake_cargo "$failing" fail-build
  local base_path="$bin:/usr/bin:/bin"

  # 1. Round trip.
  local plugin="$TMP/p1" dest="$TMP/out1" f bad=0 n=0
  mk_bundle_plugin "$plugin"
  mkdir -p "$dest" || die "could not create $dest"
  run "$plugin" "$TMP/h1" "$base_path" --unpack "$dest"
  while IFS= read -r f; do
    n=$((n+1))
    differs "$SKILL/rexlead/$f" "$dest/$f" && bad=1
  done < <(cd "$SKILL/rexlead" && { printf '%s\n' Cargo.toml Cargo.lock; find src -type f; })
  if [[ $RC -eq 0 && $bad -eq 0 && $n -gt 2 && ! -e "$TMP/h1" ]] \
    && printf '%s' "$OUT" | jq -e --argjson n "$n" --arg d "$dest" '.unpacked == $d and .files == $n' >/dev/null 2>&1 \
    && [[ "$(cd "$dest" && find . -type f | wc -l | tr -d ' ')" == "$n" ]]; then
    pass; else fail "round trip: expected $n identical files and no cache, got rc=$RC bad=$bad out=$OUT err=$ERR"; fi

  # 2. Bundle build, then locate.
  plugin="$TMP/p2"; mk_bundle_plugin "$plugin"
  run "$plugin" "$TMP/h2" "$fake:$base_path"
  local binary stop
  binary="$(printf '%s' "$OUT" | jq -r '.binary // empty' 2>/dev/null)"
  stop="$(printf '%s' "$OUT" | jq -r '.stop // empty' 2>/dev/null)"
  if [[ $RC -eq 0 && -z "$ERR" && -x "$binary" && -x "$stop" && "$("$binary")" == fake-rexlead ]] \
    && printf '%s' "$OUT" | jq -e '.built == true' >/dev/null 2>&1 \
    && grep -q manifest-present "$fake/cargo.log" && ! grep -q manifest-missing "$fake/cargo.log" \
    && none_found "$TMP/h2" -name '.stage.*'; then
    pass; else fail "bundle build: expected both binaries from a bundle-only plugin, got rc=$RC out=$OUT err=$ERR"; fi
  run "$plugin" "$TMP/h2" "$base_path" --locate
  if [[ $RC -eq 0 ]] && printf '%s' "$OUT" | jq -e --arg b "$binary" '.built == false and .binary == $b' >/dev/null 2>&1; then
    pass; else fail "bundle locate: expected the cached binaries without cargo, got rc=$RC out=$OUT err=$ERR"; fi

  # 3-7. Damaged bundles are refused and publish nothing.
  local good="$BUNDLE" size header case_name
  size="$(wc -c < "$good" | tr -d ' ')" || die "could not size the bundle"
  header="$(grep -n '^data$' "$good" | head -1 | cut -d: -f1)" || die "could not find the data marker"
  for case_name in flipped short long escape format octal huge; do
    plugin="$TMP/p-$case_name"; mk_bundle_plugin "$plugin"
    case "$case_name" in
      flipped)
        { head -c "$((size - 10))" "$good" && printf 'X' && tail -c 9 "$good"; } > "$plugin/rexlead-source.txt" || die "could not write the flipped bundle" ;;
      short)
        head -c "$((size - 1))" "$good" > "$plugin/rexlead-source.txt" || die "could not write the short bundle" ;;
      long)
        { cat "$good" && printf 'X'; } > "$plugin/rexlead-source.txt" || die "could not write the long bundle" ;;
      escape)
        { head -n 1 "$good" && printf 'file %064d 1 ../escaped\n' 0 && tail -n "+2" "$good"; } > "$plugin/rexlead-source.txt" || die "could not write the escape bundle" ;;
      octal)
        { head -n 1 "$good" && printf 'file %064d 08 src/octal.rs\n' 0 && tail -n "+2" "$good"; } > "$plugin/rexlead-source.txt" || die "could not write the octal bundle" ;;
      huge)
        { head -n 1 "$good" && printf 'file %064d 99999999999999999999 src/huge.rs\n' 0 && tail -n "+2" "$good"; } > "$plugin/rexlead-source.txt" || die "could not write the huge bundle" ;;
      format)
        { printf 'rexlead-source 999\n' && tail -n "+2" "$good"; } > "$plugin/rexlead-source.txt" || die "could not write the format bundle" ;;
    esac
    run "$plugin" "$TMP/h-$case_name" "$fake:$base_path"
    if [[ $RC -eq 1 && -z "$OUT" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] && error_names setup_error "is damaged" && error_names setup_error "tessl install gamussa/coding-policy" \
      && ! published "$TMP/h-$case_name" && [[ ! -e "$TMP/escaped" ]]; then
      pass; else fail "$case_name bundle: expected a damaged-bundle setup_error and nothing published, got rc=$RC out=$OUT err=$ERR"; fi
  done
  [[ "$header" -gt 2 ]] || die "the bundle's index looks empty"

  # 8. The crate wins over a corrupt bundle.
  plugin="$TMP/p8"; mk_bundle_plugin "$plugin"
  mkdir -p "$plugin/rexlead" || die "could not create $plugin/rexlead"
  cp "$SKILL/rexlead/Cargo.toml" "$SKILL/rexlead/Cargo.lock" "$plugin/rexlead/" || die "could not copy the manifests"
  cp -R "$SKILL/rexlead/src" "$plugin/rexlead/src" || die "could not copy the sources"
  printf 'garbage\n' > "$plugin/rexlead-source.txt" || die "could not corrupt the bundle"
  run "$plugin" "$TMP/h8" "$fake:$base_path"
  if [[ $RC -eq 0 && -z "$ERR" ]] && printf '%s' "$OUT" | jq -e '.built == true' >/dev/null 2>&1; then
    pass; else fail "tree wins: expected a build from rexlead/ despite a corrupt bundle, got rc=$RC out=$OUT err=$ERR"; fi

  # 9. Neither source.
  plugin="$TMP/p9"; mkdir -p "$plugin" || die "could not create $plugin"
  cp "$SKILL/build-rexlead.sh" "$plugin/" || die "could not copy the script"
  run "$plugin" "$TMP/h9" "$fake:$base_path"
  if [[ $RC -eq 1 && -z "$OUT" ]] && error_names setup_error "rexlead-source.txt" && error_names setup_error "tessl install gamussa/coding-policy"; then
    pass; else fail "neither: expected setup_error naming the bundle and the reinstall, got rc=$RC out=$OUT err=$ERR"; fi

  # 12. An unreadable bundle is one JSON error (skipped for root, which reads anything).
  if [[ "$(id -u)" != 0 ]]; then
    plugin="$TMP/p-unreadable"; mk_bundle_plugin "$plugin"
    chmod 000 "$plugin/rexlead-source.txt" || die "could not make the bundle unreadable"
    run "$plugin" "$TMP/h12" "$fake:$base_path"
    chmod 644 "$plugin/rexlead-source.txt" || die "could not restore the bundle"
    if [[ $RC -eq 1 && -z "$OUT" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] && error_names setup_error "cannot read the Rust source bundle"; then
      pass; else fail "unreadable bundle: expected one JSON setup_error line, got rc=$RC out=$OUT err=$ERR"; fi
  else
    echo "note: skipped the unreadable-bundle case; it cannot fail for root" >&2
  fi

  # 13. --unpack refuses a directory that already holds something, and writes nothing through it.
  mkdir -p "$TMP/full" "$TMP/outside" || die "could not create the non-empty fixture"
  ln -s "$TMP/outside" "$TMP/full/src" || die "could not link the fixture"
  run "$TMP/p1" "$TMP/h13" "$base_path" --unpack "$TMP/full"
  if [[ $RC -eq 2 && -z "$OUT" && ! -e "$TMP/full/Cargo.toml" ]] && none_found "$TMP/outside" -mindepth 1 && error_names usage_error "exactly this source"; then
    pass; else fail "unpack non-empty: expected usage_error and nothing written, got rc=$RC out=$OUT err=$ERR"; fi

  # 15. A repeated --unpack succeeds and changes nothing; a changed file is refused, not overwritten.
  mkdir -p "$TMP/again" || die "could not create the repeat directory"
  run "$TMP/p1" "$TMP/h15" "$base_path" --unpack "$TMP/again"
  local first_rc=$RC first_out="$OUT"
  run "$TMP/p1" "$TMP/h15" "$base_path" --unpack "$TMP/again"
  local repeat_ok=0
  [[ $first_rc -eq 0 && $RC -eq 0 && "$OUT" == "$first_out" && -z "$ERR" ]] || repeat_ok=1
  printf 'edited\n' > "$TMP/again/Cargo.toml" || die "could not edit the unpacked manifest"
  run "$TMP/p1" "$TMP/h15" "$base_path" --unpack "$TMP/again"
  if [[ $repeat_ok -eq 0 && $RC -eq 2 && -z "$OUT" && "$(cat "$TMP/again/Cargo.toml")" == edited ]] && error_names usage_error "exactly this source"; then
    pass; else fail "unpack repeat: expected a second success, then usage_error leaving the edit, got repeat_ok=$repeat_ok rc=$RC out=$OUT err=$ERR"; fi

  # 16. An --unpack that fails part-way leaves the directory empty, and a rerun succeeds.
  local slow="$TMP/slow-bin"
  mkdir -p "$slow" "$TMP/partial" || die "could not create the partial-unpack fixture"
  # shellcheck disable=SC2016 # the fake's own variables, expanded when it runs
  printf '%s\n' '#!/bin/sh' 'case "$2" in "$UNPACK_DEST"/./src/*) exit 1 ;; esac' 'exec /bin/cp "$@"' > "$slow/cp" || die "could not write the fake cp"
  chmod +x "$slow/cp" || die "could not chmod the fake cp"
  OUT="$(env HOME="$TMP/h16" UNPACK_DEST="$TMP/partial" PATH="$slow:$base_path" bash "$TMP/p1/build-rexlead.sh" --unpack "$TMP/partial" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
  local partial_ok=0
  { [[ $RC -eq 1 && -z "$OUT" ]] && none_found "$TMP/partial" -mindepth 1 && error_names setup_error "cannot write"; } || partial_ok=1
  run "$TMP/p1" "$TMP/h16" "$base_path" --unpack "$TMP/partial"
  if [[ $partial_ok -eq 0 && $RC -eq 0 && -f "$TMP/partial/src/lib.rs" ]]; then
    pass; else fail "unpack partial: expected a setup_error leaving the directory empty, then a clean rerun, got partial_ok=$partial_ok rc=$RC out=$OUT err=$ERR"; fi

  # 17. An --unpack that cannot write its answer fails and leaves the directory empty.
  mkdir -p "$TMP/mute" || die "could not create the unwritable-stdout fixture"
  RC=0
  env HOME="$TMP/h17" PATH="$base_path" bash "$TMP/p1/build-rexlead.sh" --unpack "$TMP/mute" 2>"$TMP/err" 1</dev/null || RC=$?
  ERR="$(cat "$TMP/err")"
  if [[ $RC -eq 1 ]] && none_found "$TMP/mute" -mindepth 1 && error_names setup_error "stdout"; then
    pass; else fail "unpack unwritable stdout: expected setup_error and an empty directory, got rc=$RC err=$ERR"; fi

  # 10. --unpack to a missing directory.
  plugin="$TMP/p1"
  run "$plugin" "$TMP/h10" "$base_path" --unpack "$TMP/absent"
  if [[ $RC -eq 2 && -z "$OUT" && ! -e "$TMP/absent" ]] && error_names usage_error "existing directory"; then
    pass; else fail "unpack usage: expected usage_error and nothing created, got rc=$RC out=$OUT err=$ERR"; fi

  # 11. A failed build step names a command that unpacks first.
  plugin="$TMP/p11"; mk_bundle_plugin "$plugin"
  run "$plugin" "$TMP/h11" "$failing:$base_path"
  if [[ $RC -eq 1 && -z "$OUT" ]] && error_names setup_error "the build step failed" && error_names setup_error "--unpack" \
    && ! published "$TMP/h11"; then
    pass; else fail "by-hand: expected a build failure naming --unpack, got rc=$RC out=$OUT err=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
