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

# A zombie has exited and holds no pipe; an unreadable process table counts as running.
rex_group_running() { # <pgid>
  local table rc=0
  if ! table="$(ps -A -o pgid= -o stat=)"; then return 0; fi
  awk -v g="$1" '$1 == g && $2 !~ /^Z/ { found = 1 } END { exit !found }' <<<"$table" || rc=$?
  [[ $rc -ne 1 ]]
}

# Runs a command in its own process group, so the deadline also stops what it spawned.
rex_bounded_read() { # <seconds> <command> [args...]
  local limit="$1"
  shift
  [[ "$limit" =~ ^[1-9][0-9]*$ ]] || return 2
  local POLL_SEC=0.1 TERM_GRACE_POLLS=10
  local pid rc=0 start=$SECONDS i
  set -m
  "$@" </dev/null &
  pid=$!
  set +m
  while rex_group_running "$pid"; do
    if (( SECONDS - start > limit )); then
      if kill -TERM -- "-$pid"; then
        for (( i = 0; i < TERM_GRACE_POLLS; i++ )); do
          rex_group_running "$pid" || return 124
          sleep "$POLL_SEC"
        done
      fi
      if rex_group_running "$pid" && ! kill -KILL -- "-$pid"; then return 125; fi
      return 124
    fi
    sleep "$POLL_SEC"
  done
  wait "$pid" || rc=$?
  return "$rc"
}

rex_session_error() { # <code> <message>
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$2" >&2
}

rex_resolve_session() {
  local session="${REX_SESSION:-}" out rc=0
  if [[ -n "${REX_TEAM_ROLE:-}" || -n "${REX_TEAM_TASK+x}" ]]; then
    rex_session_error "worker" "a Rex team worker never resolves a lead session — call this from the lead terminal, or unset REX_TEAM_ROLE and REX_TEAM_TASK if they are set by mistake"
    return 1
  fi
  if [[ -n "$session" ]]; then
    if [[ ! "$session" =~ ^(session:)?[A-Za-z0-9][A-Za-z0-9._-]*$ ]]; then
      rex_session_error "bad_session" "REX_SESSION is not a Rex session id — unset it or export the id from \`rex whoami --json\`"
      return 1
    fi
    printf '{"session":"session:%s","source":"env"}\n' "${session#session:}"
    return 0
  fi
  if [[ -z "${REX_BLOCK:-}" ]]; then
    rex_session_error "not_rex" "this is not a Rex terminal (neither REX_SESSION nor REX_BLOCK is set) — run it from a Rex pane"
    return 1
  fi
  out="$(rex_bounded_read "${REX_SESSION_BUDGET_SEC:-5}" "${REX_TEAM_REX_BIN:-rex}" whoami --json 2>/dev/null)" || rc=$?
  if (( rc != 0 )); then
    rex_session_error "whoami_failed" "\`rex whoami --json\` did not answer (exit ${rc}) — check the server with \`rex whoami\`, or export REX_SESSION from its session_id"
    return 1
  fi
  if [[ ! "$out" =~ \"session_id\"[[:space:]]*:[[:space:]]*\"(session:[A-Za-z0-9][A-Za-z0-9._-]*)\" ]]; then
    rex_session_error "no_session" "\`rex whoami --json\` named no session_id — update Rex, or export REX_SESSION by hand"
    return 1
  fi
  printf '{"session":"%s","source":"whoami"}\n' "${BASH_REMATCH[1]}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  rex_resolve_session "$@"
fi
