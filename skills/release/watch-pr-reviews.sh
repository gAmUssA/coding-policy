#!/usr/bin/env bash
# Block until a PR reaches a merge-gate-relevant terminal state, polling
# poll-pr-reviews.sh at a script-owned interval up to a script-owned budget.
#
# poll-pr-reviews.sh is a single non-blocking snapshot; the loop that wraps
# it — how often to poll, how long to wait, what state ends it — used to be
# hand-rolled per agent, which is how invented wall-clock timeouts (and
# fabricated "N minutes in the policy" citations) crept in. This script owns
# that loop so the cadence and give-up budget are one tuned constant, not an
# agent choice, and it watches EXACTLY the fields the Step 7 merge gate reads:
# each lane's LATEST review state (resolved by review lane inside
# poll-pr-reviews.sh), CI status, merge state, and the poll's enrollment and
# no-hosted-gate decisions. It never rediscovers enrollment itself.
#
# Owed versus blocking (docs/adr/0067-codex-lane-owed-where-enrolled.md): a
# lane's verdict is OWED when `lanes.<lane>.expected` is true, and the watcher
# waits for every owed lane. A lane BLOCKS when it is `gating` (or is the
# codex-policy lane) and its verdict is CHANGES_REQUESTED, owed or not. A
# gating lane whose `expected` is missing or not a boolean, and a snapshot
# with no codex-policy lane, read as owed: missing metadata never waives a
# gate. A reviewer outside every lane lands in `other_reviews`: its
# CHANGES_REQUESTED, human or bot (Copilot), gates until resolved through
# review. It does NOT wait for inline comments to appear (a verdict with zero
# inline comments is a complete review) and does NOT key off any hand-picked
# run/comment/check id.
#
# Usage: watch-pr-reviews.sh [--rex-review claude|grok] [--local-checks-head <sha>] <owner> <repo> <pr-number>
#   --local-checks-head  passed through to poll-pr-reviews.sh: the SHA on which
#                        the caller ran the repository's relevant checks green
#                        from a clean checkout (see skills/release/SKILL.md)
# Out:   the full poll-pr-reviews.sh snapshot with an added top-level object:
#          "watch": {"result": "<result>", "attempts": N, "elapsed_seconds": N}
#        emitted on stdout when a terminal state is reached (rc 0 or 1).
# Exit / result matrix (branch on .watch.result):
#   rc 0, result "ready"             — either path below, and no blocking
#                                      verdict:
#                                      hosted: MERGEABLE, merge state CLEAN,
#                                      HAS_HOOKS or UNSTABLE, review_decision
#                                      null or APPROVED, ci "success", and
#                                      every owed lane posted on head (so its
#                                      body can be read);
#                                      local: ci "none", no lane owed,
#                                      `no_hosted_gate.eligible` true, merge
#                                      state CLEAN/MERGEABLE, and
#                                      `no_hosted_gate.local_checks_match`
#                                      true for the current head_sha.
#                                      An advisory lane may be
#                                      CHANGES_REQUESTED, or absent when not
#                                      owed. An owed lane that never posts
#                                      ends in pending_at_budget, never ready.
#   rc 0, result "stale_review_block" — hosted checks passed or the local
#                                      path has no other blocker. The PR is
#                                      BLOCKED or review_decision is
#                                      CHANGES_REQUESTED while
#                                      `stale_lane_blocks` > 0: run
#                                      dismiss-stale-reviews.sh, then re-run
#                                      this watch before merging.
#   rc 0, result "local_checks_required" — the local path holds except for
#                                      matching local proof: run the relevant
#                                      checks on a clean checkout of head_sha
#                                      and re-run with --local-checks-head.
#   rc 0, result "changes_requested" — the policy reviewer's latest verdict
#                                      (or that of any lane the snapshot marks
#                                      `gating: true`, or any reviewer in
#                                      `other_reviews`, or a lane listed in
#                                      `unowed_lane_blocks`) is
#                                      CHANGES_REQUESTED (a blocking finding is
#                                      present — advisory-only reviews post
#                                      COMMENT, see rules/review-severity.md).
#                                      An advisory lane never produces this
#                                      result. Address and re-push.
#   rc 0, result "ci_failure"        — a check failed. Fix and re-push.
#   rc 0, result "local_review_required" — enrolled, needs --rex-review.
#   rc 0, result "dirty"             — branch conflicts with the base; GitHub
#                                      skipped the pull_request: workflows.
#                                      Rebase, resolve, force-push, re-run.
#   rc 1, result "pending_at_budget" — a signal never arrived within the
#                                      budget (an owed reviewer that never
#                                      posted, CI stuck pending, a required
#                                      gate still unresolved (merge state
#                                      BLOCKED, REVIEW_REQUIRED), ci "none"
#                                      with no eligible local path). Inspect
#                                      which field is still none/pending, and
#                                      `no_hosted_gate.blockers`.
#   rc 2 — argument/env validation error, missing jq, or a poll-pr-reviews.sh
#          failure (including failed enrollment discovery); stderr-only
#          diagnostic, stdout empty. The watch is idempotent — it re-derives
#          state from scratch — so re-run to resume.
#
# The interval and budget are the constants below (override via the matching
# env vars, used by the test harness to keep runs fast) — never by wrapping
# this call in `timeout`. rules/ci-safety.md "Always Watch CI" names the
# contract and points here rather than restating these.

