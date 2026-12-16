#!/usr/bin/env bash
# Select this project's earlier team sessions that look idle or empty.
#
# A session is selected only when its full id is live in Rex, every usable task record naming it
# has no open obligation and no workers and is not the current task, it is neither the current
# session nor the lead's, and every block in it runs a plain shell in the
# foreground with no reported program status. Background jobs are not visible to this check.
# Records of projects the board could not resolve (`repo` null) are not read.
# Self-contained beside rex-team.sh: the released package ships skills/ without hooks/.
#
# Contract:
#   argv  : --repo <path> --task <current task> --session <session id `up` returned>
#           [--id <session:...>] to recheck that one session and no other.
#   env   : REX_SESSION, or REX_BLOCK to ask `rex whoami --json` for the lead's session; a worker
#           (REX_TEAM_ROLE or REX_TEAM_TASK) has no lead session. REX_TEAM_REX_BIN
#           (default `rex`), EARLIER_SESSIONS_CALL_SEC (deadline per external command, default 10).
#   stdout: one JSON object, `{"sessions":[{"task","session","state"}],"incomplete":[<reason>]}`;
#           `state` is `idle` or `empty`. A session whose evidence is unavailable is left out of
#           `sessions` and named in `incomplete`. A protected or busy session is in neither.
#   stderr: `{"error":{"code","message"}}` on exit 1 or 2.
#   exit  : 0 an answer, partial or whole; 1 jq is missing or the script directory cannot be resolved; 2 usage error.
#   effect: none. Runs only `board`, `status`, `rex whoami`, `rex ls`, `rex block ls` and the
#           `process` and `program_status` block reads.
set -euo pipefail

CALL_SEC="${EARLIER_SESSIONS_CALL_SEC:-10}"
POLL_SEC=0.1
# Polls between SIGTERM and SIGKILL once a call is past its deadline.
TERM_GRACE_POLLS=10
SHELLS='["zsh","bash","fish","sh"]'
REX="${REX_TEAM_REX_BIN:-rex}"
HERE=""
LEAD=""
INCOMPLETE=()
OUT=""

fail() { # <code> <message without quotes or backslashes>
  printf '{"error":{"code":"%s","message":"%s"}}\n' "$1" "$2" >&2
}

usage() {
  fail usage_error "usage: earlier-sessions.sh --repo <path> --task <task> --session <session> [--id session:<id>]"
}

# A zombie has exited and holds no pipe; an unreadable process table counts as running.
group_running() { # <pgid>
  local table rc=0
  if ! table="$(ps -A -o pgid= -o stat=)"; then return 0; fi
  awk -v g="$1" '$1 == g && $2 !~ /^Z/ { found = 1 } END { exit !found }' <<<"$table" || rc=$?
  [[ $rc -ne 1 ]]
}

# Runs a command in its own process group, so the deadline also stops what it spawned.
bounded() { # <command> [args...]
  local pid rc=0 start=$SECONDS i
  set -m
  "$@" </dev/null &
  pid=$!
  set +m
  while group_running "$pid"; do
    if (( SECONDS - start > CALL_SEC )); then
      if kill -TERM -- "-$pid"; then
        for (( i = 0; i < TERM_GRACE_POLLS; i++ )); do
          group_running "$pid" || return 124
          sleep "$POLL_SEC"
        done
      fi
      if group_running "$pid" && ! kill -KILL -- "-$pid"; then return 125; fi
      return 124
    fi
    sleep "$POLL_SEC"
  done
  wait "$pid" || rc=$?
  return "$rc"
}

# Runs a read under the deadline into OUT; non-zero when it failed or ran late.
ask() { # <command> [args...]
  OUT="$(bounded "$@" 2>/dev/null)"
}

resolve_lead() {
  if [[ -n "${REX_TEAM_ROLE:-}" || -n "${REX_TEAM_TASK+x}" ]]; then return 1; fi
  local session="${REX_SESSION:-}"
  if [[ -n "$session" ]]; then
    [[ "$session" =~ ^(session:)?[A-Za-z0-9][A-Za-z0-9._-]*$ ]] || return 1
    LEAD="session:${session#session:}"
    return 0
  fi
  [[ -n "${REX_BLOCK:-}" ]] || return 1
  ask "$REX" whoami --json || return 1
  LEAD="$(jq -er '.session_id | select(type == "string" and test("^session:[A-Za-z0-9][A-Za-z0-9._-]*$"))' <<<"$OUT" 2>/dev/null)"
}

