#!/usr/bin/env bash
# Resolve this Rex terminal's session id when `REX_SESSION` is not exported.
#
# A resumed Rex terminal may export `REX_BLOCK` without `REX_SESSION`; `rex whoami --json` still
# names the session (`session_id`). `rex-team.sh` and `hooks/rex-team-stop.sh` call this before
# they read `REX_SESSION`.
#
# Contract:
#   argv  : none.
#   env   : REX_SESSION, REX_BLOCK (a Rex terminal sets it), REX_TEAM_ROLE and REX_TEAM_TASK (a worker is
#           never resolved), REX_TEAM_REX_BIN (the `rex` executable, default `rex`), and
#           REX_SESSION_BUDGET_SEC (the `rex whoami` deadline, default 5).
#   stdout: one JSON object, `{"session":"session:<id>","source":"env"}` or `"source":"whoami"`.
#   stderr: `{"error":{"code","message"}}` on failure.
#   exit  : 0 resolved; 1 not resolvable (not a Rex terminal, a worker, `rex whoami` failed,
#           late or answered no session); 2 never.
set -euo pipefail

BUDGET_SEC="${REX_SESSION_BUDGET_SEC:-5}"

fail() { # <code> <message>
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$2" >&2
}

main() {
  local session="${REX_SESSION:-}" here out rc=0
  if [[ -n "${REX_TEAM_ROLE:-}" || -n "${REX_TEAM_TASK+x}" ]]; then
    fail "worker" "a Rex team worker never resolves a lead session — call this from the lead terminal, or unset REX_TEAM_ROLE and REX_TEAM_TASK if they are set by mistake"
    return 1
  fi
  if [[ -n "$session" ]]; then
    if [[ ! "$session" =~ ^(session:)?[A-Za-z0-9][A-Za-z0-9._-]*$ ]]; then
      fail "bad_session" "REX_SESSION is not a Rex session id — unset it or export the id from \`rex whoami --json\`"
      return 1
    fi
    printf '{"session":"session:%s","source":"env"}\n' "${session#session:}"
    return 0
  fi
  if [[ -z "${REX_BLOCK:-}" ]]; then
    fail "not_rex" "this is not a Rex terminal (neither REX_SESSION nor REX_BLOCK is set) — run it from a Rex pane"
    return 1
  fi
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)" || { fail "no_dir" "cannot resolve this script's own directory — run it by its full path from the installed plugin"; return 1; }
  out="$(bash "${here}/../../hooks/bounded-run.sh" "$BUDGET_SEC" "${REX_TEAM_REX_BIN:-rex}" whoami --json </dev/null 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    fail "whoami_failed" "\`rex whoami --json\` did not answer (exit ${rc}) — check the server with \`rex whoami\`, or export REX_SESSION from its session_id"
    return 1
  fi
  if [[ ! "$out" =~ \"session_id\"[[:space:]]*:[[:space:]]*\"(session:[A-Za-z0-9][A-Za-z0-9._-]*)\" ]]; then
    fail "no_session" "\`rex whoami --json\` named no session_id — update Rex, or export REX_SESSION by hand"
    return 1
  fi
  printf '{"session":"%s","source":"whoami"}\n' "${BASH_REMATCH[1]}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
