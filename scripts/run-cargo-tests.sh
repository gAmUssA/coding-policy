#!/usr/bin/env bash
# Run one Cargo package's tests and pass only when tests actually ran
# (rules/testing-standards.md: a run that executes zero tests is a failure).
# The one entry point for this guard: scripts/run-tests.sh, the rust-checks
# CI action and the publish workflow all call it.
#
# cargo runs from the manifest's own directory, so rustup picks the
# toolchain that directory's rust-toolchain.toml pins.
#
# Usage:  scripts/run-cargo-tests.sh <path/to/Cargo.toml>
# Env:    CARGO_BIN names the cargo binary (default cargo), so the guard's own
#         test can stub it.
# stdout: one JSON object — {"manifest": "<path>", "passed": N, "ok": bool};
#         N sums cargo's "test result: ok. <N> passed" lines.
# stderr: cargo's own output, then the verdict's reason when it fails.
# Exit:   0 cargo exited 0 and N > 0; 1 cargo failed or ran zero tests;
#         2 usage error, a missing manifest or cargo not found.

set -euo pipefail

CARGO_RE='^test result: ok\. ([0-9]+) passed'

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
  local dir output rc=0 line passed=0
  dir="$(cd "$(dirname "$manifest")" && pwd)"
  output="$(mktemp)"
  (cd "$dir" && "$cargo" test --locked --manifest-path "$dir/Cargo.toml") > "$output" 2>&1 || rc=$?
  cat "$output" >&2
  while IFS= read -r line || [[ -n "$line" ]]; do
    if [[ "$line" =~ $CARGO_RE ]]; then
      passed=$((passed + BASH_REMATCH[1]))
    fi
  done < "$output"
  rm -f "$output"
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
