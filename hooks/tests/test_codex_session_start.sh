#!/usr/bin/env bash
# Outcome-based tests for hooks/codex-session-start.sh, run the way Codex runs
# it: the SessionStart JSON on stdin, an optional hook filename in argv, the
# native hookSpecificOutput on stdout. The script, bounded-run.sh and a fixture
# manifest, rules and child hooks are copied into a temp plugin whose path
# holds a space. Plus package checks over hooks/hooks.json and the manifests.
#
# The harness drops `set -e` to aggregate results, so every fixture-setup
# command is checked explicitly (rules/error-handling.md aggregate-reporting
# carve-out).
#
# Run: bash hooks/tests/test_codex_session_start.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

die() { echo "fatal: $*" >&2; exit 2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  ✗ FAIL: $1" >&2; }

EVENT='{"hook_event_name":"SessionStart","cwd":"/fixture/repository"}'

# need <label> <command...>: NEED = the command's stdout. A failed or empty lookup
# records a failed check and leaves a marker no expected value matches.
need() {
  local label="$1"; shift
  if ! NEED="$("$@")" || [[ -z "$NEED" ]]; then fail "$label: lookup failed or empty ($*)"; NEED="<lookup failed: $label>"; fi
}

# <name> <expected> <actual>
check_eq() { if [[ "$2" == "$3" ]]; then pass; else fail "$1: expected [$2], got [$3]"; fi; }
# <name> <haystack> <needle>
check_has() { if [[ "$2" == *"$3"* ]]; then pass; else fail "$1: expected [$3] in [$2]"; fi; }

mk_plugin() { # <dir>
  rm -rf "$1" || die "cannot reset $1"
  mkdir -p "$1/hooks" "$1/rules" "$1/.native-plugin" || die "cannot create $1"
  cp "$REPO/hooks/codex-session-start.sh" "$REPO/hooks/bounded-run.sh" "$1/hooks/" || die "cannot copy the hooks"
  printf '%s\n' '{"version":"1.2.3","rules":["rules/always.md","rules/scoped.md"]}' > "$1/.native-plugin/plugin.json" || die "cannot write the fixture manifest — check the temp directory is writable"
  printf 'check.sh\n' > "$1/hooks/session-start-hooks.txt" || die "cannot write the fixture hook list — check the temp directory is writable"
  printf -- '---\nalwaysApply: true\n---\n# Always\n' > "$1/rules/always.md" || die "cannot write the fixture rule always.md — check the temp directory is writable"
  printf -- '---\nalwaysApply: false\napplyTo: "hooks/** — editing hooks"\n---\n# Scoped\n' > "$1/rules/scoped.md" || die "cannot write the fixture rule scoped.md — check the temp directory is writable"
}

# run_hook <plugin> <event> [args...]: sets OUT, ERR, RC.
run_hook() {
  local plugin="$1" event="$2"; shift 2
  OUT="$(printf '%s' "$event" | bash "$plugin/hooks/codex-session-start.sh" "$@" 2>"$TMP/err")"
  RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd -P)" || die "cannot resolve the repository"
  command -v jq >/dev/null 2>&1 || die "jq is required"
  TMP="$(mktemp -d)" || die "cannot create a temp directory"
  trap cleanup EXIT
  PASS=0; FAIL=0
  local plugin="$TMP/plugin with spaces" text

  echo "== 1. context names the version, paths and scopes =="
  mk_plugin "$plugin"
  root="$(cd "$plugin" && pwd -P)"
  run_hook "$plugin" "$EVENT"
  check_eq "1 exit" 0 "$RC"
  text="$(jq -r '.hookSpecificOutput.additionalContext' <<<"$OUT")"
  check_eq "1 event name" SessionStart "$(jq -r '.hookSpecificOutput.hookEventName' <<<"$OUT")"
  check_has "1 version" "$text" "gamussa/coding-policy 1.2.3"
  check_has "1 always" "$text" "$root/rules/always.md (always-on)"
  check_has "1 scoped" "$text" "$root/rules/scoped.md (conditional; read frontmatter scope)"
  check_has "1 skill root" "$text" "skills/ paths"
  check_has "1 working directory" "$text" "consumer checkout"
  check_has "1 path adapter" "$text" "use this installed plugin root instead"

  echo "== 2. other events are silent =="
  run_hook "$plugin" '{"hook_event_name":"Stop"}'
  check_eq "2" "0|||" "$RC|$OUT|$ERR|"

  echo "== 3. invalid input is reported =="
  run_hook "$plugin" '[]'
  check_eq "3 exit" 1 "$RC"; check_has "3" "$ERR" "JSON object"
  run_hook "$plugin" 'not json'
  check_eq "3b exit" 1 "$RC"; check_has "3b" "$ERR" "JSON object"

  echo "== 4. a missing rule is reported, nothing on stdout =="
  mk_plugin "$plugin"; rm "$plugin/rules/always.md" || die "rm"
  run_hook "$plugin" "$EVENT"
  check_eq "4 exit" 1 "$RC"; check_has "4" "$ERR" "inspect the plugin installation"; check_eq "4 stdout" "" "$OUT"

  echo "== 5. a conditional rule without applyTo is reported =="
  mk_plugin "$plugin"; printf -- '---\nalwaysApply: false\n---\n' > "$plugin/rules/scoped.md" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT"
  check_eq "5 exit" 1 "$RC"; check_has "5" "$ERR" "applyTo"

  echo "== 6. a rule path cannot escape the plugin =="
  mk_plugin "$plugin"; printf '%s\n' '{"version":"1.2.3","rules":["../outside.md"]}' > "$plugin/.native-plugin/plugin.json" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT"
  check_eq "6 exit" 1 "$RC"; check_has "6" "$ERR" "escapes the plugin root"

  echo "== 7. a hook outside the list is never executed =="
  mk_plugin "$plugin"
  # shellcheck disable=SC2016 # the fixture text must reach the child unexpanded
  printf 'touch "$POLICY_PLUGIN_DIR/ran"\n' > "$plugin/hooks/session-start.sh" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT" ../check.sh
  check_eq "7a exit" 1 "$RC"; check_has "7a" "$ERR" "session-start-hooks.txt"
  run_hook "$plugin" "$EVENT" session-start.sh
  check_eq "7b exit" 1 "$RC"; check_has "7b" "$ERR" "session-start-hooks.txt"
  if [[ ! -e "$plugin/ran" ]]; then pass; else fail "7: the unlisted hook ran"; fi

  echo "== 8. a child's context, stdin and plugin dir are preserved =="
  mk_plugin "$plugin"
  # shellcheck disable=SC2016 # the fixture text must reach the child unexpanded
  printf 'set -euo pipefail\nevent="$(cat)"\njq -n --arg c "$(jq -r .cwd <<<"$event")|$POLICY_PLUGIN_DIR|$SESSION_START_CHILD_DEADLINE_SEC" %s\n' "'{additionalContext: \$c}'" > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT" check.sh
  check_eq "8 exit" 0 "$RC"
  check_eq "8 context" "/fixture/repository|$root|45" "$(jq -r '.hookSpecificOutput.additionalContext' <<<"$OUT")"

  echo "== 9. rex-team-status without a built rexlead reports an unknown state =="
  mk_plugin "$plugin"; cp "$REPO/hooks/rex-team-status.sh" "$plugin/hooks/" || die "cp"
  printf 'rex-team-status.sh\n' > "$plugin/hooks/session-start-hooks.txt" || die "cannot write the fixture hook list — check the temp directory is writable"
  mkdir "$TMP/records" || die "mkdir"; printf '{}\n' > "$TMP/records/alpha.json" || die "cannot write a fixture file — check the temp directory is writable"
  OUT="$(printf '%s' "$EVENT" | env -u REX_SESSION -u REX_TEAM_TASK -u REX_TEAM_ROLE REX_BLOCK=block:me REX_TEAM_HOME="$TMP/records" bash "$plugin/hooks/codex-session-start.sh" rex-team-status.sh 2>"$TMP/err")"; RC=$?
  check_eq "9 exit" 0 "$RC"
  check_eq "9 context" "Session-start status — rex team: state unknown, no usable rexlead for this plugin version — run any \`rex-team.sh\` command once to build it, then start a new session" \
    "$(jq -r '.hookSpecificOutput.additionalContext' <<<"$OUT")"

  echo "== 10. a silent child stays silent =="
  mk_plugin "$plugin"; printf 'exit 0\n' > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT" check.sh
  check_eq "10" "0|" "$RC|$OUT"

  echo "== 11. a child failure keeps its status and stderr =="
  printf "echo 'fixture failure' >&2\nexit 7\n" > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT" check.sh
  check_eq "11 exit" 7 "$RC"; check_has "11" "$ERR" "fixture failure"; check_eq "11 stdout" "" "$OUT"

  echo "== 12. malformed child output is reported =="
  for bad in 'not JSON' '[]' '{"additionalContext":false}'; do
    printf "printf '%%s\\\\n' '%s'\n" "$bad" > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
    run_hook "$plugin" "$EVENT" check.sh
    check_eq "12 [$bad] exit" 1 "$RC"; check_has "12 [$bad]" "$ERR" "inspect the plugin installation"
  done

  echo "== 13. a child past its deadline is reported and its group stopped =="
  # shellcheck disable=SC2016 # the fixture text must reach the child unexpanded
  printf 'sleep 30 &\necho $! > "$POLICY_PLUGIN_DIR/pid"\nwait\n' > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
  OUT="$(printf '%s' "$EVENT" | CODEX_SESSION_START_TIMEOUT_SEC=1 bash "$plugin/hooks/codex-session-start.sh" check.sh 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
  check_eq "13 exit" 1 "$RC"; check_has "13" "$ERR" "timed out"
  pid="$(cat "$plugin/pid" 2>/dev/null)"
  if [[ ! "$pid" =~ ^[0-9]+$ ]]; then fail "13: the child never recorded its sleep pid"
  elif kill -0 "$pid" 2>/dev/null; then fail "13: the child's sleep survived the deadline"
  else pass; fi

  echo "== 13b. stricter inputs: two events, mixed rules, two child objects, a symlinked rule =="
  mk_plugin "$plugin"
  run_hook "$plugin" "$EVENT$EVENT"
  check_eq "13b two events exit" 1 "$RC"; check_has "13b two events" "$ERR" "JSON object"
  printf '%s\n' '{"version":"1.2.3","rules":["rules/always.md",7]}' > "$plugin/.native-plugin/plugin.json" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT"
  check_eq "13b mixed rules exit" 1 "$RC"; check_has "13b mixed rules" "$ERR" "non-empty list of strings"
  mk_plugin "$plugin"
  printf '%s\n' '{"version":"1.2.3","rules":[]}' > "$plugin/.native-plugin/plugin.json" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT"
  check_eq "13b empty rules exit" 1 "$RC"
  mk_plugin "$plugin"
  # shellcheck disable=SC2016 # the fixture text must reach the child unexpanded
  printf 'echo %s\necho %s\n' "'{\"additionalContext\":\"a\"}'" "'{\"additionalContext\":\"b\"}'" > "$plugin/hooks/check.sh" || die "cannot write a fixture file — check the temp directory is writable"
  run_hook "$plugin" "$EVENT" check.sh
  check_eq "13b two child objects exit" 1 "$RC"; check_eq "13b two child objects stdout" "" "$OUT"
  printf 'outside\n' > "$TMP/outside.md" || die "cannot write a fixture file — check the temp directory is writable"
  rm "$plugin/rules/scoped.md" || die "rm"
  ln -s "$TMP/outside.md" "$plugin/rules/scoped.md" || die "symlink"
  run_hook "$plugin" "$EVENT"
  check_eq "13b symlinked rule exit" 1 "$RC"; check_has "13b symlinked rule" "$ERR" "escapes the plugin root"

  echo "== 13d. an unreadable hook list is an error, not an unlisted hook =="
  mk_plugin "$plugin"; rm "$plugin/hooks/session-start-hooks.txt" || die "rm"; mkdir "$plugin/hooks/session-start-hooks.txt" || die "mkdir"
  run_hook "$plugin" "$EVENT" check.sh
  check_eq "13d exit" 1 "$RC"; check_has "13d" "$ERR" "cannot search"

  echo "== 13c. without jq the adapter names the missing tool =="
  mk_plugin "$plugin"
  mkdir "$TMP/nojq" || die "mkdir"
  for tool in bash cat dirname basename grep; do ln -s "$(command -v "$tool")" "$TMP/nojq/$tool" || die "link $tool"; done
  OUT="$(printf '%s' "$EVENT" | PATH="$TMP/nojq" "$TMP/nojq/bash" "$plugin/hooks/codex-session-start.sh" 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
  check_eq "13c exit" 1 "$RC"; check_has "13c" "$ERR" "jq is required"

  echo "== 14. hooks.json registers the adapter for every source and the original handlers =="
  local registered selected expected actual
  need registered jq -c '[.hooks.SessionStart[].hooks[].command]' "$REPO/hooks/hooks.json"; registered="$NEED"
  for source in startup resume clear compact fork; do
    # shellcheck disable=SC2016 # jq program text, not shell expansion
  need "selected for $source" jq -c --arg s "$source" '[.hooks.SessionStart[] | select((.matcher // "") == "" or (.matcher | split("|") | index($s))) | .hooks[].command]' "$REPO/hooks/hooks.json"; selected="$NEED"
    check_eq "14 source $source" "$registered" "$selected"
  done
  # shellcheck disable=SC2016 # the fixture text must reach the child unexpanded
  if jq -e --arg c 'bash "${PLUGIN_ROOT}/hooks/codex-session-start.sh"' '[.hooks.SessionStart[].hooks[].command] | index($c)' "$REPO/hooks/hooks.json" >/dev/null; then pass; else fail "14: the policy-loading handler is not registered"; fi
  need "original handler list" grep -v '^[[:space:]]*$' "$REPO/hooks/session-start-hooks.txt"; expected="$(paste -sd, - <<<"$NEED")"
  # shellcheck disable=SC2016 # jq program text, not shell expansion
  need "registered handler names" jq -r '[.hooks.SessionStart[].hooks[].command | split(" ") | last | gsub("\""; "") | select(endswith(".sh")) | select(. != "${PLUGIN_ROOT}/hooks/codex-session-start.sh")] | join(",")' "$REPO/hooks/hooks.json"; actual="${NEED##*/}"
  check_eq "14 handler order" "$expected" "$actual"

  echo "== 15. the Codex manifest matches the native manifest =="
  need "native version" jq -er '.version | strings' "$REPO/.native-plugin/plugin.json"; expected="$NEED"
  need "Codex version" jq -er '.version | strings | split("+")[0]' "$REPO/.codex-plugin/plugin.json"; check_eq "15 version" "$expected" "$NEED"
  need "Codex name" jq -er '.name | strings' "$REPO/.codex-plugin/plugin.json"; check_eq "15 name" gamussa-coding-policy "$NEED"
  need "native skills" jq -er '.skills[]' "$REPO/.native-plugin/plugin.json"; expected="$(sort <<<"$NEED" | paste -sd, -)"
  actual="$(cd "$REPO" && for f in skills/*/SKILL.md; do dirname "$f"; done | sort | paste -sd, -)" || actual="<listing failed>"
  check_eq "15 skills" "$expected" "$actual"

  echo "== 16. the Stop handlers match native's native Codex Stop hooks =="
  # shellcheck disable=SC2016 # jq program text, not shell expansion
  need "native Stop hooks" jq -ec '.nativeHooks.codex.Stop | arrays | [.[].hooks[].command | gsub("\\$\\{POLICY_PLUGIN_DIR\\}"; "${PLUGIN_ROOT}")]' "$REPO/.native-plugin/plugin.json"; expected="$NEED"
  need "Codex Stop hooks" jq -ec '.hooks.Stop | arrays | [.[].hooks[].command]' "$REPO/hooks/hooks.json"; check_eq "16" "$expected" "$NEED"

  echo "test-summary: passed=$PASS failed=$FAIL token=$SUMMARY_TOKEN"
  (( FAIL == 0 ))
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
