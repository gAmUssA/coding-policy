#!/usr/bin/env bash
# Codex SessionStart adapter.
#
# Contract:
#   stdin : the native SessionStart JSON object.
#   argv  : none, or one hook filename listed in hooks/session-start-hooks.txt.
#   stdout: the native hookSpecificOutput: policy paths and rule scopes with no
#           argument, or the named child hook's additionalContext translated.
#   exit  : 0 on success or a non-SessionStart event (silent); the child's own
#           status when it fails; 1 on invalid input, an unreadable manifest or
#           rule, a manifest path that escapes the plugin root, a child output
#           that is not one object with a string additionalContext, or a timeout.
#   side effects: none without an argument. A child hook keeps its documented
#           side effects and runs under hooks/bounded-run.sh for
#           HOOK_TIMEOUT_SEC (CODEX_SESSION_START_TIMEOUT_SEC overrides it), with
#           TESSL_PLUGIN_DIR set and the deadline exported to it as
#           SESSION_START_CHILD_DEADLINE_SEC so its own deadlines nest inside.
#   needs : bash, jq. Errors go to stderr.
set -euo pipefail

#: Seconds a child hook may run before bounded-run.sh stops its process group.
HOOK_TIMEOUT_SEC="${CODEX_SESSION_START_TIMEOUT_SEC:-45}"

die() { # <message>
  echo "codex-compat: cannot load policy context: $1; inspect the plugin installation" >&2
  exit 1
}

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)" || die "cannot resolve the plugin root"

# Set BUNDLED to the physical path of a plugin-relative file, refusing one outside ROOT.
# Results travel in globals: errexit is off inside a command substitution on bash 3.2.
bundled_path() { # <name>
  local name="$1" dir path
  case "$name" in
    /* | .. | ../* | */../* | */..) die "manifest path escapes the plugin root: $name" ;;
  esac
  path="$ROOT/$name"
  [[ ! -L "$path" ]] || die "manifest path escapes the plugin root: $name is a symlink"
  dir="$(cd "$(dirname "$path")" 2>/dev/null && pwd -P)" || die "$name: cannot read its directory"
  case "$dir/" in
    "$ROOT"/*) ;;
    *) die "manifest path escapes the plugin root: $name" ;;
  esac
  BUNDLED="$dir/${path##*/}"
}

# Set SCOPE from a rule's frontmatter.
rule_scope() { # <path>
  local path="$1" base line first=1 closed=0 always_true=0 always_false=0 apply=0
  base="${path##*/}"
  [[ -r "$path" ]] || die "$base: cannot read the rule"
  while IFS= read -r line || [[ -n "$line" ]]; do
    if (( first )); then
      first=0
      [[ "$line" == "---" ]] || die "$base: missing rule frontmatter"
      continue
    fi
    if [[ "$line" == "---" ]]; then closed=1; break; fi
    case "$line" in
      "alwaysApply: true") always_true=1 ;;
      "alwaysApply: false") always_false=1 ;;
      applyTo:*) apply=1 ;;
    esac
  done < "$path"
  (( closed )) || die "$base: missing rule frontmatter"
  if (( always_true )); then SCOPE="always-on"; return 0; fi
  if (( always_false && apply )); then SCOPE="conditional; read frontmatter scope"; return 0; fi
  die "$base: missing alwaysApply or conditional applyTo"
}

emit_context() { # <text>
  jq -n --arg c "$1" '{hookSpecificOutput: {hookEventName: "SessionStart", additionalContext: $c}}'
}

