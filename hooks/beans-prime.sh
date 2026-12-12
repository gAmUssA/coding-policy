#!/usr/bin/env bash
# Load scoped tracking guidance and CLI commands for Beans repositories.
# SessionStart stays silent outside these repositories.
#
# Shared SessionStart constraints
#   - Informative only. Never blocks (always exits 0), never exits 2.
#   - No `Session-start status —` marker: the payload is agent instructions, not
#     a status the agent relays to the user (rules/hook-action-reporting.md).
#
# Contract:
#   stdin : consensus SessionStart JSON — not read (the script needs none of it).
#   stdout: in a beans repo, one JSON object {"additionalContext": "<guide>"}
#           carrying the CLI Commands section or a scoped help hint. Nothing otherwise.
#   exit  : always 0. A beans repo whose CLI is missing, fails, or prints nothing
#           warns to stderr with the install/inspect step and emits nothing
#           (rules/error-handling.md Shell Error Handling). A prime output
#           with no "## CLI Commands" heading warns on stderr and emits only
#           the pointer "Use beans --help for commands." — the retained help text.
#   state : none.
#   env   : BEANS_PRIME_START (test-only starting directory; defaults to $PWD).
set -euo pipefail

warn() { printf 'beans-prime: %s\n' "$1" >&2; }

# Echo the directory holding `.beans.yml`, searching upward from <start>, or
# return 1 when none is found. Mirrors the CLI's own config search.
find_beans_root() { # <start>
  local dir="$1"
  while :; do
    [[ -f "$dir/.beans.yml" ]] && { printf '%s' "$dir"; return 0; }
    [[ "$dir" == "/" || -z "$dir" ]] && return 1
    dir="$(dirname "$dir")"
  done
}

main() {
  local start root out rc=0
  start="${BEANS_PRIME_START:-$PWD}"
  root="$(find_beans_root "$start")" || return 0

  command -v jq >/dev/null 2>&1 || { warn "jq not found — install jq to load the beans guide"; return 0; }
  command -v beans >/dev/null 2>&1 || {
    warn "${root}/.beans.yml is present but the beans CLI is not on PATH — install it (brew install hmans/beans/beans) so the work tracker's guide loads (rules/work-tracking.md)"
    return 0
  }

  # Capture the CLI's stderr without a temp file. Codex stops a timed-out hook's
  # whole process group, and no trap runs on that kill, so any file made here
  # would be left behind. The inner group writes the CLI's stderr first, then
  # its exit code and stdout, each ended by a NUL, all onto one pipe.
  # Run from the beans root so the CLI's upward config search matches ours.
  local err="" rc_text=""
  if ! { IFS= read -r -d '' err; IFS= read -r -d '' rc_text; IFS= read -r -d '' out; } < <(
    { r=0; o="$(cd "$root" && beans prime)" || r=$?; printf '\0%s\0%s\0' "$r" "$o" >&2; } 2>&1
  ); then
    warn "could not read the output of beans prime in ${root} — the guide was not loaded"
    return 0
  fi
  rc="$rc_text"
  err="${err//$'\n'/ }"
  if (( rc != 0 )); then
    warn "beans prime failed (exit ${rc}) in ${root}: ${err:-no diagnostic} — run \`beans check\` there; the guide was not loaded"
    return 0
  fi
  if [[ -z "$out" ]]; then
    warn "beans prime printed nothing in ${root} — run \`beans check\` there; the guide was not loaded"
    return 0
  fi

  # The CLI preamble assigns every request a bean. Keep the command reference.
  local marker=$'\n## CLI Commands\n'
  out=$'\n'"$out"
  if [[ "$out" == *"$marker"* ]]; then
    out="## CLI Commands"$'\n'"${out#*"$marker"}"
  else
    warn "no CLI Commands heading in beans prime — using beans --help guidance"
    out="Use beans --help for commands."
  fi
  local scope="Answer a local lookup without a bean. For a substantial investigation or change, reuse or create a bean before work. Respect read-only limits. Follow rules/work-tracking.md."
  jq -n --arg c "$scope"$'\n\n'"$out" '{additionalContext: $c}' ||
    warn "could not emit the beans guide as JSON — the guide was not loaded"
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
