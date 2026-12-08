#!/usr/bin/env bash
# Render the Rex project board's plain text for a terminal: the live `watch`
# view and the full-snapshot pager of skills/rex-teamlead/references/board.md.
#
# Contract:
#   argv  : <live|page> <project> [<columns>]
#           live    print the board's `markdown` once, for `watch --exec`
#           page    open the whole `markdown` in `less`
#           project any path inside the project's checkout, passed to
#                   `rex-team.sh board --project`
#           columns the pane width; default the `COLUMNS` environment
#                   variable, then 80. Held within WIDTH_MIN to WIDTH_MAX,
#                   the bounds of `board --width`.
#   stdout: live: the board's `markdown` field, plain text, never JSON; this
#           is the board-view exception in rules/script-delegation.md.
#           page: whatever `less` writes.
#   stderr: this script's own diagnostics, and the board's own error
#           envelope unchanged when the board fails.
#   exit  : 0 the board rendered (page: `less` exited 0); 1 the board failed,
#           its JSON carried no `markdown` string, or `jq` or `less` is
#           missing; 2 usage error. page: a `less` failure exits with its own
#           code. A failed board prints nothing on stdout and opens no pager.
#   env   : COLUMNS (see columns), REX_TEAM_HOME and the other variables
#           rex-team.sh reads, passed through.
#   writes: nothing. `less` runs with LESSSECURE=1, LESSHISTFILE=-, no input
#           preprocessor and no lesskey file (page_in_less), so neither
#           history, a log file nor a preprocessor writes on its behalf.
# Runs under macOS /bin/bash 3.2.
set -euo pipefail

#: The bounds of `rex-team.sh board --width` (MIN_WIDTH, MAX_WIDTH in rexlead/src/board.rs).
WIDTH_MIN=40
WIDTH_MAX=500
WIDTH_DEFAULT=80

usage() { # <message>
  printf 'board-view: %s — usage: board-view.sh <live|page> <project> [<columns>]\n' "$1" >&2
  exit 2
}

# <columns> held within WIDTH_MIN..WIDTH_MAX; a value that is not digits is a usage error.
clamp_width() { # <columns>
  local raw="$1"
  if [[ ! "$raw" =~ ^[0-9]+$ ]]; then
    usage "columns '${raw}' is not a whole number of cells"
  fi
  raw="${raw#"${raw%%[!0]*}"}"
  raw="${raw:-0}"
  # Without leading zeros, more than four digits is far above WIDTH_MAX and may overflow shell arithmetic.
  if (( ${#raw} > 4 )) || (( raw > WIDTH_MAX )); then
    printf '%s' "$WIDTH_MAX"
  elif (( raw < WIDTH_MIN )); then
    printf '%s' "$WIDTH_MIN"
  else
    printf '%s' "$raw"
  fi
}

require() { # <command> <purpose>
  if ! command -v "$1" >/dev/null 2>&1; then
    printf 'board-view: %s is not on PATH — install it to %s, or give its directory in PATH\n' "$1" "$2" >&2
    exit 1
  fi
}

main() {
  if (( $# < 2 || $# > 3 )); then
    usage "expected 2 or 3 arguments, got $#"
  fi
  local mode="$1" project="$2" width here json page
  case "$mode" in
    live | page) ;;
    *) usage "mode '${mode}' is neither live nor page" ;;
  esac
  width="$(clamp_width "${3:-${COLUMNS:-$WIDTH_DEFAULT}}")"
  require jq "read the board's markdown"
  if [[ "$mode" == page ]]; then
    require less "page through the board"
  fi
  if ! here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"; then
    printf "board-view: cannot resolve the script's own directory — run it by its full path from the installed plugin\n" >&2
    exit 1
  fi

  # The board's own error envelope reaches stderr unchanged; nothing reaches stdout.
  if ! json="$(bash "${here}/rex-team.sh" board --project "$project" --width "$width")"; then
    exit 1
  fi
  if ! page="$(printf '%s\n' "$json" | jq -er '.markdown | strings')"; then
    printf 'board-view: the board printed no markdown string — run %s to see its JSON\n' "\`bash ${here}/rex-team.sh board\`" >&2
    exit 1
  fi
  if [[ "$mode" == live ]]; then
    printf '%s\n' "$page"
  else
    page_in_less "$page"
  fi
}

# Opens <text> in less with every feature that writes a file off: history, log files (`s`, `-o`),
# input preprocessors, and lesskey files, whose `#env` section overrides the environment.
page_in_less() { # <text>
  (
    unset LESSOPEN LESSCLOSE LESSSECURE_ALLOW LESSKEY_CONTENT
    export LESSSECURE=1 LESSHISTFILE=- LESSKEYIN=/dev/null LESSKEY=/dev/null LESSKEYIN_SYSTEM=/dev/null LESSKEY_SYSTEM=/dev/null
    # Not a pipe: under pipefail, quitting less before it drains the page would exit 141.
    exec less < <(printf '%s\n' "$1")
  )
}

# Entry-point guard (rules/file-hygiene.md Standalone Scripts).
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
