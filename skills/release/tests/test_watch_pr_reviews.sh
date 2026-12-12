#!/usr/bin/env bash
# Outcome-based tests for watch-pr-reviews.sh.
#
# Covers the behaviors the watcher promises:
#   1. Ready on first poll — mergeable, CI success, the policy reviewer posted
#      and not CHANGES_REQUESTED → "ready", exit 0.
#   2. Deferred ready — first snapshot pending (policy reviewer not yet
#      posted), a later snapshot ready → polls, reaches "ready", exit 0.
#   3. Policy-verdict-required — mergeable and green with the policy reviewer
#      still "none" is NOT ready.
#   4. Zero inline comments is still ready — a clean verdict with no inline
#      comments is complete; the watcher does not wait for comments.
#   5. ci "none" with the policy verdict posted is not ready: an empty
#      checks read proves nothing, so only the local path ends it.
#   6. changes_requested — the policy reviewer's CHANGES_REQUESTED is terminal.
#   7. ci_failure — a failed check is terminal.
#   8. dirty — CONFLICTING mergeability is terminal.
#   9. pending_at_budget — every poll pending → exit 1, snapshot preserved.
#  10. Arg-count validation → exit 2 with usage.
#  11. Env-var validation — INTERVAL=0 and INTERVAL>BUDGET → exit 2.
#  12. Poll failure → exit 2.
#  13. Non-JSON snapshot → exit 2.
#  14. Cancelled checks, end to end — the real poll-pr-reviews.sh behind the
#      real entry point, with a fake `gh` on PATH: an unreplaced cancel is
#      never ready (pending_at_budget); a cancel replaced by a pass is ready.
#  15. Review lanes — per-lane gating; an advisory lane never gates or holds
#      ready; a Copilot review (no lane) is ignored end to end.
#  16. Enrollment and the local path (ADR 0065) — an unenrolled CI-only PR
#      is ready; an enrolled one waits for its verdict; missing metadata
#      never waives a gate; a PR with no hosted gate needs local proof bound
#      to head; discovery failure exits 2.
#
# Approach mirrors test_resolve_publish_run.sh: source the script (the main()
# guard prevents auto-run) and override `fetch_snapshot` + `sleep`. Because
# main() runs fetch_snapshot inside a command substitution (its own subshell),
# "which call is this" can't live in a shell variable — state lives in a
# tempfile the mock appends to and indexes into for each call's queued
# snapshot.
#
# Run: bash skills/release/tests/test_watch_pr_reviews.sh
# Exit 0 on all-pass; non-zero with a per-test diagnostic on failure.

# shellcheck disable=SC2329  # test cases run indirectly via run() ("$@" dispatch); shellcheck cannot trace dynamic invocation
set -uo pipefail

# The runner's per-suite token binds this suite's summary line to this
# suite (scripts/run-tests.sh header). Unset it so a harness run from
# here prints an empty token and never stands in for this one.
SUMMARY_TOKEN="${TEST_SUMMARY_TOKEN:-}"
unset TEST_SUMMARY_TOKEN

SCRIPT="$(cd "$(dirname "$0")/.." && pwd)/watch-pr-reviews.sh"
[[ -f "$SCRIPT" ]] || { echo "fatal: watch-pr-reviews.sh not found at $SCRIPT" >&2; exit 2; }

command -v jq >/dev/null 2>&1 || { echo "fatal: jq is required to run these tests" >&2; exit 2; }

# Fast, deterministic loop knobs. Call counts and exit codes are asserted,
# not wall-clock timing.
export WATCH_PR_REVIEWS_INTERVAL_SEC=1
export WATCH_PR_REVIEWS_BUDGET_SEC=3

# shellcheck disable=SC1090
source "$SCRIPT" || true
set +e

FAIL_COUNT=0
PASS_COUNT=0

TMPDIR_TEST=$(mktemp -d -t watch-pr-test.XXXXXX)
# Named handler ending `return 0`, not a bare `trap 'rm -rf ...'`: the
# EXIT trap's final command status becomes the process's exit status, so
# a failed cleanup would turn an all-green run non-zero and flake CI
# (rules/error-handling.md Shell Error Handling).
cleanup_tmp() {
  if [[ -n "${TMPDIR_TEST:-}" ]]; then
    if ! rm -rf "$TMPDIR_TEST"; then
      echo "warning: could not remove temp dir ${TMPDIR_TEST} — remove it by hand" >&2
    fi
  fi
  return 0
}
trap cleanup_tmp EXIT
export MOCK_CALLS_FILE="$TMPDIR_TEST/calls"
export MOCK_QUEUE_FILE="$TMPDIR_TEST/queue"

assert_eq() {
  local label="$1" expected="$2" actual="$3"
  [[ "$expected" == "$actual" ]] && return 0
  echo "    FAIL: ${label}: expected '${expected}', got '${actual}'" >&2
  return 1
}

run() {
  local name="$1"; shift
  if "$@"; then
    PASS_COUNT=$((PASS_COUNT + 1)); echo "  pass: $name"
  else
    FAIL_COUNT=$((FAIL_COUNT + 1)); echo "  FAIL: $name" >&2
  fi
}

# Override the snapshot source: return the next queued snapshot verbatim.
# A line "POLLFAIL" makes the mock exit non-zero (poll-pr-reviews.sh error);
# a line "GARBAGE" returns non-JSON. Records each call so tests can count polls.
fetch_snapshot() {
  echo "call" >> "$MOCK_CALLS_FILE"
  echo "$*" > "$TMPDIR_TEST/last_args"
  local n; n=$(wc -l < "$MOCK_CALLS_FILE" | tr -d ' ')
  local line; line=$(sed -n "${n}p" "$MOCK_QUEUE_FILE")
  # After the queue is exhausted, keep returning the last line so a
  # pending-forever queue drives the budget path deterministically.
  [[ -z "$line" ]] && line=$(tail -n 1 "$MOCK_QUEUE_FILE")
  case "$line" in
    POLLFAIL) return 1 ;;
    GARBAGE)  echo "not json"; return 0 ;;
    *)        echo "$line"; return 0 ;;
  esac
}

# Override sleep — record without waiting.
sleep() { echo "$1" >> "$TMPDIR_TEST/sleeps"; }

reset_mocks() {
  : > "$MOCK_CALLS_FILE"; : > "$MOCK_QUEUE_FILE"; : > "$TMPDIR_TEST/sleeps"
  INTERVAL_SEC=1
  BUDGET_SEC=3
}

