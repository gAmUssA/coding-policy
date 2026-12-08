#!/usr/bin/env bash
# Language-diagnostics gate (rules/language-diagnostics.md): run the
# headless engines over the first-party trees and fail on any finding so
# CI gates at zero. shellcheck is the engine behind bash-language-server;
# pyright is the Python engine (scope: pyrightconfig.json). Mirrors
# scripts/run-tests.sh — CI calls it on every PR (tests.yml) before the
# unit suites.
#
# Every engine always runs (explicit rc capture, not error suppression per
# rules/error-handling.md) so one invocation surfaces every finding.
#
# Rust (docs/adr/0047-rexlead-in-rust.md): where `uname -s` is Darwin, each
# Cargo package under the scanned roots (a Cargo.toml outside any target/
# directory) also runs `cargo fmt --check` and `cargo clippy --all-targets
# --locked -- -D warnings`, and cargo becomes a required engine. Each cargo
# command runs from its package's directory, so rustup honors the toolchain
# that directory's rust-toolchain.toml pins. Elsewhere the packages are
# skipped with a note: rexlead builds on macOS only.
#
# `set -uo pipefail`, not `set -euo pipefail`: this script takes
# rules/error-handling.md Shell Error Handling's carve-out for a script
# running independent checks and reporting an aggregate. All four
# preconditions hold — shellcheck and pyright are independent; each rc is
# captured explicitly and aggregated into a non-zero exit; only `-e` is
# dropped; and the two setup steps that gate the checks — base-dir presence
# and engine presence — carry their own explicit checks below (per the
# carve-out's silent-corruption clause; the engines' own runs need no such
# guard, since their exit codes are exactly what this script captures).
#
# Output:
#   stderr: each engine's native findings plus per-engine progress.
#   env   : CARGO_BIN names the cargo binary (default cargo), so the
#           runner's own test can stub it.
# Usage: scripts/run-diagnostics.sh [base-dir]
#   base-dir  Tree whose skills/, scripts/, hooks/, .github/actions/, and
#             .github/codex-review/ are scanned for shell scripts.
#             Defaults to the repo root. The
#             optional arg exists so the runner's own test can point it at
#             a fixture tree.
#             pyright always runs against pyrightconfig.json at the cwd,
#             independent of base-dir.
# Exit: 0 if every engine reports zero findings, 1 on any finding (a Cargo
#       package whose directory cannot be resolved counts as one), 2 on
#       setup error (repo root unresolvable, base dir missing, no scripts
#       found, engine absent).

set -uo pipefail

# Best-effort temp cleanup. Without `set -e` a failing bare `rm` here would
# leave the tmpfile with no signal at all; warn, never silence
# (rules/error-handling.md Shell Error Handling).
discard() {
  local f="$1"
  if [[ -n "$f" ]] && ! rm -f "$f"; then
    echo "run-diagnostics: warning: could not remove temp file ${f} — remove it by hand" >&2
  fi
}