# Prints idle, empty, protected or unknown for one live session.
classify() { # <session> <rows json> <task>
  local session="$1" rows="$2" task="$3" name workers blocks block verdict
  if ! verdict="$(jq -r --arg s "$session" --arg t "$task" '
      [.[] | select(.session == $s)] as $r
      | if any($r[]; .task == $t) then "protected"
        elif any($r[]; (.open_attention | type) == "number" and .open_attention > 0) then "protected"
        elif all($r[]; .open_attention == 0 and (.task | type) == "string") then "clear"
        else "unknown" end' <<<"$rows")"; then
    echo unknown; return 0
  fi
  if [[ "$verdict" != clear ]]; then echo "$verdict"; return 0; fi

  local names
  if ! names="$(jq -r --arg s "$session" '.[] | select(.session == $s) | .task' <<<"$rows")"; then
    echo unknown; return 0
  fi
  while IFS= read -r name; do
    if ! ask bash "${HERE}/rex-team.sh" status --task "$name"; then echo unknown; return 0; fi
    if ! workers="$(jq -r 'if (.workers | type) == "object" then (.workers | length) else "unknown" end' <<<"$OUT" 2>/dev/null)"; then
      echo unknown; return 0
    fi
    case "$workers" in
      0) ;;
      '' | unknown) echo unknown; return 0 ;;
      *) echo protected; return 0 ;;
    esac
  done <<<"$names"

  if ! ask "$REX" block ls --session "$session" --json --short=false; then echo unknown; return 0; fi
  if ! blocks="$(jq -r 'if (.blocks | type) == "array" and all(.blocks[]; (.block_id | type) == "string")
      then .blocks[].block_id else error("shape") end' <<<"$OUT" 2>/dev/null)"; then
    echo unknown; return 0
  fi
  if [[ -z "$blocks" ]]; then echo empty; return 0; fi
  while IFS= read -r block; do
    if ! ask "$REX" block call --session "$session" --block "$block" process; then echo unknown; return 0; fi
    if ! verdict="$(jq -r --argjson shells "$SHELLS" '.foreground.name as $n
        | if ($n | type) != "string" then "unknown"
          elif any($shells[]; . == $n) then "clear" else "protected" end' <<<"$OUT" 2>/dev/null)"; then
      echo unknown; return 0
    fi
    if [[ "$verdict" != clear ]]; then echo "${verdict:-unknown}"; return 0; fi
    if ! ask "$REX" block call --session "$session" --block "$block" program_status; then echo unknown; return 0; fi
    if ! verdict="$(jq -r 'if (.records | type) != "array" then "unknown"
        elif .records == [] then "clear" else "protected" end' <<<"$OUT" 2>/dev/null)"; then
      echo unknown; return 0
    fi
    if [[ "$verdict" != clear ]]; then echo "${verdict:-unknown}"; return 0; fi
  done <<<"$blocks"
  echo idle
}

answer() { # <selected json array>
  local reasons='[]'
  if (( ${#INCOMPLETE[@]} > 0 )); then
    reasons="$(printf '%s\n' "${INCOMPLETE[@]}" | jq -R . | jq -s -c .)"
  fi
  jq -n -c --argjson sessions "$1" --argjson incomplete "$reasons" \
    '{sessions: $sessions, incomplete: $incomplete}'
}

main() {
  local repo="" task="" current="" only=""
  while (( $# > 0 )); do
    if (( $# < 2 )); then usage; return 2; fi
    case "$1" in
      --repo) repo="$2" ;;
      --task) task="$2" ;;
      --session) current="$2" ;;
      --id) only="$2" ;;
      *) usage; return 2 ;;
    esac
    shift 2
  done
  if [[ -z "$repo" || -z "$task" || -z "$current" || ! "$CALL_SEC" =~ ^[1-9][0-9]*$ ]]; then usage; return 2; fi
  if [[ -n "$only" && ! "$only" =~ ^session:[A-Za-z0-9][A-Za-z0-9._-]*$ ]]; then usage; return 2; fi
  if ! command -v jq >/dev/null 2>&1; then
    fail no_jq "jq not found — continue the round. To enable the session check on macOS, run brew install jq"
    return 1
  fi
  if ! HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; then
    fail no_dir "cannot resolve the script directory — run it by its full path from the installed plugin"
    return 1
  fi

  local rows live unreadable
  if ! resolve_lead; then
    INCOMPLETE+=("the lead's own session is unknown")
    answer '[]'; return 0
  fi
  if ! ask bash "${HERE}/rex-team.sh" board --project "$repo" ||
    ! rows="$(jq -c '[.projects[] | select(.repo != null)
      | if (.repo | type) == "string" and (.tasks | type) == "array" then .tasks[] else error("shape") end]' <<<"$OUT" 2>/dev/null)"; then
    INCOMPLETE+=("the project's task records could not be read")
    answer '[]'; return 0
  fi
  if ! unreadable="$(jq -r '[.[] | select(.error != null or (.session | type) != "string") | .task // "unnamed"] | join(", ")' <<<"$rows")"; then
    INCOMPLETE+=("the project's task records could not be read")
    answer '[]'; return 0
  fi
  if [[ -n "$unreadable" ]]; then INCOMPLETE+=("unusable task records: ${unreadable}"); fi
  rows="$(jq -c '[.[] | select(.error == null and (.session | type) == "string")]' <<<"$rows")"
  if ! ask "$REX" ls --json ||
    ! live="$(jq -c 'if (.sessions | type) == "array" then [.sessions[].session_id] else error("shape") end' <<<"$OUT" 2>/dev/null)"; then
    INCOMPLETE+=("live Rex sessions could not be listed")
    answer '[]'; return 0
  fi

  local candidates session state selected='[]'
  candidates="$(jq -r --argjson live "$live" --arg current "$current" --arg lead "$LEAD" --arg only "$only" '
    [.[].session] | unique | .[]
    | select(. as $s | any($live[]; . == $s))
    | select(. != $current and . != ("session:" + ($current | ltrimstr("session:"))) and . != $lead)
    | select($only == "" or . == $only)' <<<"$rows")"
  while IFS= read -r session; do
    [[ -n "$session" ]] || continue
    state="$(classify "$session" "$rows" "$task")"
    case "$state" in
      idle | empty)
        selected="$(jq -c --arg s "$session" --arg state "$state" --argjson rows "$rows" \
          '. + [{task: ([$rows[] | select(.session == $s) | .task] | join(", ")), session: $s, state: $state}]' <<<"$selected")"
        ;;
      protected) ;;
      *) INCOMPLETE+=("${session} could not be checked") ;;
    esac
  done <<<"$candidates"
  answer "$selected"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
