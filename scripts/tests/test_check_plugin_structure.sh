#!/usr/bin/env bash
# Outcome-based tests for check-plugin-structure.sh.
#
# Each case builds a throwaway plugin tree and runs the gate against it.
#
# Covers:
#   1. well-formed tree with ACR manifest        -> exit 0, ok true
#   2. rule file missing                         -> exit 1, names the rule
#   3. skill without SKILL.md                    -> exit 1, names the skill
#   4. skill front matter without description    -> exit 1
#   5. skill name differs from its directory     -> exit 1
#   6. malformed native manifest                  -> exit 1, no crash
#   6b. manifest valid JSON but not an object    -> exit 2, actionable stderr
#   7. bad version and bad name                  -> exit 1, both reported
#   8. codex version differs                     -> exit 1
#   8b. codex manifest valid JSON, not an object -> exit 2, actionable stderr
#   9. ACR version differs, declared path absent -> exit 1, both reported
#   9b. rules a string, skills a boolean         -> exit 1 each
#   9d. codex manifest missing                   -> exit 1
#   9e. front matter never closed                -> exit 1
#   9f. description block scalar with no text    -> exit 1
#   9g. ACR manifest unreadable                  -> exit 1 (skipped as root)
#  10. no native manifest                         -> exit 2, empty stdout
#  11. this repository                           -> exit 0
#
# Run: bash scripts/tests/test_check_plugin_structure.sh
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/check-plugin-structure.sh"
[[ -f "$SCRIPT" && -r "$SCRIPT" ]] || { echo "fatal: script not readable at $SCRIPT" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }
cleanup() { [[ -n "${TMP:-}" ]] && ! rm -rf "$TMP" && echo "warn: could not remove $TMP" >&2; return 0; }
fatal() { echo "fatal: $1 — check that \$TMPDIR is writable, then rerun" >&2; exit 2; }

# tree <dir>: a well-formed plugin tree.
tree() {
  local d="$1"
  mkdir -p "$d/.native-plugin" "$d/.codex-plugin" "$d/rules" "$d/skills/demo" || fatal "cannot create $d"
  printf '# Rule\n' > "$d/rules/a.md" || fatal "write rule"
  printf -- '---\nname: demo\ndescription: >\n  A demo skill.\n---\n\n# Demo\n' > "$d/skills/demo/SKILL.md" || fatal "write skill"
  printf '{"name":"acme/demo","version":"1.2.3","description":"A demo.","rules":["rules/a.md"],"skills":["skills/demo"]}\n' > "$d/.native-plugin/plugin.json" || fatal "write manifest"
  printf '{"name":"acme-demo","version":"1.2.3"}\n' > "$d/.codex-plugin/plugin.json" || fatal "write codex manifest"
  printf 'schemaVersion: 2\nname: acme/demo\nversion: 1.2.3\nartifacts:\n  rules:\n    - id: a\n      path: rules/a.md\n      activation:\n        mode: always\n  skills:\n    - id: demo\n      path: skills/demo\n' > "$d/agent-plugin.yaml" || fatal "write acr manifest"
}

# retype <dir> <jq filter>: rewrite the native manifest through the filter.
retype() {
  if ! jq "$2" "$1/.native-plugin/plugin.json" > "$1/m.json"; then fatal "cannot edit the manifest in $1"; fi
  if ! mv "$1/m.json" "$1/.native-plugin/plugin.json"; then fatal "cannot replace the manifest in $1"; fi
}

# run <dir|""> -> OUT, ERR, RC
run() {
  OUT="$(bash "$SCRIPT" ${1:+"$1"} 2>"$TMP/err")"; RC=$?
  ERR="$(cat "$TMP/err")"
}