queue() { for s in "$@"; do echo "$s" >> "$MOCK_QUEUE_FILE"; done; }
calls() { wc -l < "$MOCK_CALLS_FILE" | tr -d ' '; }
sleeps() { [[ -f "$TMPDIR_TEST/sleeps" ]] || { echo 0; return; }; wc -l < "$TMPDIR_TEST/sleeps" | tr -d ' '; }

# Build a compact snapshot JSON. Args: mergeable mstatus ci codex [codex_comments]
snap() {
  local mergeable="$1" mstatus="$2" ci="$3" codex="$4"
  local ghc="${5:-0}"
  jq -cn \
    --arg mergeable "$mergeable" --arg mstatus "$mstatus" --arg ci "$ci" \
    --arg codex "$codex" --argjson ghc "$ghc" \
    '{
      pr_number: 42,
      ci: {status: $ci, checks: []},
      reviews: {
        codex: {state: $codex, submitted_at: null, body: null, requested: false}
      },
      inline_comments: {codex: $ghc},
      review_decision: null,
      stale_lane_blocks: 0,
      unowed_lane_blocks: [],
      merge_state: {status: $mstatus, mergeable: $mergeable}
    }'
}

result_of() { echo "$1" | jq -r '.watch.result // empty'; }

# --- Test 1: ready on first poll ---------------------------------------------
test_ready_first_poll() {
  reset_mocks
  queue "$(snap MERGEABLE CLEAN success APPROVED)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "poll count" "1" "$(calls)" || return 1
  assert_eq "sleep count" "0" "$(sleeps)" || return 1
}
run "ready on first poll — no sleep" test_ready_first_poll

# --- Test 2: deferred ready ---------------------------------------------------
test_deferred_ready() {
  reset_mocks
  queue \
    "$(snap MERGEABLE CLEAN success none)" \
    "$(snap MERGEABLE CLEAN success COMMENTED)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "poll count" "2" "$(calls)" || return 1
  assert_eq "sleep count" "1" "$(sleeps)" || return 1
}
run "deferred ready polls until the policy reviewer posts" test_deferred_ready

# --- Test 3: the policy verdict is required -----------------------------------
test_policy_verdict_required() {
  reset_mocks
  # Mergeable and green, but the policy reviewer never posts — NOT ready.
  queue "$(snap MERGEABLE CLEAN success none)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code (budget)" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
}
run "no policy verdict is not ready — waits for it" test_policy_verdict_required

# --- Test 4: zero inline comments is still ready ------------------------------
test_zero_comments_ready() {
  reset_mocks
  queue "$(snap MERGEABLE CLEAN success COMMENTED 0)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "poll count" "1" "$(calls)" || return 1
}
run "zero inline comments is a complete review — ready" test_zero_comments_ready

# --- Test 5: ci none is not hosted-ready -------------------------------------
# An enrolled reviewer's own run is a check on head, so "none" beside a posted
# verdict means the checks read lags. Only the poll's no-hosted-gate decision
# ends a ci "none" watch (Test 16).
test_ci_none_not_ready() {
  reset_mocks
  queue "$(snap MERGEABLE CLEAN none APPROVED)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
}
run "ci 'none' with a posted verdict is not ready" test_ci_none_not_ready

# --- Test 6: changes_requested is terminal -----------------------------------
test_changes_requested() {
  reset_mocks
  queue "$(snap MERGEABLE BLOCKED success CHANGES_REQUESTED)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "poll count" "1" "$(calls)" || return 1
}
run "changes_requested is a terminal verdict" test_changes_requested

# --- Test 7: ci_failure is terminal ------------------------------------------
test_ci_failure() {
  reset_mocks
  queue "$(snap MERGEABLE UNSTABLE failure none)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ci_failure" "$(result_of "$out")" || return 1
}
run "ci failure is terminal (before waiting on reviews)" test_ci_failure

# --- Test 8: dirty is terminal -----------------------------------------------
test_dirty() {
  reset_mocks
  queue "$(snap CONFLICTING DIRTY none none)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "dirty" "$(result_of "$out")" || return 1
  assert_eq "poll count" "1" "$(calls)" || return 1
}
run "conflicting branch surfaces as dirty" test_dirty

# --- Test 9: pending_at_budget preserves the snapshot ------------------------
test_pending_at_budget() {
  reset_mocks
  queue "$(snap UNKNOWN BLOCKED pending none)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  # The final snapshot is preserved so the agent can see which field is stuck.
  assert_eq "snapshot preserved (codex)" "none" "$(echo "$out" | jq -r '.reviews.codex.state')" || return 1
  assert_eq "snapshot preserved (ci)" "pending" "$(echo "$out" | jq -r '.ci.status')" || return 1
}
run "pending forever exits 1 with the snapshot intact" test_pending_at_budget

# --- Test 10: arg-count validation -------------------------------------------
test_arg_validation() {
  reset_mocks
  local err rc=0
  err=$(main gamussa coding-policy 2>&1 >/dev/null) || rc=$?
  assert_eq "exit code" "2" "$rc" || return 1
  echo "$err" | grep -q "usage:" || { echo "    FAIL: missing usage line, got: ${err}" >&2; return 1; }
}
run "missing arg exits 2 with usage" test_arg_validation

# --- Test 11: env-var validation ---------------------------------------------
test_interval_zero_rejected() {
  reset_mocks
  INTERVAL_SEC=0
  local err rc=0
  err=$(main gamussa coding-policy 42 2>&1 >/dev/null) || rc=$?
  assert_eq "exit code" "2" "$rc" || return 1
  echo "$err" | grep -q "WATCH_PR_REVIEWS_INTERVAL_SEC" || { echo "    FAIL: should name INTERVAL var, got: ${err}" >&2; return 1; }
}
run "INTERVAL_SEC=0 rejected with named diagnostic" test_interval_zero_rejected

test_interval_gt_budget_rejected() {
  reset_mocks
  # shellcheck disable=SC2034  # read by the sourced watch-pr-reviews.sh; shellcheck can't trace the source boundary
  INTERVAL_SEC=10
  # shellcheck disable=SC2034  # read by the sourced watch-pr-reviews.sh; shellcheck can't trace the source boundary
  BUDGET_SEC=5
  local err rc=0
  err=$(main gamussa coding-policy 42 2>&1 >/dev/null) || rc=$?
  assert_eq "exit code" "2" "$rc" || return 1
  echo "$err" | grep -q "cannot exceed" || { echo "    FAIL: should explain interval-vs-budget, got: ${err}" >&2; return 1; }
}
run "INTERVAL_SEC > BUDGET_SEC rejected" test_interval_gt_budget_rejected

