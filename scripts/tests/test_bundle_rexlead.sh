#!/usr/bin/env bash
# Outcome-based tests for scripts/bundle-rexlead.sh.
#
# Every case writes into a temp directory; the working tree is never
# written. Cases 3-6 run a copy of the script against a copy of the crate.
# The harness drops `set -e` to aggregate results; fixture setup is checked
# and aborts on failure (rules/error-handling.md aggregate-reporting
# carve-out).
#
# Covers:
#   1. Shape           -> the bundle starts with the format line, indexes
#                         both manifests and every source file with its real
#                         digest and size, and is exactly header + data long.
#   2. Deterministic   -> two runs write identical bytes.
#   3. Follows source  -> an edited source file changes the bundle.
#   4. Unwritable      -> --output into a missing directory is one JSON
#                         setup_error on stderr, exit 1, nothing left behind.
#   5. Unreadable file -> an unreadable source file is one JSON setup_error
#                         naming it, exit 1, no bundle and no temp file.
#   6. Hostile path    -> an output path holding a quote, a backslash and a
#                         space still yields valid JSON naming that path.
#   7. Usage           -> no argument, or any other argument list, is
#                         usage_error, exit 2.
#   8. Cleanup failure -> a temp file the exit cleanup cannot remove keeps the
#                         failure's exit and envelope and adds one
#                         cleanup_failed warning naming it.
#   9. Refused path    -> a source file whose name the bundle reader would
#                         refuse is one setup_error naming it, exit 1, no
#                         bundle; the same crate without it bundles.
#  10. Directory target -> --output naming a directory is one setup_error,
#                         exit 1, and nothing is written into it.
#  11. Unwritable stdout -> one setup_error, exit 1, the bundle in place.
#
# Run: bash scripts/tests/test_bundle_rexlead.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)" || { echo "fatal: cannot resolve the repository root" >&2; exit 2; }
SCRIPT="$ROOT/scripts/bundle-rexlead.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }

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
    chmod -R u+rw "$TMP" 2>/dev/null || echo "warn: could not make $TMP writable" >&2
    rm -rf "$TMP" || echo "warn: could not remove $TMP" >&2
  fi
  return 0
}

