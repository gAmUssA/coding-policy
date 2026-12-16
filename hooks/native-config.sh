#!/usr/bin/env bash
# Render a project hook fragment for an explicitly selected native host.
# stdout JSON {hooks}, no writes. Exit 2 for usage, 1 for setup or parse errors.
set -euo pipefail

main() {
  if [[ $# != 1 || ( "$1" != claude-code && "$1" != codex ) ]]; then
    echo "usage: bash hooks/native-config.sh claude-code|codex" >&2
    return 2
  fi
  local root
  root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P) || return 1
  command -v jq >/dev/null || { echo 'Install jq to render native hooks.' >&2; return 1; }
  jq -e --arg host "$1" --arg root "$root" '
    .nativeHooks[$host] as $native
    | select(($native.Stop | length) == 1)
    | {hooks: {SessionStart: ($native.SessionStart // .nativeHooks["claude-code"].SessionStart),
               Stop: $native.Stop}}
    | .hooks[][].hooks[].command |=
        ((capture("^bash \"\\$\\{POLICY_PLUGIN_DIR\\}/hooks/(?<file>[a-z-]+\\.sh)\"$") // error("unexpected hook")) as $c
         | "bash " + (($root + "/hooks/" + $c.file) | @sh))
  ' "$root/.native-plugin/plugin.json" || {
    echo 'Cannot render native hooks. Check the native manifest and jq.' >&2
    return 1
  }
}
if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then main "$@"; fi