# --- Test 12: poll failure surfaces as rc 2 ----------------------------------
test_poll_failure() {
  reset_mocks
  queue "POLLFAIL"
  local err rc=0
  err=$(main gamussa coding-policy 42 2>&1 >/dev/null) || rc=$?
  assert_eq "exit code" "2" "$rc" || return 1
  echo "$err" | grep -q "poll-pr-reviews.sh failed" || { echo "    FAIL: should name poll failure, got: ${err}" >&2; return 1; }
}
run "poll-pr-reviews.sh failure exits 2" test_poll_failure

# --- Test 13: non-JSON snapshot surfaces as rc 2 -----------------------------
test_non_json() {
  reset_mocks
  queue "GARBAGE"
  local err rc=0
  err=$(main gamussa coding-policy 42 2>&1 >/dev/null) || rc=$?
  assert_eq "exit code" "2" "$rc" || return 1
  echo "$err" | grep -q "non-JSON" || { echo "    FAIL: should flag non-JSON, got: ${err}" >&2; return 1; }
}
run "non-JSON snapshot exits 2" test_non_json

# --- Test 14: cancelled checks through the real entry point ------------------
# Runs `bash watch-pr-reviews.sh` as a subprocess, so the real fetch_snapshot
# calls the real poll-pr-reviews.sh. Only `gh` is faked, at the process
# boundary: it refuses any call not pinned to github.com and answers with the
# `gh pr checks --json name,bucket,workflow` shape GitHub returns. The policy reviewer
# posted at head (beside a Copilot review no lane claims) and the branch is
# mergeable, so ci.status alone decides ready.
# Every setup step is checked: a half-built fake would let PATH fall through
# to the real `gh` and run these cases against GitHub.
FAKE_BIN="$TMPDIR_TEST/bin"
mkdir -p "$FAKE_BIN" \
  || { echo "fatal: could not create the fake gh directory ${FAKE_BIN} — check that ${TMPDIR_TEST} is writable" >&2; exit 2; }
cat > "$FAKE_BIN/gh" <<'FAKEGH' \
  || { echo "fatal: could not write the fake gh at ${FAKE_BIN}/gh — check free space and permissions under ${TMPDIR_TEST}" >&2; exit 2; }
#!/usr/bin/env bash
# Knobs: FAKE_GH_WF present (default) | absent | head-only — the Codex
# workflow file at base/head; FAKE_GH_DIRS 1 (default) | 0 — workflow files
# in .github/workflows; FAKE_GH_GATE_FAIL=1 fails the gate-evidence read;
# FAKE_GH_GATE_DEL is a jq path the gate response omits;
# FAKE_GH_MERGE_STATUS / FAKE_GH_REVIEW_DECISION shape `gh pr view`;
# FAKE_GH_CHECKS_RC / FAKE_GH_CHECKS_STDERR shape `gh pr checks`.
set -euo pipefail
head="0123456789abcdef0123456789abcdef01234567"
base="89abcdef0123456789abcdef0123456789abcdef"
args=" $* "
if [[ "$1" == api ]]; then
  [[ "$args" == *" --hostname github.com "* ]] || { echo "fake gh: unpinned api call: $*" >&2; exit 97; }
else
  [[ "$args" == *" --repo github.com/"* ]] || { echo "fake gh: unpinned call: $*" >&2; exit 97; }