# Set CONTEXT to the policy text for <manifest>.
policy_context() { # <manifest>
  local manifest="$1" version name rules
  version="$(jq -er '.version | strings' "$manifest")" || die "$manifest: no version string"
  jq -e '(.rules | type == "array") and (.rules | length > 0) and all(.rules[]; type == "string")' "$manifest" >/dev/null 2>&1 \
    || die "$manifest: rules must be a non-empty list of strings"
  rules="$(jq -r '.rules[]' "$manifest")" || die "$manifest: no rules list"
  CONTEXT="gamussa/coding-policy $version is installed at $ROOT."
  CONTEXT+=$'\nRead the always-on rules listed below before repository work; apply conditional rules when their frontmatter scope matches the task. Preserve the scope and exceptions written in each rule.'
  CONTEXT+=$'\nRule references such as rules/foo.md resolve against this plugin root. Repository-specific instructions still apply.'
  CONTEXT+=$'\nCodex installation path adapter: for co-shipped skills/ paths or scripts under .tessl/plugins/gamussa/coding-policy or the same path under $HOME, use this installed plugin root instead. Keep git and gh in the consumer checkout. Read linked binding references from this root and preserve explicit Tessl onboarding and dependency-management operations.'
  while IFS= read -r name; do
    bundled_path "$name"
    rule_scope "$BUNDLED"
    CONTEXT+=$'\n'"- $BUNDLED ($SCOPE)"
  done <<<"$rules"
}

main() {
  local event_text event_name hook allowed out rc context child grep_rc
  command -v jq >/dev/null 2>&1 || die "jq is required — install it (brew install jq, apt-get install jq) and start a new session"
  event_text="$(cat && printf x)" || die "cannot read the hook input from stdin"
  event_text="${event_text%x}"
  jq -s -e 'length == 1 and (.[0] | type == "object")' <<<"$event_text" >/dev/null 2>&1 || die "hook input must be a JSON object"
  event_name="$(jq -s -r '.[0].hook_event_name // empty' <<<"$event_text")" || die "cannot read hook_event_name from the hook input"
  [[ "$event_name" == "SessionStart" ]] || return 0
  [[ -r "$ROOT/.tessl-plugin/plugin.json" ]] || die "cannot read .tessl-plugin/plugin.json"
  if (( $# == 0 )); then
    policy_context "$ROOT/.tessl-plugin/plugin.json"
    emit_context "$CONTEXT"
    return 0
  fi
  [[ -r "$ROOT/hooks/session-start-hooks.txt" ]] || die "cannot read hooks/session-start-hooks.txt"
  hook="$1"
  allowed=0
  if (( $# == 1 )); then
    grep_rc=0
    grep -Fxq -- "$hook" "$ROOT/hooks/session-start-hooks.txt" || grep_rc=$?
    case "$grep_rc" in
      0) allowed=1 ;;
      1) ;;
      *) die "cannot search hooks/session-start-hooks.txt (grep exit $grep_rc)" ;;
    esac
  fi
  (( allowed )) || die "expected one SessionStart hook filename from hooks/session-start-hooks.txt"
  bundled_path "hooks/$hook"
  child="$BUNDLED"
  rc=0
  out="$(printf '%s' "$event_text" | TESSL_PLUGIN_DIR="$ROOT" SESSION_START_CHILD_DEADLINE_SEC="$HOOK_TIMEOUT_SEC" \
    bash "$ROOT/hooks/bounded-run.sh" "$HOOK_TIMEOUT_SEC" bash "$child")" || rc=$?
  if (( rc )); then
    if (( rc == 124 )); then
      echo "codex-compat: $hook timed out after ${HOOK_TIMEOUT_SEC}s; inspect the plugin installation" >&2
      return 1
    fi
    echo "codex-compat: $hook exited $rc; inspect the hook diagnostics" >&2
    return "$rc"
  fi
  [[ -n "${out//[[:space:]]/}" ]] || return 0
  context="$(jq -s -e -j 'select(length == 1 and (.[0] | type == "object") and (.[0].additionalContext | type) == "string") | .[0].additionalContext + "x"' <<<"$out" 2>/dev/null)" \
    || die "SessionStart hook did not return additionalContext text"
  emit_context "${context%x}"
}

if [[ "${BASH_SOURCE[0]}" == "$0" ]]; then
  main "$@"
fi