set -euo pipefail

INTERVAL_SEC="${WATCH_PR_REVIEWS_INTERVAL_SEC:-15}"
BUDGET_SEC="${WATCH_PR_REVIEWS_BUDGET_SEC:-900}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
POLL_CMD="${WATCH_PR_REVIEWS_POLL_CMD:-${SCRIPT_DIR}/poll-pr-reviews.sh}"

if ! command -v jq >/dev/null 2>&1; then
  echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2
  exit 2
fi

validate_positive_int() {
  local name="$1" value="$2"
  if ! [[ "$value" =~ ^[1-9][0-9]*$ ]]; then
    echo "error: ${name} must be a positive integer, got: '${value}'" >&2
    exit 2
  fi
}

# Overridable in tests so the loop can be driven off queued snapshots
# without a live gh. In production this shells out to poll-pr-reviews.sh
# (invoked via `bash <path>` — tessl packaging strips the exec bit).
fetch_snapshot() {
  local owner="$1" repo="$2" pr="$3"; shift 3
  bash "$POLL_CMD" "$@" "$owner" "$repo" "$pr"
}

emit_and_exit() {
  local result="$1" attempts="$2" elapsed="$3" snapshot="$4" rc="$5"
  printf '%s' "$snapshot" | jq \
    --arg result "$result" \
    --argjson attempts "$attempts" \
    --argjson elapsed "$elapsed" \
    '. + {watch: {result: $result, attempts: $attempts, elapsed_seconds: $elapsed}}'
  exit "$rc"
}