fi
case "$1 ${2:-}" in
  "pr view")   echo '{"mergeStateStatus":"'"${FAKE_GH_MERGE_STATUS:-CLEAN}"'","mergeable":"MERGEABLE","headRefOid":"'"$head"'","baseRefOid":"'"$base"'","reviewDecision":"'"${FAKE_GH_REVIEW_DECISION:-}"'"}' ;;
  "pr checks")
    [[ -z "${FAKE_GH_CHECKS_STDERR:-}" ]] || echo "$FAKE_GH_CHECKS_STDERR" >&2
    [[ ! -s "$FAKE_GH_CHECKS_FILE" ]] || cat "$FAKE_GH_CHECKS_FILE"
    exit "${FAKE_GH_CHECKS_RC:-0}" ;;
  "api --hostname")
    if [[ "$args" == *" graphql "* && "$args" == *"baseWorkflow"* ]]; then
      [[ "${FAKE_GH_GATE_FAIL:-0}" != 1 ]] || { echo "gh: HTTP 502 Bad Gateway" >&2; exit 1; }
      [[ "$args" == *" base=${base} "* && "$args" == *" head=${head} "* ]] || { echo "fake gh: gate read not at the PR's exact OIDs: $*" >&2; exit 2; }
      jq -cn --arg b "$base" --arg h "$head" --arg wf "${FAKE_GH_WF:-present}" --argjson dirs "${FAKE_GH_DIRS:-1}" '
        def blob: {__typename: "Blob", oid: "ea32da0303c0125e8dfc740f9b94e41593fc48bc"};
        def dir($present):
          ((if $dirs == 1 then [{name: "tests.yml", type: "blob"}] else [] end)
           + (if $present then [{name: "review-codex.yml", type: "blob"}] else [] end)) as $e
          | if $e == [] then null else {__typename: "Tree", entries: $e} end;
        {data: {viewer: {login: "gamussa"}, repository: {
          owner: {__typename: "User", login: "gamussa"},
          pullRequest: {isCrossRepository: false, headRefOid: $h, baseRefOid: $b,
                        baseRef: {branchProtectionRule: null, rules: {totalCount: 0, nodes: []}}},
          baseCommit: {__typename: "Commit", oid: $b}, headCommit: {__typename: "Commit", oid: $h},
          baseWorkflow: (if $wf == "present" then blob else null end),
          headWorkflow: (if $wf == "absent" then null else blob end),
          baseWorkflowDir: dir($wf == "present"), headWorkflowDir: dir($wf != "absent")}}}' | jq -c "del(${FAKE_GH_GATE_DEL:-.__unset})"
    elif [[ "$args" == *" graphql "* ]]; then
      filter=""
      while [[ $# -gt 0 ]]; do [[ "$1" == --jq ]] && filter="$2"; shift; done
      echo '{"data":{"repository":{"pullRequest":{"reviewRequests":{"nodes":[]}}}}}' | jq "$filter"
    elif [[ "$args" == *"/reviews"* && -n "${FAKE_GH_REVIEWS_FILE:-}" ]]; then
      sed "s/@HEAD@/${head}/g" "$FAKE_GH_REVIEWS_FILE"
    elif [[ "$args" == *"/reviews"* ]]; then
      echo '[{"id":1,"user":{"login":"github-actions[bot]"},"state":"COMMENTED","submitted_at":"2026-10-20T10:00:00Z","body":"ok","commit_id":"'"$head"'"},{"id":2,"user":{"login":"copilot-pull-request-reviewer[bot]"},"state":"COMMENTED","submitted_at":"2026-10-20T10:01:00Z","body":"ok","commit_id":"'"$head"'"}]'
    else
      echo '[]'
    fi ;;
  *) echo "fake gh: unsupported: $*" >&2; exit 2 ;;
esac
FAKEGH
chmod +x "$FAKE_BIN/gh" \
  || { echo "fatal: could not make ${FAKE_BIN}/gh executable — check permissions under ${TMPDIR_TEST}" >&2; exit 2; }
FAKE_GH_RESOLVED=$(PATH="$FAKE_BIN:$PATH" command -v gh) \
  || { echo "fatal: no gh resolves on PATH after installing the fake at ${FAKE_BIN}/gh — inspect that file" >&2; exit 2; }
[[ "$FAKE_GH_RESOLVED" == "$FAKE_BIN/gh" ]] \
  || { echo "fatal: PATH resolves gh to ${FAKE_GH_RESOLVED}, not the fake at ${FAKE_BIN}/gh — refusing to run against the real gh" >&2; exit 2; }
WATCH_ERR_FILE="$TMPDIR_TEST/watch.err"

watch_with_checks() { # <checks-json> [watch option...]
  local checks="$1"; shift
  printf '%s' "$checks" > "$TMPDIR_TEST/checks.json" \
    || { echo "    FAIL: could not write the checks fixture to ${TMPDIR_TEST}/checks.json — check that ${TMPDIR_TEST} is writable" >&2; return 2; }
  # stderr goes to a file, not /dev/null: assert_watch_rc prints it when the
  # exit is unexpected, so a failing case shows the watcher's own diagnostic.
  FAKE_GH_CHECKS_FILE="$TMPDIR_TEST/checks.json" PATH="$FAKE_BIN:$PATH" \
    bash "$SCRIPT" "$@" gamussa coding-policy 42 2>"$WATCH_ERR_FILE"
}

# assert_eq on the exit code, plus the watcher's captured stderr on mismatch.
assert_watch_rc() {
  local expected="$1" actual="$2"
  [[ "$expected" == "$actual" ]] && return 0
  echo "    FAIL: exit code: expected '${expected}', got '${actual}'; watcher stderr:" >&2
  if [[ -r "$WATCH_ERR_FILE" && ! -s "$WATCH_ERR_FILE" ]]; then
    echo "      (empty)" >&2
  elif [[ -r "$WATCH_ERR_FILE" ]]; then
    sed 's/^/      /' "$WATCH_ERR_FILE" >&2
  else
    echo "      (no stderr captured at ${WATCH_ERR_FILE})" >&2
  fi
  return 1
}

test_e2e_unreplaced_cancel_never_ready() {
  local out rc=0
  out=$(watch_with_checks '[{"bucket":"cancel","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"review","workflow":"Tests"},{"bucket":"pass","name":"lint","workflow":"Tests"},{"bucket":"pass","name":"diagnostics","workflow":"Tests"}]') || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  assert_eq "ci" "pending" "$(echo "$out" | jq -r '.ci.status')" || return 1
}
run "e2e: an unreplaced cancelled check is never ready" test_e2e_unreplaced_cancel_never_ready

test_e2e_replaced_cancel_is_ready() {
  local out rc=0
  out=$(watch_with_checks '[{"bucket":"cancel","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"review","workflow":"Tests"},{"bucket":"pass","name":"lint","workflow":"Tests"}]') || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
}
run "e2e: a cancel replaced by a pass is ready" test_e2e_replaced_cancel_is_ready

test_e2e_replaced_by_fail_is_ci_failure() {
  local out rc=0
  out=$(watch_with_checks '[{"bucket":"cancel","name":"unit-tests","workflow":"Tests"},{"bucket":"fail","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"review","workflow":"Tests"}]') || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ci_failure" "$(result_of "$out")" || return 1
}
run "e2e: a cancel replaced by a fail is ci_failure" test_e2e_replaced_by_fail_is_ci_failure

# --- Test 15: review lanes through the real entry point (ADR 0010) ----------
# Real-shaped GitHub review objects, every one bound to head (@HEAD@ is
# substituted by the fake gh). The Codex reviewer and a Claude reviewer both
# post as github-actions[bot]; only the body marker tells them apart. The
# Copilot reviews in these fixtures belong to no lane and must change nothing
# (docs/adr/0014-retire-copilot-lane.md).
CODEX_MARK='<!-- coding-policy:codex-policy-review:v1 -->'
CLAUDE_MARK='<!-- coding-policy:claude-quality-review:v1 -->'
PASSING_CHECKS='[{"bucket":"pass","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"review","workflow":"Tests"}]'

watch_with_reviews() { # <reviews-json> [checks-json [watch option...]]
  printf '%s' "$1" > "$TMPDIR_TEST/reviews.json" \
    || { echo "    FAIL: could not write the reviews fixture under ${TMPDIR_TEST}" >&2; return 2; }
  local checks="${2-$PASSING_CHECKS}"
  shift; [[ $# -gt 0 ]] && shift
  FAKE_GH_REVIEWS_FILE="$TMPDIR_TEST/reviews.json" watch_with_checks "$checks" "$@"
}

review_json() { # <id> <login> <state> <minute> <body>
  jq -cn --argjson id "$1" --arg login "$2" --arg state "$3" --arg at "2026-10-20T10:$4:00Z" --arg body "$5" \
    '{id: $id, user: {login: $login, type: "Bot"}, state: $state, submitted_at: $at, body: $body,
      commit_id: "@HEAD@", html_url: "https://github.com/gamussa/coding-policy/pull/42#pullrequestreview-\($id)"}'
}

test_e2e_claude_comment_does_not_clear_codex_block() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' CHANGES_REQUESTED 00 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files.\n\n## Blocking findings (gate the merge)\n- `a.sh:1` — **error-handling** — m'),$(review_json 2 'copilot-pull-request-reviewer[bot]' COMMENTED 01 'Copilot reviewed 3 files'),$(review_json 3 'github-actions[bot]' COMMENTED 02 "${CLAUDE_MARK}"$'\nNo correctness issues found.')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "codex state" "CHANGES_REQUESTED" "$(echo "$out" | jq -r '.reviews.codex.state')" || return 1
  assert_eq "claude lane state" "COMMENTED" "$(echo "$out" | jq -r '.lanes["claude-quality"].state')" || return 1
  assert_eq "claude lane gating" "false" "$(echo "$out" | jq -r '.lanes["claude-quality"].gating')" || return 1
}
run "e2e: a clean Claude-lane comment never clears a Codex block" test_e2e_claude_comment_does_not_clear_codex_block