run() { # <repo> [args...]
  local repo="$1"
  shift
  OUT="$(bash "$repo/scripts/bundle-rexlead.sh" "$@" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

one_error() { # <code> <text>
  [[ "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 1 ]] \
    && printf '%s' "$ERR" | jq -e --arg c "$1" --arg t "$2" '.error.code == $c and (.error.message | contains($t))' >/dev/null 2>&1
}

main() {
  command -v jq >/dev/null 2>&1 || { echo "fatal: jq is required — install it ('brew install jq' or 'apt install jq')" >&2; exit 2; }
  TMP="$(mktemp -d -t bundle-rexlead-test.XXXXXX)" || die "mktemp failed"
  trap cleanup EXIT
  PASS=0; FAIL=0
  local crate="$ROOT/skills/rex-teamlead/rexlead"

  # 1. Shape.
  local b1="$TMP/b1.txt" n f line sha bytes total=0 bad=0 header
  run "$ROOT" --output "$b1"
  n="$(cd "$crate" && { printf '%s\n' Cargo.toml Cargo.lock; find src -type f; } | wc -l | tr -d ' ')" || die "could not count the crate's files"
  [[ "$(head -n 1 "$b1")" == "rexlead-source 1" ]] || bad=1
  header="$(grep -n '^data$' "$b1" | head -1 | cut -d: -f1)" || die "could not find the data marker"
  [[ "$header" == "$((n + 2))" ]] || bad=1
  while IFS= read -r line; do
    read -r _ sha bytes f <<< "$line"
    [[ "$(shasum -a 256 < "$crate/$f" | cut -d' ' -f1)" == "$sha" ]] || bad=1
    [[ "$(wc -c < "$crate/$f" | tr -d ' ')" == "$bytes" ]] || bad=1
    total=$((total + bytes))
  done < <(sed -n "2,$((header - 1))p" "$b1")
  local header_bytes size
  header_bytes="$(head -n "$header" "$b1" | wc -c | tr -d ' ')" || die "could not size the header"
  size="$(wc -c < "$b1" | tr -d ' ')" || die "could not size the bundle"
  if [[ $RC -eq 0 && $bad -eq 0 && "$size" == "$((header_bytes + total))" ]] \
    && printf '%s' "$OUT" | jq -e --arg b "$b1" --argjson n "$n" '.bundle == $b and .files == $n' >/dev/null 2>&1; then
    pass; else fail "shape: expected $n indexed files with real digests and an exact length, got rc=$RC bad=$bad size=$size out=$OUT err=$ERR"; fi

  # 2. Deterministic.
  run "$ROOT" --output "$TMP/b2.txt"
  if [[ $RC -eq 0 ]] && ! differs "$b1" "$TMP/b2.txt"; then
    pass; else fail "deterministic: two runs differ (rc=$RC)"; fi

  # A copy of the script and the crate for the cases that change them.
  local repo="$TMP/repo"
  mkdir -p "$repo/scripts" "$repo/skills/rex-teamlead/rexlead" || die "could not create $repo"
  cp "$SCRIPT" "$repo/scripts/" || die "could not copy the script"
  cp "$crate/Cargo.toml" "$crate/Cargo.lock" "$repo/skills/rex-teamlead/rexlead/" || die "could not copy the manifests"
  cp -R "$crate/src" "$repo/skills/rex-teamlead/rexlead/src" || die "could not copy the sources"

  # 3. Follows the source and leaves no temp file beside the bundle.
  printf '\n// edited by the test\n' >> "$repo/skills/rex-teamlead/rexlead/src/lib.rs" || die "could not edit a source file"
  mkdir -p "$TMP/b3" || die "could not create the output directory"
  run "$repo" --output "$TMP/b3/bundle.txt"
  if [[ $RC -eq 0 && -f "$TMP/b3/bundle.txt" ]] && differs "$b1" "$TMP/b3/bundle.txt" \
    && none_found "$TMP/b3" -name 'bundle.txt.*' && none_found "$repo/skills/rex-teamlead" -name 'rexlead-source.txt*'; then
    pass; else fail "follows source: expected a different bundle, no temp file and nothing written into the tree, got rc=$RC out=$OUT err=$ERR"; fi

  # 4. Unwritable target.
  run "$repo" --output "$TMP/absent/bundle.txt"
  if [[ $RC -eq 1 && -z "$OUT" && ! -e "$TMP/absent" ]] && one_error setup_error "temporary file"; then
    pass; else fail "unwritable: expected one setup_error and nothing created, got rc=$RC out=$OUT err=$ERR"; fi

  # 5. Unreadable source file (skipped for root, which reads anything).
  if [[ "$(id -u)" != 0 ]]; then
    chmod 000 "$repo/skills/rex-teamlead/rexlead/src/lib.rs" || die "could not make a source file unreadable"
    run "$repo" --output "$TMP/b5.txt"
    chmod 644 "$repo/skills/rex-teamlead/rexlead/src/lib.rs" || die "could not restore the source file"
    if [[ $RC -eq 1 && -z "$OUT" && ! -e "$TMP/b5.txt" ]] && one_error setup_error "src/lib.rs" \
      && none_found "$TMP" -maxdepth 1 -name 'b5.txt.*'; then
      pass; else fail "unreadable file: expected one setup_error naming it and no bundle, got rc=$RC out=$OUT err=$ERR"; fi
  else
    echo "note: skipped the unreadable-file case; it cannot fail for root" >&2
  fi

  # 6. Hostile output path.
  local odd="$TMP/o\"d\\d dir"
  mkdir -p "$odd" || die "could not create the odd directory"
  run "$repo" --output "$odd/bundle.txt"
  if [[ $RC -eq 0 ]] && printf '%s' "$OUT" | jq -e --arg b "$odd/bundle.txt" '.bundle == $b' >/dev/null 2>&1; then
    pass; else fail "hostile path: expected valid JSON naming the path, got rc=$RC out=$OUT err=$ERR"; fi

  # 7. Usage.
  local args usage_bad=0
  for args in "" --check "--output" "--output a b" now; do
    # shellcheck disable=SC2086 # each case is a word list on purpose
    run "$repo" $args
    { [[ $RC -eq 2 && -z "$OUT" ]] && one_error usage_error "--output"; } || usage_bad=1
  done
  if (( usage_bad == 0 )); then
    pass; else fail "usage: expected exit 2 usage_error for every bad argument list, last rc=$RC err=$ERR"; fi

  # 8. A temp file the cleanup cannot remove is reported, and the failure stands.
  local stuck="$TMP/stuck-bin"
  mkdir -p "$stuck" || die "could not create $stuck"
  printf '#!/bin/sh\nexit 1\n' > "$stuck/rm" || die "could not write the fake rm"
  printf '#!/bin/sh\nexit 1\n' > "$stuck/mv" || die "could not write the fake mv"
  chmod +x "$stuck/rm" "$stuck/mv" || die "could not chmod the fakes"
  OUT="$(PATH="$stuck:$PATH" bash "$repo/scripts/bundle-rexlead.sh" --output "$TMP/b8.txt" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
  if [[ $RC -eq 1 && -z "$OUT" && "$(printf '%s\n' "$ERR" | wc -l | tr -d ' ')" == 2 ]] \
    && printf '%s\n' "$ERR" | sed -n 1p | jq -e '.error.code == "setup_error"' >/dev/null 2>&1 \
    && printf '%s\n' "$ERR" | sed -n 2p | jq -e '.warning.code == "cleanup_failed" and (.warning.message | contains("b8.txt."))' >/dev/null 2>&1; then
    pass; else fail "cleanup failure: expected the move error then one cleanup_failed warning, got rc=$RC out=$OUT err=$ERR"; fi

  # 9. A path the reader would refuse stops the writer; without it the crate bundles.
  local odd_src="$repo/skills/rex-teamlead/rexlead/src/a b+c.rs" refused=0
  printf '// odd name\n' > "$odd_src" || die "could not write the odd source file"
  run "$repo" --output "$TMP/b9.txt"
  { [[ $RC -eq 1 && -z "$OUT" && ! -e "$TMP/b9.txt" ]] && one_error setup_error "src/a b+c.rs"; } || refused=1
  rm -f "$odd_src" || die "could not remove the odd source file"
  run "$repo" --output "$TMP/b9.txt"
  if [[ $refused -eq 0 && $RC -eq 0 && -s "$TMP/b9.txt" ]]; then
    pass; else fail "refused path: expected setup_error naming the odd file and then a bundle without it, got refused=$refused rc=$RC out=$OUT err=$ERR"; fi

  # 10. A directory is not a bundle path.
  mkdir -p "$TMP/outdir" || die "could not create the output directory"
  run "$repo" --output "$TMP/outdir"
  if [[ $RC -eq 1 && -z "$OUT" ]] && none_found "$TMP/outdir" -mindepth 1 && one_error setup_error "is a directory"; then
    pass; else fail "directory target: expected one setup_error and an empty directory, got rc=$RC out=$OUT err=$ERR"; fi

  # 11. A stdout that cannot be written fails with one error, the bundle in place.
  RC=0
  bash "$repo/scripts/bundle-rexlead.sh" --output "$TMP/b11.txt" 2>"$TMP/err" 1</dev/null || RC=$?
  ERR="$(cat "$TMP/err")"
  if [[ $RC -eq 1 && -s "$TMP/b11.txt" ]] && one_error setup_error "stdout"; then
    pass; else fail "unwritable stdout: expected one setup_error and the bundle written, got rc=$RC err=$ERR"; fi

  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