main() {
  local base="${1:-}"
  if [[ -z "$base" ]]; then
    if ! base="$(dirname "${BASH_SOURCE[0]}")" || ! base="$(cd "$base/.." 2>/dev/null && pwd)"; then
      echo "run-diagnostics: cannot resolve the repo root from ${BASH_SOURCE[0]} — pass the base dir as the first argument" >&2
      return 2
    fi
  fi
  if [[ ! -d "$base" ]]; then
    echo "run-diagnostics: base dir not found: $base" >&2
    return 2
  fi

  local roots=()
  [[ -d "$base/skills" ]] && roots+=("$base/skills")
  [[ -d "$base/scripts" ]] && roots+=("$base/scripts")
  # First-party hook scripts (hooks/*.sh + their tests) — gate them at the
  # same zero-findings bar as every other shipped shell script.
  [[ -d "$base/hooks" ]] && roots+=("$base/hooks")
  # Composite-action bodies extracted to real scripts per
  # rules/script-delegation.md — gate them too so an action script is held
  # to the same zero-findings bar.
  [[ -d "$base/.github/actions" ]] && roots+=("$base/.github/actions")
  # The policy-reviewer driver scripts (post-review.sh, mask-secrets.sh,
  # assert-no-secret-leak.sh + their tests) are deterministic shell held to
  # the same bar.
  [[ -d "$base/.github/codex-review" ]] && roots+=("$base/.github/codex-review")
  if [[ ${#roots[@]} -eq 0 ]]; then
    echo "run-diagnostics: none of skills/, scripts/, hooks/, .github/actions/, .github/codex-review/ found under $base" >&2
    return 2
  fi

  local packages=() pkg pkglist os
  if ! pkglist="$(mktemp 2>/dev/null)"; then
    echo "run-diagnostics: cannot create a temp file — make TMPDIR (${TMPDIR:-/tmp}) exist and be writable, then rerun" >&2
    return 2
  fi
  if ! find "${roots[@]}" -type f -name Cargo.toml -not -path '*/target/*' -print0 | sort -z > "$pkglist"; then
    discard "$pkglist"
    echo "run-diagnostics: Cargo package discovery (find) failed under $base" >&2
    return 2
  fi
  while IFS= read -r -d '' pkg; do
    [[ -n "$pkg" ]] && packages+=("$pkg")
  done < "$pkglist"
  discard "$pkglist"
  if ! os="$(uname -s)"; then
    echo "run-diagnostics: uname -s failed — cannot tell whether the Rust checks apply" >&2
    return 2
  fi
  local rust=0
  if [[ ${#packages[@]} -gt 0 && "$os" == Darwin ]]; then
    rust=1
  elif [[ ${#packages[@]} -gt 0 ]]; then
    echo "run-diagnostics: note: skipped rustfmt and clippy for ${#packages[@]} Cargo package(s) — they run on macOS only" >&2
  fi

  local engine
  for engine in shellcheck pyright; do
    if ! command -v "$engine" >/dev/null 2>&1; then
      echo "run-diagnostics: $engine not installed — install it in CI (see .github/workflows/tests.yml)" >&2
      return 2
    fi
  done
  # An absolute cargo path survives the per-package cd below.
  local cargo=""
  if (( rust )); then
    if ! cargo="$(command -v "${CARGO_BIN:-cargo}" 2>/dev/null)"; then
      echo "run-diagnostics: ${CARGO_BIN:-cargo} not installed — install it in CI (see .github/workflows/tests.yml)" >&2
      return 2
    fi
    [[ "$cargo" == /* ]] || cargo="$PWD/$cargo"
  fi

  # NUL-safe discovery (a Unix path may contain spaces or newlines). A temp
  # file keeps find's exit observable through the pipe (see run-tests.sh).
  local tmplist
  if ! tmplist="$(mktemp 2>/dev/null)"; then
    echo "run-diagnostics: cannot create a temp file — make TMPDIR (${TMPDIR:-/tmp}) exist and be writable, then rerun" >&2
    return 2
  fi
  if ! find "${roots[@]}" -type f -name '*.sh' -print0 | sort -z > "$tmplist"; then
    discard "$tmplist"
    echo "run-diagnostics: shell-script discovery (find) failed under $base" >&2
    return 2
  fi
  local scripts=()
  local f
  while IFS= read -r -d '' f; do
    [[ -n "$f" ]] && scripts+=("$f")
  done < "$tmplist"
  discard "$tmplist"

  if [[ ${#scripts[@]} -eq 0 ]]; then
    echo "run-diagnostics: no shell scripts found under ${base}/{skills,scripts,.github/actions,.github/codex-review}" >&2
    return 2
  fi

  local rc=0

  echo "▶ shellcheck (${#scripts[@]} script(s))" >&2
  if shellcheck "${scripts[@]}"; then
    echo "  ✓ shellcheck clean" >&2
  else
    echo "  ✗ shellcheck findings" >&2
    rc=1
  fi
  echo "" >&2

  echo "▶ pyright" >&2
  if pyright; then
    echo "  ✓ pyright clean" >&2
  else
    echo "  ✗ pyright findings" >&2
    rc=1
  fi
  echo "" >&2

  if (( rust )); then
    local dir
    for pkg in "${packages[@]}"; do
      if ! dir="$(dirname "$pkg")" || ! dir="$(cd "$dir" 2>/dev/null && pwd)"; then
        echo "  ✗ cannot enter the directory of $pkg — check its permissions" >&2
        rc=1
        continue
      fi
      echo "▶ rustfmt ($pkg)" >&2
      if (cd "$dir" && "$cargo" fmt --check --manifest-path "$dir/Cargo.toml"); then
        echo "  ✓ rustfmt clean" >&2
      else
        echo "  ✗ rustfmt findings" >&2
        rc=1
      fi
      echo "▶ clippy ($pkg)" >&2
      if (cd "$dir" && "$cargo" clippy --all-targets --locked --manifest-path "$dir/Cargo.toml" -- -D warnings); then
        echo "  ✓ clippy clean" >&2
      else
        echo "  ✗ clippy findings" >&2
        rc=1
      fi
      echo "" >&2
    done
  fi

  echo "─────────────────────────────────────────────" >&2
  if [[ $rc -eq 0 ]]; then
    echo "PASSED: diagnostics clean." >&2
  else
    echo "FAILED: diagnostics findings above." >&2
  fi

  return $rc
}

[[ "${BASH_SOURCE[0]}" == "${0}" ]] && main "$@"