test_e2e_codex_comment_clears_its_own_block() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' CHANGES_REQUESTED 00 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files. One violation.'),$(review_json 2 'copilot-pull-request-reviewer[bot]' COMMENTED 01 'Copilot reviewed 3 files'),$(review_json 3 'github-actions[bot]' COMMENTED 02 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files. All rules pass.')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "codex state" "COMMENTED" "$(echo "$out" | jq -r '.reviews.codex.state')" || return 1
}
run "e2e: a clean Codex comment clears its own block" test_e2e_codex_comment_clears_its_own_block

test_e2e_unmarked_legacy_codex_review_still_gates() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' CHANGES_REQUESTED 00 $'Policy loaded: 30 rule files. One violation.\n\n## Blocking findings (gate the merge)'),$(review_json 2 'copilot-pull-request-reviewer[bot]' COMMENTED 01 'Copilot reviewed 3 files')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "codex lane state" "CHANGES_REQUESTED" "$(echo "$out" | jq -r '.lanes["codex-policy"].state')" || return 1
}
run "e2e: an unmarked legacy Codex review still classifies as Codex" test_e2e_unmarked_legacy_codex_review_still_gates

# Copilot claims no lane, but its CHANGES_REQUESTED still gates until
# resolved through review (rules/ci-safety.md Never Skip Tests).
test_e2e_copilot_block_gates() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' COMMENTED 00 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files. All rules pass.'),$(review_json 2 'copilot-pull-request-reviewer[bot]' CHANGES_REQUESTED 01 'Copilot found a bug')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "review keys" '["codex"]' "$(echo "$out" | jq -c '.reviews | keys')" || return 1
  assert_eq "lane keys" '["claude-quality","codex-policy"]' "$(echo "$out" | jq -c '.lanes | keys')"
}
run "e2e: a Copilot CHANGES_REQUESTED claims no lane but gates" test_e2e_copilot_block_gates

test_e2e_copilot_comment_is_ready() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' COMMENTED 00 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files. All rules pass.'),$(review_json 2 'copilot-pull-request-reviewer[bot]' COMMENTED 01 'Copilot reviewed 3 files')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")"
}
run "e2e: a Copilot COMMENTED review does not hold ready" test_e2e_copilot_comment_is_ready

# A human CHANGES_REQUESTED gates (rules/ci-safety.md Never Skip Tests), even
# with a clean policy verdict; the e2e path runs it through the real poll.
test_e2e_human_block_gates() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' COMMENTED 00 "${CODEX_MARK}"$'\nPolicy loaded: 30 rule files. All rules pass.'),$(review_json 2 'alice' CHANGES_REQUESTED 01 'please rename' | jq -c '.user.type = "User"')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "human review" '[{"login":"alice","is_bot":false,"state":"CHANGES_REQUESTED"}]' \
    "$(echo "$out" | jq -c '.other_reviews | map({login, is_bot, state})')"
}
run "e2e: a human CHANGES_REQUESTED gates" test_e2e_human_block_gates

# A lane flagged gating in the snapshot gates; the same verdict on an advisory
# lane does not. This is the switch ADR 0010's promotion flips.
lanes_snap() { # <claude-state> <claude-gating> [claude-expected]
  snap MERGEABLE CLEAN success COMMENTED | jq -c --arg s "$1" --argjson g "$2" --argjson e "${3:-false}" \
    '. + {lanes: {"codex-policy": (.reviews.codex + {gating: true, expected: true}),
                  "claude-quality": {state: $s, submitted_at: null, body: null, commit_id: null, stale: false, gating: $g, expected: $e}}}'
}

test_advisory_claude_block_does_not_gate() {
  reset_mocks
  queue "$(lanes_snap CHANGES_REQUESTED false)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")"
}
run "an advisory Claude-lane CHANGES_REQUESTED does not gate" test_advisory_claude_block_does_not_gate

# An advisory lane that never posts (a repo without the Claude reviewer) does
# not hold the watch to budget.
test_advisory_lane_absent_is_ready() {
  reset_mocks
  queue "$(lanes_snap none false)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "poll count" "1" "$(calls)"
}
run "an advisory lane with no verdict does not hold ready" test_advisory_lane_absent_is_ready

test_gating_claude_block_gates() {
  reset_mocks
  queue "$(lanes_snap CHANGES_REQUESTED true)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")"
}
run "a gating Claude-lane CHANGES_REQUESTED gates" test_gating_claude_block_gates

# Owed and blocking are separate (ADR 0065): a gating lane whose verdict is
# owed holds ready until it posts; one not owed on this PR does not.
test_gating_lane_absent_is_not_ready() {
  reset_mocks
  queue "$(lanes_snap none true true)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")"
}
run "an owed gating lane with no verdict is not ready" test_gating_lane_absent_is_not_ready

test_gating_lane_not_owed_is_ready() {
  reset_mocks
  queue "$(lanes_snap none true false)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")"
}
run "a gating lane not owed on this PR does not hold ready" test_gating_lane_not_owed_is_ready

# Missing metadata never waives a gate: a gating lane without a boolean
# `expected` reads as owed.
test_gating_lane_without_expected_is_owed() {
  reset_mocks
  queue "$(lanes_snap none true | jq -c 'del(.lanes["claude-quality"].expected)')"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")"
}
run "a gating lane without expected metadata is owed" test_gating_lane_without_expected_is_owed

# An advisory lane whose workflow ran on head owes a verdict: the watcher
# waits for it and never reaches ready without it.
test_expected_advisory_lane_absent_is_not_ready() {
  reset_mocks
  queue "$(lanes_snap none false true)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")"
}
run "an expected advisory lane with no verdict is not ready" test_expected_advisory_lane_absent_is_not_ready

test_expected_advisory_lane_posted_is_ready() {
  reset_mocks
  queue "$(lanes_snap none false true)"
  queue "$(lanes_snap COMMENTED false true)"
  local out rc=0
  out=$(main gamussa coding-policy 42 2>&1) || rc=$?
  assert_eq "exit code" "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "poll count" "2" "$(calls)"
}
run "an expected advisory lane is waited for, then ready" test_expected_advisory_lane_posted_is_ready

