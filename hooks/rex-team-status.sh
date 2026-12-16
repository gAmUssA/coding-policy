#!/usr/bin/env bash
# SessionStart: name the live Rex team workers and their state
# (docs/adr/0052-rex-team-session-start-status-in-rust.md).
#
# Silent outside a Rex terminal (neither REX_BLOCK nor REX_SESSION set) and in
# a worker's terminal (REX_TEAM_TASK or REX_TEAM_ROLE set). Otherwise it runs
# `rexlead --session-start-status`, the binary
# skills/rex-teamlead/build-rexlead.sh built on first use, located with
# `--locate --path` (the path on descriptor 3) and never built here; its
# env/stdout contract is skills/rex-teamlead/rexlead/src/session_status.rs.
# Stdin is not read.
#
# When no usable rexlead runs (none built for this plugin version yet, or it
# exits non-zero, its partial stdout dropped) this hook checks only whether
# task records may exist: a records directory ($REX_TEAM_HOME, else
# ~/.rex-team as rexlead resolves it) that provably does not exist or holds
# no *.json entry stays silent; any other answers one status that the team
# state is unknown, with a warning (a failed rexlead adds its own stderr), never that there is no worker. It
# parses no record and queries no Rex on that path.
#
#   stdout: nothing, or one {"additionalContext": "Session-start status — rex team: ..."} line.
#   stderr: warnings, each `rex-team-status: <message>`.
#   exit  : always 0.
set -euo pipefail

readonly MARKER='Session-start status — rex team: '

warn() { printf 'rex-team-status: %s\n' "$1" >&2; }

# The account's home directory from the password database (bash expands
# `~` from it when HOME is unset), printed without a newline; fails when it
# cannot be entered.
account_home() {
  CDPATH='' cd -- ~ 2>/dev/null && printf '%s' "$PWD"
}

# The records directory as rexlead resolves it (context.rs Env::home_dir):
# a non-empty REX_TEAM_HOME; else HOME, set even if empty, less trailing
# slashes (nothing left is /), else the account home; then /.rex-team.
records_dir() {
  local home
  if [[ -n "${REX_TEAM_HOME:-}" ]]; then
    printf '%s' "$REX_TEAM_HOME"
    return 0
  fi
  if [[ -n "${HOME+set}" ]]; then
    home="$HOME"
  elif ! home="$(account_home && printf x)"; then
    return 1
  else
    home="${home%x}"
  fi
  while [[ "$home" == */ ]]; do home="${home%/}"; done
  printf '%s/.rex-team' "$home"
}

# True when <path> provably does not exist: its nearest existing ancestor
# stats, is a searchable directory that does not list the next component, or
# is no directory at all. An ancestor that cannot be searched or listed, a
# symlink whose target cannot be stat'd, or a component the ancestor lists
# although it cannot be stat'd (a macOS deny-readattr ACL) proves nothing.
proven_absent() { # <path>
  local path="$1" child="" listed
  while [[ ! -e "$path" && ! -L "$path" ]]; do
    if [[ "$path" == / || "$path" == . ]]; then
      return 1
    fi
    child="$path"
    case "$path" in
      */*) path="${path%/*}"; path="${path:-/}" ;;
      *) path=. ;;
    esac
  done
  [[ -e "$path" ]] || return 1
  [[ ! -d "$path" ]] && return 0
  [[ -x "$path" && -r "$path" && -n "$child" ]] || return 1
  # An exit-status failure of find means the listing is unknown, never absent.
  case "$path" in /*) ;; *) path="./$path" ;; esac
  listed="$(find -H "$path" -mindepth 1 -maxdepth 1 -exec sh -c 'for f; do if [ "${f##*/}" = "$0" ]; then echo listed; fi; done' "${child##*/}" {} + 2>/dev/null)" || return 1
  [[ -z "$listed" ]]
}

# True unless the records directory provably does not exist or provably
# holds no *.json entry. The entry check is one `find` listing by name, so
# dotfiles count as the reader lists them, an entry whose metadata cannot be
# read still counts, no shell glob option applies, and a listing error means
# records may exist.
records_may_exist() {
  local dir match
  # The x keeps trailing newlines, which command substitution would strip, in the name.
  dir="$(records_dir && printf x)" || return 0
  dir="${dir%x}"
  if [[ ! -e "$dir" && ! -L "$dir" ]]; then
    if proven_absent "$dir"; then
      return 1
    fi
    return 0
  fi
  if [[ ! -d "$dir" ]]; then
    return 0
  fi
  case "$dir" in /*) ;; *) dir="./$dir" ;; esac
  if ! match="$(find -H "$dir" -mindepth 1 -maxdepth 1 -name '*.json' -print -quit 2>/dev/null)"; then
    return 0
  fi
  [[ -n "$match" ]]
}

# Without a reader: warn <why> and print the unknown status <reason>, both
# only when task records may exist.
unknown() { # <why> <reason>
  records_may_exist || return 0
  warn "$1"
  printf '{"additionalContext": "%s"}\n' "${MARKER}state unknown, $2"
}

main() {
  local plugin_root locator diagnose binary out rc=0
  [[ -n "${REX_BLOCK:-}${REX_SESSION:-}" ]] || return 0
  [[ -z "${REX_TEAM_TASK:-}${REX_TEAM_ROLE:-}" ]] || return 0
  if ! plugin_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"; then
    unknown 'cannot resolve the plugin directory — reinstall the plugin' \
      'the status hook cannot find its plugin — reinstall coding-policy, then start a new session'
    return 0
  fi
  locator="${plugin_root}/skills/rex-teamlead/build-rexlead.sh"
  # The locator's JSON stdout is dropped; descriptor 3 carries the bare path.
  if ! binary="$(bash "$locator" --locate --path 3>&1 1>/dev/null 2>/dev/null)" \
    || [[ "$binary" != /* || ! -f "$binary" || ! -x "$binary" ]]; then
    printf -v diagnose 'bash %q --locate' "$locator"
    # shellcheck disable=SC2016 # the backticks are literal Markdown in the status text
    unknown "no usable rexlead is built for this plugin version — run \`${diagnose}\` to see why" \
      'no usable rexlead for this plugin version — run any `rex-team.sh` command once to build it, then start a new session'
    return 0
  fi
  out="$("$binary" --session-start-status </dev/null)" || rc=$?
  if (( rc != 0 )); then
    unknown "rexlead --session-start-status failed (exit ${rc})" \
      "rexlead could not read the team records (exit ${rc}) — run \`team status --task <task>\` for each task to see why"
    return 0
  fi
  [[ -z "$out" ]] || printf '%s\n' "$out"
  return 0
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
