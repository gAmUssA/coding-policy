#!/usr/bin/env bash
# Wiring tests for the ACR steps of .github/workflows/publish.yml.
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

# step_block <name>: the text of the step named <name>, up to the next step.
step_block() {
  awk -v n="      - name: $1" '
    $0 == n { on = 1; print; next }
    on && /^      - name:/ { exit }
    on { print }' "$WF"
}

main() {
  local name block cond
  for name in "Decide whether the version is unreleased" "Publish" "Rehearse the ACR publish"; do
    block=$(step_block "$name")
    if [[ -n "$block" ]] && grep -q "if: .*vars.ACR_PUBLISH == 'true'" <<<"$block"; then pass; else fail "'$name' is not gated on ACR_PUBLISH"; fi
  done

  block=$(step_block "Publish")
  cond=$(grep -m1 '^        if:' <<<"$block")
  if grep -q "github.event_name == 'push'" <<<"$cond" && grep -q "steps.acr.outputs.publish == 'true'" <<<"$cond"; then pass; else fail "Publish condition: $cond"; fi
  # shellcheck disable=SC2016 # the literal text "$LANDED" is the pattern, not an expansion
  if grep -q 'scripts/require-gated-tip.sh "\$LANDED"' <<<"$block" && grep -q 'scripts/publish-acr.sh' <<<"$block" \
    && [[ $(grep -n 'require-gated-tip' <<<"$block" | head -1 | cut -d: -f1) -lt $(grep -n 'publish-acr.sh' <<<"$block" | head -1 | cut -d: -f1) ]]; then pass; else fail "Publish does not guard the tip before publishing"; fi

  block=$(step_block "Rehearse the ACR publish")
  cond=$(grep -m1 '^        if:' <<<"$block")
  if grep -q "github.event_name != 'push'" <<<"$cond" && grep -q -- '--dry-run' <<<"$block"; then pass; else fail "Rehearsal wiring: $cond"; fi

  echo "─────────────────────────────────────────────"
  if (( FAIL > 0 )); then echo "FAILED: ${FAIL} of $((PASS+FAIL)) checks" >&2; exit 1; fi
  echo "PASSED: all ${PASS} checks"
  echo "test-summary: passed=${PASS} failed=${FAIL} token=${SUMMARY_TOKEN}"
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