# --- Test 16: enrollment and the local path (ADR 0065) ----------------------
HEAD="0123456789abcdef0123456789abcdef01234567"
OTHER="fedcba9876543210fedcba9876543210fedcba98"

# A snapshot with the Codex lane's expectation set and nothing else owed.
codex_snap() { # <ci> <codex-state> <codex-expected>
  snap MERGEABLE CLEAN "$1" "$2" | jq -c --argjson e "$3" --arg head "$HEAD" \
    '. + {head_sha: $head,
          lanes: {"codex-policy": (.reviews.codex + {gating: true, expected: $e}),
                  "claude-quality": {state: "none", gating: false, expected: false}}}'
}

# The no-hosted-gate snapshot: ci none, nothing owed, the poll's decision.
local_snap() { # <eligible> <local-head|null> [mstatus]
  codex_snap none none false | jq -c --argjson el "$1" --argjson lh "$2" --arg ms "${3:-CLEAN}" \
    '.merge_state.status = $ms
     | . + {no_hosted_gate: {eligible: $el, blockers: (if $el then [] else ["workflow_files_present"] end),
                             local_checks_head: $lh, local_checks_match: ($lh != null and $lh == .head_sha)}}'
}

watch_once() { # <snapshot> [watch args before owner...]
  reset_mocks
  queue "$1"; shift
  WATCH_OUT=""; WATCH_RC=0
  WATCH_OUT=$(main "$@" gamussa coding-policy 42 2>&1) || WATCH_RC=$?
}

test_unenrolled_ci_only_is_ready() {
  watch_once "$(codex_snap success none false)"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "ready" "$(result_of "$WATCH_OUT")" || return 1
  assert_eq "poll count" "1" "$(calls)"
}
run "an unenrolled PR with passing CI is ready" test_unenrolled_ci_only_is_ready

test_enrolled_without_verdict_waits() {
  watch_once "$(codex_snap success none true)"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "an enrolled PR without its verdict waits to budget" test_enrolled_without_verdict_waits

test_unenrolled_codex_block_still_gates() {
  watch_once "$(codex_snap success CHANGES_REQUESTED false)"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$WATCH_OUT")"
}
run "a Codex block gates even when the lane is not owed" test_unenrolled_codex_block_still_gates

test_codex_lane_missing_expected_is_owed() {
  watch_once "$(codex_snap success none false | jq -c 'del(.lanes["codex-policy"].expected)')"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a Codex lane without expected metadata is owed" test_codex_lane_missing_expected_is_owed

test_codex_lane_missing_entirely_is_owed() {
  watch_once "$(codex_snap success none false | jq -c 'del(.lanes["codex-policy"])')"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a snapshot with no Codex lane owes the Codex verdict" test_codex_lane_missing_entirely_is_owed

test_local_path_without_proof() {
  watch_once "$(local_snap true null)"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "local_checks_required" "$(result_of "$WATCH_OUT")" || return 1
  assert_eq "poll count" "1" "$(calls)"
}
run "no hosted gate and no local proof: local_checks_required" test_local_path_without_proof

test_local_path_with_matching_proof() {
  watch_once "$(local_snap true "\"$HEAD\"")" --local-checks-head "$HEAD"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "ready" "$(result_of "$WATCH_OUT")" || return 1
  assert_eq "proof passed to poll" "gamussa coding-policy 42 --local-checks-head ${HEAD}" "$(cat "$TMPDIR_TEST/last_args")"
}
run "no hosted gate and proof for head: ready" test_local_path_with_matching_proof

test_local_path_with_stale_proof() {
  watch_once "$(local_snap true "\"$OTHER\"")" --local-checks-head "$OTHER"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "local_checks_required" "$(result_of "$WATCH_OUT")"
}
run "no hosted gate and proof for another SHA: local_checks_required" test_local_path_with_stale_proof

# A match flag that disagrees with the SHAs it names is not proof.
test_local_path_with_forged_match() {
  watch_once "$(local_snap true "\"$OTHER\"" | jq -c '.no_hosted_gate.local_checks_match = true')"
  assert_eq "result" "local_checks_required" "$(result_of "$WATCH_OUT")"
}
run "a match flag for another SHA is not proof" test_local_path_with_forged_match

test_local_path_ineligible_waits() {
  watch_once "$(local_snap false "\"$HEAD\"")"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "ci none without the no-hosted-gate decision waits" test_local_path_ineligible_waits

test_local_path_blocked_merge_state_waits() {
  watch_once "$(local_snap true "\"$HEAD\"" BLOCKED)"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a BLOCKED merge state never takes the local path" test_local_path_blocked_merge_state_waits

test_local_path_missing_decision_waits() {
  watch_once "$(local_snap true "\"$HEAD\"" | jq -c 'del(.no_hosted_gate)')"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a snapshot without the decision never takes the local path" test_local_path_missing_decision_waits

test_malformed_local_proof_rejected() {
  watch_once "$(local_snap true null)" --local-checks-head HEAD
  assert_eq "exit code" "2" "$WATCH_RC" || return 1
  assert_eq "poll count" "0" "$(calls)"
}
run "a malformed --local-checks-head exits 2 before polling" test_malformed_local_proof_rejected

# End to end through the real poll: the fake gh answers the gate-evidence
# read at the PR's exact OIDs.
NO_CHECKS_MSG="no checks reported on the 'fix/typo' branch"

test_e2e_unenrolled_ci_only_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent watch_with_reviews '[]') || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "codex expected" "false" "$(echo "$out" | jq -r '.lanes["codex-policy"].expected')"
}
run "e2e: an unenrolled PR with passing CI is ready" test_e2e_unenrolled_ci_only_ready

test_e2e_onboarding_pr_waits_for_verdict() {
  local out rc=0
  out=$(FAKE_GH_WF=head-only watch_with_reviews '[]') || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  assert_eq "enrolled at head" "[false,true]" "$(echo "$out" | jq -c '[.enrollment["codex-policy"].at_base, .enrollment["codex-policy"].at_head]')"
}
run "e2e: an onboarding PR waits for the Codex verdict" test_e2e_onboarding_pr_waits_for_verdict

test_e2e_stale_codex_verdict_waits() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' COMMENTED 00 "${CODEX_MARK}"$'\nAll rules pass.' | jq -c '.commit_id = "fedcba9876543210fedcba9876543210fedcba98"')]"
  out=$(watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  assert_eq "codex stale" "true" "$(echo "$out" | jq -r '.reviews.codex.stale')"
}
run "e2e: a stale Codex verdict on an enrolled PR is absent" test_e2e_stale_codex_verdict_waits

