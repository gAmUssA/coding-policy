#!/usr/bin/env bash
# Rex-native team rounds (docs/adr/0016-rex-native-team-lead.md): the `team`
# command skills/rex-teamlead/SKILL.md runs, implemented by the Rust `rexlead`
# binary (docs/adr/0049-rexlead-cutover-to-rust.md).
#
# Contract:
#   argv  : `up`, `spawn`, `assign`, `wait`, `candidate`, `check`, `verdict`,
#           `package`, `authority`, `diagnose`, `ledger`, `attention`, `resolve`, `stow`, `resume`, `standup`, `retro`, `retros`, `suggest`, `status`, `down`, `board`; see rexlead/src/cli.rs,
#           forwarded verbatim to the binary build-rexlead.sh answers,
#           which it builds on first use for each plugin version.
#   stdout: one JSON object per command; nothing on failure.
#   stderr: `{"error":{"code","message"}}` on every failure, and nothing else:
#           the binary's own envelope (the last stderr line it writes) passes
#           through; this launcher's failures, a bootstrap failure, and a
#           binary that ends without an envelope use code `setup_error`.
#           Raw cargo, bootstrap or binary text is never forwarded, as it may
#           echo arguments. The additions are `{"warning":{"code","message"}}`
#           lines ahead of the answer, which the caller relays to the operator:
#           `cleanup_failed` (a first-use build's cache path to remove by
#           hand) and `lead_session_unknown` (no REX_SESSION could be resolved,
#           so the round is not bound to this terminal for the Stop gate).
#   exit  : 0 success; 1 Rex-side or setup failure; 2 usage error.
#   env   : REX_SESSION (when unset in a Rex terminal, rex-session.sh resolves it from `rex whoami --json`),
#           HOME (worktrees go under ~/.worktrees; the build cache under
#           ~/Library/Caches/coding-policy), REX_TEAM_HOME, REX_TEAM_REX_BIN,
#           REX_TEAM_GH_BIN, and what build-rexlead.sh reads.
set -euo pipefail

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

# Setup failures use the CLI error envelope on stderr.
setup_error() { # <message>
  printf '{"error":{"code":"setup_error","message":"%s"}}\n' "$(json_escape "$1")" >&2
}

main() {
  local skill_dir
  if ! skill_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; then
    setup_error "rex-team: cannot resolve the launcher's own directory — run it by its full path from the installed plugin"
    return 1
  fi
  if [[ ! -f "${skill_dir}/build-rexlead.sh" ]]; then
    setup_error "rex-team: build-rexlead.sh is missing from ${skill_dir} — reinstall the plugin with \`tessl install gamussa/coding-policy\`"
    return 1
  fi

  # Every line the bootstrap writes, on either stream, is one JSON object
  # (build-rexlead.sh header): its answer, a warning, or its error envelope.
  local boot boot_rc=0 line built="" failure=""
  boot="$(bash "${skill_dir}/build-rexlead.sh" 2>&1)" || boot_rc=$?
  while IFS= read -r line; do
    case "$line" in
      '{"binary":'*) built="$line" ;;
      '{"warning":'*) printf '%s\n' "$line" >&2 ;;
      '{"error":'*) failure="$line" ;;
    esac
  done <<< "$boot"
  if (( boot_rc != 0 )); then
    if [[ -n "$failure" ]]; then
      printf '%s\n' "$failure" >&2
    else
      setup_error "rex-team: build-rexlead.sh failed (exit ${boot_rc}) without an answer — run \`bash ${skill_dir}/build-rexlead.sh\` to see why"
    fi
    return 1
  fi
  if [[ ! "$built" =~ ^\{\"binary\":\"([^\"\\]*)\", ]]; then
    setup_error "rex-team: build-rexlead.sh named no usable binary path (a path holding a quote or backslash is not supported) — run \`bash ${skill_dir}/build-rexlead.sh\` to see its answer"
    return 1
  fi
  local binary="${BASH_REMATCH[1]}" rc=0 err last resolved
  # A resumed Rex terminal may export REX_BLOCK but no REX_SESSION: rex-session.sh names the session.
  if [[ -z "${REX_SESSION:-}" && -n "${REX_BLOCK:-}" && -z "${REX_TEAM_ROLE:-}" && -z "${REX_TEAM_TASK+x}" ]]; then
    if resolved="$(bash "${skill_dir}/rex-session.sh" 2>/dev/null)" && [[ "$resolved" =~ \"session\":\"([^\"\\]*)\" ]]; then
      export REX_SESSION="${BASH_REMATCH[1]}"
    else
      printf '{"warning":{"code":"lead_session_unknown","message":"REX_SESSION is not exported and rex whoami --json named no session, so this round is not bound to this terminal for the Stop gate — export REX_SESSION from the session_id of rex whoami --json and rerun"}}\n' >&2
    fi
  fi
  # stdout passes straight through on fd 3; stderr is captured, never forwarded.
  { err="$("$binary" "$@" 2>&1 1>&3 3>&-)" || rc=$?; } 3>&1
  if (( rc == 0 )); then
    return 0
  fi
  # The binary ends every failure with one envelope line; warnings may precede it.
  last="${err##*$'\n'}"
  if [[ "$last" == '{"error":'* ]]; then
    printf '%s\n' "$last" >&2
    return "$rc"
  fi
  setup_error "rex-team: rexlead exited ${rc} without an answer — run \`bash ${skill_dir}/build-rexlead.sh\` and check that the binary it names runs"
  return 1
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