main() {
  TMP="$(mktemp -d)" || fatal "cannot create a temp dir"
  trap cleanup EXIT

  tree "$TMP/1"; run "$TMP/1"
  if [[ $RC -eq 0 ]] && jq -e '.ok == true and .errors == []' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "clean: RC=$RC OUT=$OUT ERR=$ERR"; fi

  tree "$TMP/2"; rm "$TMP/2/rules/a.md"; run "$TMP/2"
  if [[ $RC -eq 1 ]] && jq -e '.ok == false and (.errors | map(test("rule .rules/a.md. is not a file")) | any)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "missing rule: RC=$RC OUT=$OUT"; fi

  tree "$TMP/3"; rm "$TMP/3/skills/demo/SKILL.md"; run "$TMP/3"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("skills/demo: SKILL.md is missing")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "missing SKILL.md: RC=$RC OUT=$OUT"; fi

  tree "$TMP/4"; printf -- '---\nname: demo\n---\n# Demo\n' > "$TMP/4/skills/demo/SKILL.md"; run "$TMP/4"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("no description")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "no description: RC=$RC OUT=$OUT"; fi

  tree "$TMP/5"; printf -- '---\nname: other\ndescription: x\n---\n' > "$TMP/5/skills/demo/SKILL.md"; run "$TMP/5"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("must equal the directory name")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "name mismatch: RC=$RC OUT=$OUT"; fi

  tree "$TMP/6"; printf '{not json' > "$TMP/6/.native-plugin/plugin.json"; run "$TMP/6"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("not valid JSON")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "bad json: RC=$RC OUT=$OUT"; fi

  tree "$TMP/6b"; printf '[1]' > "$TMP/6b/.native-plugin/plugin.json"; run "$TMP/6b"
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q 'jq could not read' <<<"$ERR"; then pass; else fail "array manifest: RC=$RC OUT=$OUT ERR=$ERR"; fi

  tree "$TMP/7"; printf '{"name":"Bad Name","version":"1.2","description":"d"}\n' > "$TMP/7/.native-plugin/plugin.json"; run "$TMP/7"
  if [[ $RC -eq 1 ]] && jq -e '(.errors | map(test("is not <workspace>/<plugin>")) | any) and (.errors | map(test("not MAJOR.MINOR.PATCH")) | any)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "bad name/version: RC=$RC OUT=$OUT"; fi

  tree "$TMP/8"; printf '{"name":"acme-demo","version":"1.2.4"}\n' > "$TMP/8/.codex-plugin/plugin.json"; run "$TMP/8"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("codex-plugin.*differs")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "codex version: RC=$RC OUT=$OUT"; fi

  tree "$TMP/8b"; printf '[1]' > "$TMP/8b/.codex-plugin/plugin.json"; run "$TMP/8b"
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q 'jq could not read the version' <<<"$ERR"; then pass; else fail "array codex manifest: RC=$RC OUT=$OUT ERR=$ERR"; fi

  tree "$TMP/9"; printf 'schemaVersion: 2\nversion: 9.9.9\nartifacts:\n  rules:\n    - id: a\n      path: rules/gone.md\n' > "$TMP/9/agent-plugin.yaml"; run "$TMP/9"
  if [[ $RC -eq 1 ]] && jq -e '(.errors | map(test("agent-plugin.yaml: version")) | any) and (.errors | map(test("rules/gone.md. does not exist")) | any)' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "acr manifest: RC=$RC OUT=$OUT"; fi

  tree "$TMP/9b"; retype "$TMP/9b" '.rules = "rules/a.md"'; run "$TMP/9b"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("rules. must be an array")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "string rules: RC=$RC OUT=$OUT"; fi

  tree "$TMP/9c"; retype "$TMP/9c" '.skills = true'; run "$TMP/9c"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("skills. must be an array")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "boolean skills: RC=$RC OUT=$OUT"; fi

  tree "$TMP/9e"; printf -- '---\nname: demo\ndescription: >\n' > "$TMP/9e/skills/demo/SKILL.md"; run "$TMP/9e"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("never closed")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "unclosed front matter: RC=$RC OUT=$OUT"; fi

  tree "$TMP/9f"; printf -- '---\nname: demo\ndescription: >\n---\n# Demo\n' > "$TMP/9f/skills/demo/SKILL.md"; run "$TMP/9f"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("no description")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "empty block description: RC=$RC OUT=$OUT"; fi

  tree "$TMP/9d"; rm "$TMP/9d/.codex-plugin/plugin.json"; run "$TMP/9d"
  if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("codex-plugin/plugin.json is missing")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "missing codex manifest: RC=$RC OUT=$OUT"; fi

  if (( EUID != 0 )); then
    tree "$TMP/9g"; chmod 000 "$TMP/9g/agent-plugin.yaml" || fatal "cannot chmod the ACR fixture"; run "$TMP/9g"
    chmod 644 "$TMP/9g/agent-plugin.yaml" || fatal "cannot restore the ACR fixture"
    if [[ $RC -eq 1 ]] && jq -e '.errors | map(test("cannot be read")) | any' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "unreadable ACR manifest: RC=$RC OUT=$OUT ERR=$ERR"; fi
  fi

  mkdir -p "$TMP/10" || fatal "cannot create $TMP/10"; run "$TMP/10"
  if [[ $RC -eq 2 && -z "$OUT" ]] && grep -q 'not found' <<<"$ERR"; then pass; else fail "no manifest: RC=$RC OUT=$OUT ERR=$ERR"; fi

  run ""
  if [[ $RC -eq 0 ]] && jq -e '.ok == true' <<<"$OUT" >/dev/null 2>&1; then pass; else fail "this repository: RC=$RC OUT=$OUT ERR=$ERR"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