test_e2e_exit8_pending_checks_wait() {
  local out rc=0
  out=$(FAKE_GH_CHECKS_RC=8 watch_with_checks '[{"bucket":"pending","name":"unit-tests","workflow":"Tests"},{"bucket":"pass","name":"review","workflow":"Tests"}]') || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "ci" "pending" "$(echo "$out" | jq -r '.ci.status')"
}
run "e2e: gh exit 8 with pending JSON stays pending" test_e2e_exit8_pending_checks_wait

test_e2e_no_hosted_gate_requires_local_proof() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 FAKE_GH_CHECKS_RC=1 FAKE_GH_CHECKS_STDERR="$NO_CHECKS_MSG" watch_with_reviews '[]' '') || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "local_checks_required" "$(result_of "$out")" || return 1
  assert_eq "blockers" "[]" "$(echo "$out" | jq -c '.no_hosted_gate.blockers')"
}
run "e2e: no CI and no reviewer needs local proof" test_e2e_no_hosted_gate_requires_local_proof

test_e2e_no_hosted_gate_with_proof_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 FAKE_GH_CHECKS_RC=1 FAKE_GH_CHECKS_STDERR="$NO_CHECKS_MSG" \
        watch_with_reviews '[]' '' --local-checks-head "$HEAD") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")"
}
run "e2e: no CI, no reviewer, proof for head: ready" test_e2e_no_hosted_gate_with_proof_ready

test_e2e_no_hosted_gate_with_other_proof() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 FAKE_GH_CHECKS_RC=1 FAKE_GH_CHECKS_STDERR="$NO_CHECKS_MSG" \
        watch_with_reviews '[]' '' --local-checks-head "$OTHER") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "local_checks_required" "$(result_of "$out")"
}
run "e2e: no CI, no reviewer, proof for another SHA" test_e2e_no_hosted_gate_with_other_proof

test_e2e_workflow_files_never_take_local_path() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_CHECKS_RC=1 FAKE_GH_CHECKS_STDERR="$NO_CHECKS_MSG" \
        watch_with_reviews '[]' '' --local-checks-head "$HEAD") || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  assert_eq "blockers" '["workflow_files_present"]' "$(echo "$out" | jq -c '.no_hosted_gate.blockers')"
}
run "e2e: workflow files present keep a no-checks PR pending" test_e2e_workflow_files_never_take_local_path

test_e2e_discovery_failure_exits_2() {
  local out rc=0
  out=$(FAKE_GH_GATE_FAIL=1 watch_with_reviews '[]') || rc=$?
  assert_watch_rc "2" "$rc" || return 1
  assert_eq "stdout" "" "$out"
}
run "e2e: failed enrollment discovery exits 2, never ready" test_e2e_discovery_failure_exits_2

# The lead's probe: a passing check beside an omitted (not null) workflow key.
test_e2e_omitted_workflow_key_exits_2() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_GATE_DEL=.data.repository.baseWorkflow watch_with_reviews '[]') || rc=$?
  assert_watch_rc "2" "$rc" || return 1
  assert_eq "stdout" "" "$out"
}
run "e2e: an omitted workflow key beside a passing check exits 2" test_e2e_omitted_workflow_key_exits_2

test_e2e_empty_check_record_exits_2() {
  local out rc=0
  out=$(FAKE_GH_WF=absent watch_with_checks '[{}]') || rc=$?
  assert_watch_rc "2" "$rc" || return 1
  assert_eq "stdout" "" "$out"
}
run "e2e: an empty check record never reads green" test_e2e_empty_check_record_exits_2

# --- Test 17: unresolved required gates hold hosted ready (review-1 #3) ------
gate_snap() { # <mstatus> <review_decision-json> <stale-blocks>
  codex_snap success COMMENTED true | jq -c --arg ms "$1" --argjson rd "$2" --argjson sb "$3" \
    '.merge_state.status = $ms | .review_decision = $rd | .stale_lane_blocks = $sb'
}

test_blocked_merge_state_holds_ready() {
  watch_once "$(gate_snap BLOCKED null 0)"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a BLOCKED merge state holds hosted ready" test_blocked_merge_state_holds_ready

test_review_required_holds_ready() {
  watch_once "$(gate_snap CLEAN '"REVIEW_REQUIRED"' 0)"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "REVIEW_REQUIRED holds hosted ready" test_review_required_holds_ready

test_missing_review_decision_holds_ready() {
  watch_once "$(gate_snap CLEAN null 0 | jq -c 'del(.review_decision)')"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a snapshot without review_decision is not ready" test_missing_review_decision_holds_ready

test_stale_lane_block_is_dismissable() {
  watch_once "$(gate_snap BLOCKED '"CHANGES_REQUESTED"' 1)"
  assert_eq "exit code" "0" "$WATCH_RC" || return 1
  assert_eq "result" "stale_review_block" "$(result_of "$WATCH_OUT")"
}
run "a superseded lane block returns stale_review_block" test_stale_lane_block_is_dismissable

test_stale_block_with_review_required_waits() {
  watch_once "$(gate_snap BLOCKED '"REVIEW_REQUIRED"' 1)"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a stale block beside REVIEW_REQUIRED still waits" test_stale_block_with_review_required_waits

# The reviewer's probe: one passing lint check, BLOCKED and REVIEW_REQUIRED.
test_e2e_required_gates_hold_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_MERGE_STATUS=BLOCKED FAKE_GH_REVIEW_DECISION=REVIEW_REQUIRED \
        watch_with_reviews '[]' '[{"bucket":"pass","name":"lint","workflow":"Lint"}]') || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")"
}
run "e2e: BLOCKED with REVIEW_REQUIRED and passing lint is not ready" test_e2e_required_gates_hold_ready

test_e2e_superseded_codex_block() {
  local reviews out rc=0
  reviews="[$(review_json 1 'github-actions[bot]' CHANGES_REQUESTED 00 "${CODEX_MARK}"$'\nOne violation.'),$(review_json 2 'github-actions[bot]' COMMENTED 01 "${CODEX_MARK}"$'\nAll rules pass.')]"
  out=$(FAKE_GH_MERGE_STATUS=BLOCKED FAKE_GH_REVIEW_DECISION=CHANGES_REQUESTED watch_with_reviews "$reviews") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "stale_review_block" "$(result_of "$out")" || return 1
  assert_eq "stale blocks" "1" "$(echo "$out" | jq -r '.stale_lane_blocks')"
}
run "e2e: a superseded Codex block returns stale_review_block" test_e2e_superseded_codex_block

# --- Test 18: an unresolved block on a lane no longer owed (test-1) ---------
# The workflow was added, Codex requested changes, then a push removed the
# workflow again: neither base nor head enrolls the lane, and head binding
# reads the older block as "none". It must still block.
old_review() { # <id> <state> <minute> <body>
  review_json "$1" 'github-actions[bot]' "$2" "$3" "$4" | jq -c --arg old "$OTHER" '.commit_id = $old'
}

test_e2e_no_checks_superseded_block() {
  local reviews out rc=0
  reviews="[$(old_review 1 CHANGES_REQUESTED 00 "$CODEX_MARK Fix"),$(review_json 2 'github-actions[bot]' COMMENTED 01 "$CODEX_MARK Clear")]"
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 FAKE_GH_MERGE_STATUS=BLOCKED FAKE_GH_REVIEW_DECISION=CHANGES_REQUESTED \
        watch_with_reviews "$reviews" '[]') || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "stale_review_block" "$(result_of "$out")" || return 1
  assert_eq "eligible" "false" "$(jq -r '.no_hosted_gate.eligible' <<<"$out")"
}
run "e2e: no checks, only a superseded bot block: dismiss and watch again" test_e2e_no_checks_superseded_block

test_e2e_no_checks_other_blocker() {
  local reviews out rc=0
  reviews="[$(old_review 1 CHANGES_REQUESTED 00 "$CODEX_MARK Fix"),$(review_json 2 'github-actions[bot]' COMMENTED 01 "$CODEX_MARK Clear")]"
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=1 FAKE_GH_MERGE_STATUS=BLOCKED \
        watch_with_reviews "$reviews" '[]' --local-checks-head "$HEAD") || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")"
}
run "e2e: no checks, another workflow still prevents local recovery" test_e2e_no_checks_other_blocker

