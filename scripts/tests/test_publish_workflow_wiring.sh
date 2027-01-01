#!/usr/bin/env bash
# Wiring tests (the workflow is parsed with Ruby's YAML, never grepped) for the ACR steps of .github/workflows/publish.yml.
#
# Covers: every ACR step is gated on vars.ACR_PUBLISH == 'true'; `Publish`
# runs only on push and only when the check says so; the rehearsal runs only
# off push and only with --dry-run; `Publish` calls the gated-tip guard
# before publish-acr.sh.
#
# Run: bash scripts/tests/test_publish_workflow_wiring.sh
set -uo pipefail

SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

WF="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)/.github/workflows/publish.yml"
[[ -f "$WF" && -r "$WF" ]] || { echo "fatal: workflow not readable at $WF" >&2; exit 2; }

PASS=0; FAIL=0
pass() { PASS=$((PASS+1)); }
fail() { FAIL=$((FAIL+1)); echo "  FAIL: $1" >&2; }

command -v ruby >/dev/null 2>&1 || { echo "fatal: ruby required (parses the workflow YAML)" >&2; exit 2; }
command -v jq >/dev/null 2>&1 || { echo "fatal: jq required" >&2; exit 2; }

# step <name> <jq-expr>: evaluate <jq-expr> over the parsed step named <name>.
step() {
  jq -r --arg n "$1" "[.jobs[].steps[] | select(.name == \$n)][0] | $2" <<<"$PARSED"
}

main() {
  local name cond run
  PARSED=$(ruby -ryaml -rjson -e 'puts JSON.generate(YAML.safe_load(File.read(ARGV[0])))' "$WF") \
    || { echo "fatal: cannot parse $WF" >&2; exit 2; }

  # Every release job must check the same commit, even if a queued run starts on a later main.
  # shellcheck disable=SC2016 # Compare literal Actions expressions.
  if jq -e --arg pin '${{ needs.pin.outputs.sha }}' '
    def required: .if == null and (.["continue-on-error"] // false) == false;
    .jobs as $jobs |
    .concurrency["cancel-in-progress"] == false and .permissions.contents == "read" and
    $jobs.pin.outputs.sha == "${{ steps.pin.outputs.sha }}" and
    ($jobs.pin.steps[0].with.ref | contains("refs/heads/main") and contains("github.sha")) and
    (["rust", "bootstrap", "linux"] | all(.[]; $jobs[.] | .needs == "pin")) and
    ([$jobs.pin, $jobs.rust, $jobs.bootstrap, $jobs.linux] | all(.[];
       required and all(.steps[]; required))) and
    ($jobs.publish.needs | sort == ["bootstrap", "linux", "pin", "rust"]) and
    $jobs.publish.permissions.contents == "write" and
    ([$jobs | to_entries[] | select(.key != "publish") | .value.permissions.contents] |
      all(.[]; . == null or . == "read")) and
    ([$jobs.rust, $jobs.bootstrap, $jobs.linux, $jobs.publish] | all(.[];
       .steps[0].with.ref == $pin and required)) and
    ([$jobs.rust, $jobs.bootstrap] | all(.[];
       .steps[1].uses == "./.github/actions/rust-checks" and .steps[1].with.cache != "true")) and
    $jobs.rust.steps[1].with.suite == "crate" and
    $jobs.bootstrap.steps[1].with.suite == "bootstrap" and
    ([$jobs.linux.steps[].run // ""] | map(select(contains("scripts/run-"))) |
      length == 2 and (.[0] | contains("scripts/run-diagnostics.sh")) and
      (.[1] | contains("scripts/run-tests.sh --parallel"))) and
    ($jobs.publish.steps[1] | required and .env.GATED_SHA == $pin and (.run | contains("scripts/check-gated-tip.sh")))
  ' <<<"$PARSED" >/dev/null; then pass; else fail "parallel release checks must pin and gate publication"; fi

  for name in "Decide whether the version is unreleased" "Publish" "Rehearse the ACR publish"; do
    cond=$(step "$name" '.if // ""')
    if [[ "$cond" == *"vars.ACR_PUBLISH == 'true'"* ]]; then pass; else fail "'$name' is not gated on ACR_PUBLISH: '$cond'"; fi
  done

  cond=$(step Publish '.if // ""')
  if [[ "$cond" == *"github.event_name == 'push'"* && "$cond" == *"steps.acr.outputs.publish == 'true'"* ]]; then pass; else fail "Publish condition: $cond"; fi
  run=$(step Publish '.run // ""')
  # shellcheck disable=SC2016 # the literal text "$ASSEMBLED" "$LANDED" is the pattern, not an expansion
  if [[ "$run" == *'require-gated-tip.sh "$ASSEMBLED" "$LANDED"'* && "$run" == *publish-acr.sh* && "${run%%publish-acr.sh*}" == *require-gated-tip.sh* ]]; then pass; else fail "Publish does not guard the tip before publishing: $run"; fi

  # shellcheck disable=SC2016 # the workflow expression text is the literal expected value
  if [[ "$(step Publish '.env.ASSEMBLED // ""')" == '${{ steps.assemble.outputs.assembled }}' ]]; then pass; else fail "ASSEMBLED mapping: $(step Publish '.env.ASSEMBLED // ""')"; fi
  # shellcheck disable=SC2016 # the workflow expression text is the literal expected value
  if [[ "$(step Publish '.env.LANDED // ""')" == '${{ steps.release.outputs.landed }}' ]]; then pass; else fail "LANDED mapping: $(step Publish '.env.LANDED // ""')"; fi

  local bot_name="github-actions[bot]" bot_email="41898282+github-actions[bot]@users.noreply.github.com" var
  for var in GIT_AUTHOR_NAME GIT_COMMITTER_NAME; do
    if [[ "$(step Publish ".env.$var // \"\"")" == "$bot_name" ]]; then pass; else fail "$var is not $bot_name"; fi
  done
  for var in GIT_AUTHOR_EMAIL GIT_COMMITTER_EMAIL; do
    if [[ "$(step Publish ".env.$var // \"\"")" == "$bot_email" ]]; then pass; else fail "$var is not $bot_email"; fi
  done

  cond=$(step "Rehearse the ACR publish" '.if // ""')
  run=$(step "Rehearse the ACR publish" '.run // ""')
  if [[ "$cond" == *"github.event_name != 'push'"* && "$run" == *--dry-run* ]]; then pass; else fail "Rehearsal wiring: $cond / $run"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
