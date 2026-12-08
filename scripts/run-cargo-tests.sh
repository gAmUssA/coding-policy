#!/usr/bin/env bash
# Run one Cargo package's tests and pass only when tests actually ran
# (rules/testing-standards.md: a run that executes zero tests is a failure).
# The one entry point for this guard: scripts/run-tests.sh and the
# rust-checks CI action both call it.
#
# cargo runs from the manifest's own directory, so rustup picks the
# toolchain that directory's rust-toolchain.toml pins.
#
# Usage:  scripts/run-cargo-tests.sh <path/to/Cargo.toml>
# Env:    CARGO_BIN names the cargo binary (default cargo), so the guard's own
#         test can stub it.
# stdout: one JSON object — {"manifest": "<path>", "passed": N, "ok": bool};
#         N sums cargo's "test result: ok. <N> passed" lines.
# stderr: cargo's own output, then the verdict's reason when it fails; a
#         temp file the exit cleanup cannot remove adds one warning line
#         and never changes the exit status.
# Exit:   0 cargo exited 0 and N > 0; 1 cargo failed or ran zero tests;
#         2 usage error, a missing manifest, an unresolvable manifest
#         directory, cargo not found or no temp file.

set -euo pipefail

CARGO_RE='^test result: ok\. ([0-9]+) passed'

# cargo's captured output; the EXIT trap removes it.
OUTPUT=""
# Under `set -e` a failing rm here would end the trap with rm's status.
cleanup() {
  if [[ -n "$OUTPUT" ]] && ! rm -f "$OUTPUT" 2>/dev/null; then
    echo "run-cargo-tests: warning: could not remove the temp file ${OUTPUT} — remove it by hand" >&2
  fi
  return 0
}

# <text> as a JSON string body: quote, backslash and control bytes escaped.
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

main() {
  if (( $# != 1 )); then
    echo "run-cargo-tests: usage: run-cargo-tests.sh <path/to/Cargo.toml>" >&2
    return 2
  fi
  local manifest="$1" cargo="${CARGO_BIN:-cargo}"
  if [[ ! -f "$manifest" || "${manifest##*/}" != Cargo.toml ]]; then
    echo "run-cargo-tests: no Cargo.toml at ${manifest} — pass the package's manifest path" >&2
    return 2
  fi
  if ! command -v "$cargo" >/dev/null 2>&1; then
    echo "run-cargo-tests: '${cargo}' not found on PATH — install Rust (https://rustup.rs) on this runner; a missing cargo is a setup error, never a skip" >&2
    return 2
  fi
  local dir rc=0 line passed=0
  if ! dir="$(dirname "$manifest")" || ! dir="$(cd "$dir" 2>/dev/null && pwd)"; then
    echo "run-cargo-tests: cannot resolve the directory of ${manifest} — check that \`dirname\` runs and the directory is searchable, then rerun" >&2
    return 2
  fi
  trap cleanup EXIT
  if ! OUTPUT="$(mktemp 2>/dev/null)"; then
    OUTPUT=""
    echo "run-cargo-tests: cannot create a temp file for cargo's output — make TMPDIR (${TMPDIR:-/tmp}) exist and be writable, then rerun" >&2
    return 2
  fi
  (cd "$dir" && "$cargo" test --locked --manifest-path "$dir/Cargo.toml") > "$OUTPUT" 2>&1 || rc=$?
  cat "$OUTPUT" >&2
  while IFS= read -r line || [[ -n "$line" ]]; do
    if [[ "$line" =~ $CARGO_RE ]]; then
      passed=$((passed + BASH_REMATCH[1]))
    fi
  done < "$OUTPUT"
  local ok=false
  if (( rc == 0 && passed > 0 )); then ok=true; fi
  printf '{"manifest":"%s","passed":%d,"ok":%s}\n' "$(json_escape "$manifest")" "$passed" "$ok"
  if (( rc != 0 )); then
    echo "run-cargo-tests: cargo test exited ${rc} for ${manifest} — fix the failures above" >&2
    return 1
  fi
  if (( passed == 0 )); then
    echo "run-cargo-tests: exited 0 but cargo ran zero tests for ${manifest} — remove #[ignore] or add tests" >&2
    return 1
  fi
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