# Lanes whose verdict is owed but absent; see "Owed versus blocking" above.
# shellcheck disable=SC2016 # jq program, not shell expansions
OWED_ABSENT_JQ='
  (.lanes // {}) as $lanes
  | ($lanes + (if $lanes["codex-policy"] == null
               then {"codex-policy": ((.reviews.codex // {state: "none"}) + {gating: true})} else {} end))
  | [to_entries[] | .value
     | select(.state == "none" or .state == null)
     | select(.expected == true or (.gating == true and (.expected | type) != "boolean"))]
  | length > 0'

main() {
  local local_checks_head="" rex_agent="" rex_result="" base head
  local -a positional=()
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --rex-review)
        [[ "${2:-}" =~ ^(claude|grok)$ ]] || { echo "error: use --rex-review claude or --rex-review grok" >&2; exit 2; }
        rex_agent="$2"; shift 2 ;;
      --local-checks-head)
        [[ $# -ge 2 ]] || { echo "usage: $0 [--rex-review claude|grok] [--local-checks-head <sha>] <owner> <repo> <pr-number>" >&2; exit 2; }
        local_checks_head="$2"; shift 2 ;;
      *) positional+=("$1"); shift ;;
    esac
  done
  if [[ ${#positional[@]} -ne 3 ]]; then
    echo "usage: $0 [--rex-review claude|grok] [--local-checks-head <sha>] <owner> <repo> <pr-number>" >&2
    exit 2
  fi
  if [[ -n "$local_checks_head" && ! "$local_checks_head" =~ ^[0-9a-f]{40}([0-9a-f]{24})?$ ]]; then
    echo "error: --local-checks-head must be a full lowercase commit SHA (40 or 64 hex); got '${local_checks_head}' — pass 'git rev-parse HEAD' from the clean checkout the checks ran on" >&2
    exit 2
  fi
  validate_positive_int "WATCH_PR_REVIEWS_INTERVAL_SEC" "$INTERVAL_SEC"
  validate_positive_int "WATCH_PR_REVIEWS_BUDGET_SEC" "$BUDGET_SEC"
  if (( INTERVAL_SEC > BUDGET_SEC )); then
    echo "error: WATCH_PR_REVIEWS_INTERVAL_SEC (${INTERVAL_SEC}) cannot exceed WATCH_PR_REVIEWS_BUDGET_SEC (${BUDGET_SEC})" >&2
    exit 2
  fi

  local owner="${positional[0]}" repo="${positional[1]}" pr="${positional[2]}"
  local -a poll_opts=()
  if [[ -n "$local_checks_head" ]]; then
    poll_opts=(--local-checks-head "$local_checks_head")
  fi
  local elapsed=0 attempts=0 snapshot=""

  # Loop bound is `<= BUDGET_SEC` (not strictly less) so a signal that lands
  # exactly at the budget boundary is still caught by the final poll.
  while (( elapsed <= BUDGET_SEC )); do
    attempts=$(( attempts + 1 ))

    snapshot=$(fetch_snapshot "$owner" "$repo" "$pr" ${poll_opts[@]+"${poll_opts[@]}"}) \
      || { echo "error: poll-pr-reviews.sh failed for ${owner}/${repo}#${pr} (attempt ${attempts}) — run 'bash ${POLL_CMD} ${local_checks_head:+--local-checks-head ${local_checks_head} }${owner} ${repo} ${pr}' directly to see the underlying gh/jq error; the watch is idempotent, re-run once resolved" >&2; exit 2; }

    if ! printf '%s' "$snapshot" | jq -e . >/dev/null 2>&1; then
      echo "error: poll-pr-reviews.sh returned non-JSON for ${owner}/${repo}#${pr} (attempt ${attempts}): ${snapshot}" >&2
      exit 2
    fi

    local mergeable mstatus ci codex gating_cr owed_absent unlaned_cr local_path local_match
    local gates_clear stale_dismissable unowed_cr blocks_known
    mergeable=$(printf '%s' "$snapshot" | jq -r '.merge_state.mergeable')
    mstatus=$(printf '%s'   "$snapshot" | jq -r '.merge_state.status')
    ci=$(printf '%s'        "$snapshot" | jq -r '.ci.status')
    codex=$(printf '%s'     "$snapshot" | jq -r '.reviews.codex.state')
    # Per-lane gating (review-lanes.sh): any lane flagged gating that is
    # CHANGES_REQUESTED blocks. Advisory lanes never gate.
    gating_cr=$(printf '%s'     "$snapshot" | jq -r '[(.lanes // {})[] | select(.gating == true and .state == "CHANGES_REQUESTED")] | length > 0')
    owed_absent=$(printf '%s' "$snapshot" | jq -r "$OWED_ABSENT_JQ")
    # A CHANGES_REQUESTED outside every lane, human or bot, gates until
    # resolved through review (rules/ci-safety.md Never Skip Tests), on any
    # commit: GitHub keeps it active across pushes.
    unlaned_cr=$(printf '%s'    "$snapshot" | jq -r '[(.other_reviews // [])[] | select(.state == "CHANGES_REQUESTED")] | length > 0')
    # A gating lane no longer owed keeps an unresolved CHANGES_REQUESTED from
    # an older commit; a snapshot without the list never reaches ready.
    unowed_cr=$(printf '%s' "$snapshot" | jq -r '(.unowed_lane_blocks | type) == "array" and (.unowed_lane_blocks | length) > 0')
    blocks_known=$(printf '%s' "$snapshot" | jq -r '(.unowed_lane_blocks | type) == "array"')
    gates_clear=$(printf '%s' "$snapshot" | jq -r '(.unowed_lane_blocks | type) == "array"
      and (.merge_state.status | IN("CLEAN", "HAS_HOOKS", "UNSTABLE"))
      and has("review_decision") and (.review_decision == null or .review_decision == "APPROVED")')
    stale_dismissable=$(printf '%s' "$snapshot" | jq -r '(.stale_lane_blocks | type) == "number" and .stale_lane_blocks > 0
      and has("review_decision") and .review_decision != "REVIEW_REQUIRED"
      and (.merge_state.status == "BLOCKED" or .review_decision == "CHANGES_REQUESTED")
      and (.ci.status == "success" or (.ci.status == "none" and
        (.no_hosted_gate.blockers | type == "array" and length > 0
         and all(.[]; IN("merge_state:BLOCKED", "review_decision:CHANGES_REQUESTED")))))')
    # The poll's no-hosted-gate decision, strict booleans only: a snapshot
    # without it never takes the local path.
    local_path=$(printf '%s' "$snapshot" | jq -r '.no_hosted_gate.eligible == true')
    local_match=$(printf '%s' "$snapshot" | jq -r '.no_hosted_gate.local_checks_match == true
      and .no_hosted_gate.local_checks_head == .head_sha and (.head_sha | type) == "string"')

    # Order matters: a conflicting branch or a failed check or a blocking
    # CHANGES_REQUESTED verdict is terminal-for-this-round — the agent must
    # go act (rebase / fix / address) before any further waiting helps.
    if [[ "$mergeable" == "CONFLICTING" || "$mstatus" == "DIRTY" ]]; then
      emit_and_exit "dirty" "$attempts" "$elapsed" "$snapshot" 0
    fi
    if [[ "$ci" == "failure" ]]; then
      emit_and_exit "ci_failure" "$attempts" "$elapsed" "$snapshot" 0
    fi
    # The policy reviewer's CHANGES_REQUESTED means a blocking finding is
    # present (post-review.sh derives the event from per-finding severity;
    # advisory-only reviews post COMMENT), whether or not its lane is owed.
    # An advisory lane's verdict never produces this result; the agent still
    # reads its body per rules/reviewer-feedback-reading.md.
    if [[ "$codex" == "CHANGES_REQUESTED" || "$gating_cr" == "true" || "$unlaned_cr" == "true" \
          || "$unowed_cr" == "true" ]]; then
      emit_and_exit "changes_requested" "$attempts" "$elapsed" "$snapshot" 0
    fi

    # A superseded bot request can keep either path blocked. With no checks,
    # require an explicit blocker list containing only that review's effects.
    # Dismissal always leads back through the watch, including local proof.
    if [[ "$stale_dismissable" == "true" && "$blocks_known" == "true" \
          && "$mergeable" == "MERGEABLE" && "$owed_absent" == "false" ]]; then
      emit_and_exit "stale_review_block" "$attempts" "$elapsed" "$snapshot" 0
    fi

    # Review once per watch. Re-read GitHub before trusting the result on either path.
    if [[ -n "$rex_result" ]]; then
      snapshot=$(jq -e --argjson review "$rex_result" '
        select(.enrollment["rex-policy"].eligible == true and .head_sha == $review.head and .base_sha == $review.base)
        | .local_review = $review' <<<"$snapshot") || {
        echo "error: review target changed. Check the PR and restart the watch." >&2
        exit 2
      }
    elif jq -e '.enrollment["rex-policy"].enrolled == true' <<<"$snapshot" >/dev/null; then
      if ! jq -e '.enrollment["rex-policy"].eligible == true' <<<"$snapshot" >/dev/null; then
        echo "error: Rex review requires an owned same-repository PR. Verify owner and head." >&2
        exit 2
      fi
      if [[ -z "$rex_agent" ]]; then
        emit_and_exit "local_review_required" "$attempts" "$elapsed" "$snapshot" 0
      fi
      base=$(jq -r '.base_sha' <<<"$snapshot")
      head=$(jq -r '.head_sha' <<<"$snapshot")
      rex_result=$(uv run --no-project --no-python-downloads --python '>=3.11' python -I \
        "$SCRIPT_DIR/rex-review.py" "$rex_agent" "$owner" "$repo" "$pr" "$base" "$head") || exit 2
      if ! jq -e --arg head "$head" --arg base "$base" --arg agent "$rex_agent" \
          --arg slug "$owner/$repo" --arg pr "$pr" '
          .head == $head and .base == $base and .agent == $agent and .repo == $slug and .pr == $pr
          and (.verdict | IN("PASS","BLOCK")) and (.summary | strings | length > 0)' <<<"$rex_result" >/dev/null; then
        echo "error: unverified Rex verdict. Check the installed release skill." >&2
        exit 2
      fi
      if [[ $(jq -r '.verdict' <<<"$rex_result") == BLOCK ]]; then
        snapshot=$(jq --argjson review "$rex_result" '.local_review = $review' <<<"$snapshot")
        emit_and_exit "changes_requested" "$attempts" "$elapsed" "$snapshot" 0
      fi
      continue
    fi

    # Hosted ready: mergeable, CI green, every owed lane has posted a verdict
    # (state left "none") so each body can be read, and GitHub reports no
    # unresolved required gate. A required check that has not registered is
    # absent from ci.checks, so only the merge state and review decision show
    # it; a missing review_decision reads as unresolved.
    if [[ "$mergeable" == "MERGEABLE" && "$ci" == "success" && "$owed_absent" == "false" ]]; then
      if [[ "$gates_clear" == "true" ]]; then
        emit_and_exit "ready" "$attempts" "$elapsed" "$snapshot" 0
      fi
    fi

    # Local path: no hosted check, no owed lane, and the poll proved no
    # required gate. Ready only on local proof bound to this head.
    if [[ "$local_path" == "true" && "$ci" == "none" && "$owed_absent" == "false" && "$blocks_known" == "true" \
          && "$mergeable" == "MERGEABLE" && "$mstatus" == "CLEAN" ]]; then
      if [[ "$local_match" == "true" ]]; then
        emit_and_exit "ready" "$attempts" "$elapsed" "$snapshot" 0
      fi
      emit_and_exit "local_checks_required" "$attempts" "$elapsed" "$snapshot" 0
    fi

    # Still pending (UNKNOWN mergeability, CI pending or not yet registered,
    # or an owed reviewer yet to post). Skip the trailing sleep on the
    # boundary iteration; otherwise cap the sleep at remaining budget so
    # total sleep tracks BUDGET_SEC.
    (( elapsed == BUDGET_SEC )) && break
    local remaining=$(( BUDGET_SEC - elapsed ))
    local sleep_for=$INTERVAL_SEC
    (( sleep_for > remaining )) && sleep_for=$remaining
    sleep "$sleep_for"
    elapsed=$(( elapsed + sleep_for ))
  done

  emit_and_exit "pending_at_budget" "$attempts" "$elapsed" "$snapshot" 1
}

[[ "${BASH_SOURCE[0]}" == "${0}" ]] && main "$@"