test_e2e_unowed_block_not_hosted_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 watch_with_reviews "[$(old_review 1 CHANGES_REQUESTED 00 "${CODEX_MARK} Fix")]") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "unowed" '["codex-policy"]' "$(echo "$out" | jq -c '.unowed_lane_blocks')"
}
run "e2e: an unowed lane's unresolved block is never hosted-ready" test_e2e_unowed_block_not_hosted_ready

test_e2e_unowed_block_not_local_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 FAKE_GH_CHECKS_RC=1 FAKE_GH_CHECKS_STDERR="$NO_CHECKS_MSG" \
        watch_with_reviews "[$(old_review 1 CHANGES_REQUESTED 00 "${CODEX_MARK} Fix")]" '' --local-checks-head "$HEAD") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "eligible" '[false,["changes_requested"]]' "$(echo "$out" | jq -c '[.no_hosted_gate.eligible, .no_hosted_gate.blockers]')"
}
run "e2e: an unowed lane's unresolved block is never local-ready" test_e2e_unowed_block_not_local_ready

test_e2e_later_pending_keeps_unowed_block() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 watch_with_reviews \
        "[$(old_review 1 CHANGES_REQUESTED 00 "${CODEX_MARK} Fix"),$(review_json 2 'github-actions[bot]' PENDING 01 "${CODEX_MARK} draft")]") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")"
}
run "e2e: a later PENDING review does not hide an unowed block" test_e2e_later_pending_keeps_unowed_block

# A dismissal is not an all-clear: a separate later DISMISSED review leaves
# the earlier live CHANGES_REQUESTED gating.
test_e2e_later_dismissed_review_keeps_unowed_block() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 watch_with_reviews \
        "[$(old_review 1 CHANGES_REQUESTED 00 "${CODEX_MARK} Fix"),$(old_review 2 DISMISSED 01 "${CODEX_MARK} All rules pass.")]") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "changes_requested" "$(result_of "$out")" || return 1
  assert_eq "unowed" '["codex-policy"]' "$(echo "$out" | jq -c '.unowed_lane_blocks')"
}
run "e2e: a later separate DISMISSED review does not hide an unowed block" test_e2e_later_dismissed_review_keeps_unowed_block

# The original request itself dismissed: no block remains.
test_e2e_dismissed_request_clears_unowed_block() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 watch_with_reviews "[$(old_review 1 DISMISSED 00 "${CODEX_MARK} Fix")]") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "unowed" '[]' "$(echo "$out" | jq -c '.unowed_lane_blocks')"
}
run "e2e: a dismissed original request leaves no unowed block" test_e2e_dismissed_request_clears_unowed_block

test_e2e_stale_positive_unenrolled_ready() {
  local out rc=0
  out=$(FAKE_GH_WF=absent FAKE_GH_DIRS=0 watch_with_reviews "[$(old_review 1 COMMENTED 00 "${CODEX_MARK} All rules pass.")]") || rc=$?
  assert_watch_rc "0" "$rc" || return 1
  assert_eq "result" "ready" "$(result_of "$out")" || return 1
  assert_eq "unowed" '[]' "$(echo "$out" | jq -c '.unowed_lane_blocks')"
}
run "e2e: a stale positive review leaves an unenrolled PR free" test_e2e_stale_positive_unenrolled_ready

test_e2e_owed_stale_block_still_waits() {
  local out rc=0
  out=$(watch_with_reviews "[$(old_review 1 CHANGES_REQUESTED 00 "${CODEX_MARK} Fix")]") || rc=$?
  assert_watch_rc "1" "$rc" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$out")" || return 1
  assert_eq "unowed" '[]' "$(echo "$out" | jq -c '.unowed_lane_blocks')"
}
run "e2e: an owed lane's stale block still waits for a fresh verdict" test_e2e_owed_stale_block_still_waits

test_missing_unowed_list_holds_ready() {
  watch_once "$(codex_snap success none false | jq -c 'del(.unowed_lane_blocks)')"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a snapshot without unowed_lane_blocks is not ready" test_missing_unowed_list_holds_ready

test_missing_unowed_list_holds_local_ready() {
  watch_once "$(local_snap true "\"$HEAD\"" | jq -c 'del(.unowed_lane_blocks)')" --local-checks-head "$HEAD"
  assert_eq "exit code" "1" "$WATCH_RC" || return 1
  assert_eq "result" "pending_at_budget" "$(result_of "$WATCH_OUT")"
}
run "a snapshot without unowed_lane_blocks never takes the local path" test_missing_unowed_list_holds_local_ready

echo
echo "results: ${PASS_COUNT} pass, ${FAIL_COUNT} fail"
echo "test-summary: passed=${PASS_COUNT} failed=${FAIL_COUNT} token=${SUMMARY_TOKEN}"
exit "$FAIL_COUNT"
