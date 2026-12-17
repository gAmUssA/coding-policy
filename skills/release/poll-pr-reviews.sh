#!/usr/bin/env bash
# Snapshot CI status, bot review states + bodies, and inline comment counts for a PR.
# Non-blocking — call repeatedly to observe transitions.
#
# Usage: poll-pr-reviews.sh [--local-checks-head <sha>] <owner> <repo> <pr-number>
#   --local-checks-head  the commit SHA (40 or 64 lowercase hex) on which the
#                        caller ran the repository's relevant checks green from
#                        a clean checkout; data only, never a command
# Out:   one JSON object on stdout with the schema below.
# Exit:  0 on successful query; 2 on a usage error; non-zero with stderr
#        diagnostic on any failed or ambiguous query (fail closed)
#
# `reviews.*.body` carries the full review body text — a review's state classifies
# whether it gates the merge, not whether its body must be read. A COMMENTED review
# with zero inline comments still carries a body (see rules/reviewer-feedback-reading.md).
#
# Schema:
#   {
#     "pr_number": N,
#     "head_sha": "<PR head commit SHA>",
#     "base_sha": "<PR base commit SHA>",
#     "review_decision": "APPROVED|REVIEW_REQUIRED|CHANGES_REQUESTED|null",
#     "ci":   {"status": "pending|success|failure|none", "checks": [...],
#              "reported": bool},  // false: gh said no check is reported on head
#     "reviews": {
#       "codex":   {"state": "APPROVED|CHANGES_REQUESTED|COMMENTED|none",
#                   "submitted_at": "ISO-8601|null", "body": "text|null",
#                   "commit_id": "<SHA the review is bound to>|null",
#                   "stale": bool, "requested": bool}
#     },
#     "lanes": {   // every review lane (skills/release/review-lanes.sh)
#       "codex-policy":   {<same fields as reviews.codex>, "gating": bool, "expected": bool},
#       "claude-quality": {state, submitted_at, body, commit_id, stale, "gating": bool,
#                          "expected": bool}
#     },
#     "enrollment": {
#       "codex-policy": {"workflow_path": "...", "at_base": bool, "at_head": bool,
#                        "check_on_head": bool, "enrolled": bool}
#     },
#     "no_hosted_gate": {"eligible": bool, "blockers": ["..."],
#                        "local_checks_head": "<SHA>|null", "local_checks_match": bool},
#     "unowed_lane_blocks": ["<lane>"],  // gating lanes not expected on this
#                              // PR whose latest verdict, on any commit, is an
#                              // unresolved CHANGES_REQUESTED
#     "stale_lane_blocks": N,  // lane CHANGES_REQUESTED reviews a later same-lane
#                              // all-clear superseded; dismiss-stale-reviews.sh
#                              // dismisses them (review-lanes.sh stale_lane_blocks)
#     "other_reviews": [   // active verdict per login no lane claims, oldest first
#       {"login": "...", "is_bot": bool,
#        "state": "APPROVED|CHANGES_REQUESTED|COMMENTED|none",
#        "submitted_at": "ISO-8601", "body": "text|null",
#        "commit_id": "<SHA>|null", "stale": bool,
#        "reviews": [{state, submitted_at, body, commit_id}]}  // every review, oldest first
#     ],
#     "inline_comments": {"codex": N, "other": N},
#     "merge_state": {"status": "CLEAN|DIRTY|BLOCKED|BEHIND|UNSTABLE|...",
#                     "mergeable": "MERGEABLE|CONFLICTING|UNKNOWN"}
#   }
#
# Each verdict is read per review LANE (login plus body marker, see
# review-lanes.sh), never per login: `reviews.codex` is the codex-policy lane
# only, so a Claude-lane review posted under the same login never becomes the
# Codex verdict. `lanes.*.gating` says which lanes gate the merge. A review
# no lane claims (a human, or Copilot where a consumer repo still enables it)
# is reported under `other_reviews` so its body is still read
# (rules/reviewer-feedback-reading.md); no lane gate reads it
# (docs/adr/0067-codex-lane-owed-where-enrolled.md). An `other_reviews` entry is NOT
# collapsed against head: GitHub keeps a human CHANGES_REQUESTED active
# across pushes until that login APPROVES or it is dismissed, and a later
# COMMENTED review (a thread reply is one) never clears it. `state` is that
# active verdict: the login's newest APPROVED / CHANGES_REQUESTED / DISMISSED
# review decides it (DISMISSED reads "none"), else COMMENTED when the login
# only commented. `body`, `submitted_at` and `commit_id` come from the review
# that decided it; `stale` only says that review predates head. `reviews`
# lists every review that login posted, oldest first, with raw GitHub states,
# so each body can still be read (rules/reviewer-feedback-reading.md).
#
# A lane is `expected` when its verdict is owed on this head. The codex-policy
# lane is expected when it is enrolled: its `workflow_path` file exists at the
# PR's base commit or its head commit, or a check from its `workflow` is pass,
# fail or pending on head. Base OR head keeps an onboarding PR (file only at
# head) and a deletion PR (file only at base) enrolled. Absence needs both
# commits resolved at their exact OIDs and both lookups present and null; any
# failed, malformed or ambiguous lookup, an omitted key included, exits
# non-zero, never "unenrolled". PR identity is read before the checks; the
# gate read after them must report the same head and base OIDs. A lane
# with only a `workflow` is expected when its check is pass, fail or pending
# on head. Expectation never waives gating: a gating lane's CHANGES_REQUESTED
# blocks the watcher whether or not the lane is expected.
#
# `ci` reads `gh pr checks --json`: exit 0 or 8 with one JSON array of
# well-formed check records (CHECK_RECORDS_JQ) is a result, and exit 8 (pending) never reads success or none; exit 1 with
# empty stdout and the exact "no checks reported on the '<branch>' branch"
# message as one whole stderr line reads an empty, unreported list. Anything else exits non-zero. An empty list proves
# only that no hosted check has appeared, never that no gate exists.
#
# `no_hosted_gate.eligible` is true only when every blocker below is absent;
# `blockers` names each one present:
#   hosted_checks_present   gh listed a check on head, or exited 8 (pending)
#   workflow_files_present  a .yml/.yaml file sits in .github/workflows at
#                           base or head, so hosted CI may still register
#   reviewer_enrolled       a review lane is expected
#   not_owner               the viewer neither owns the repository's user
#                           namespace nor administers its organization
#   cross_repository        the PR head lives in another repository
#   protection:<field>      the base branch protection rule requires status
#                           checks, approving or code-owner reviews, or deployments
#   ruleset:<TYPE>          a ruleset rule on the base branch outside
#                           NON_GATING_RULE_TYPES; `ruleset:truncated` when the
#                           rule list is incomplete
#   review_decision:<X>     reviewDecision is neither null nor APPROVED
#   review_requested        a review request is still pending
#   changes_requested       any lane or other review is CHANGES_REQUESTED,
#                           or `unowed_lane_blocks` is non-empty
#   merge_state:<X>         mergeStateStatus is not CLEAN
#   mergeable:<X>           mergeable is not MERGEABLE
# `local_checks_head` echoes --local-checks-head; `local_checks_match` is true
# only when it equals head_sha. Poll runs no command the caller supplies.
#
# `inline_comments.other` counts top-level inline comments from every author
# outside CODEX_COMMENT_LOGINS, each of which needs a reply before merge.
#
# A review's `.state` is resolved AGAINST `head_sha`: a review whose
# `commit_id` is not the current head has not reviewed the current code, so
# its `.state` collapses to "none" (absent, not clean) and `.stale` is true —
# the rule in rules/review-severity.md / rules/ship-on-green.md that a verdict
# approves only the commit it reviewed. The pre-resolution verdict stays
# visible in `submitted_at` / `body` / `commit_id` so a reader can tell "never
# reviewed" (state none, stale false) from "reviewed an older commit" (state
# none, stale true). Binding both symptoms to head fixes them together: a
# stale CHANGES_REQUESTED no longer false-reds a fix no reviewer has seen, and
# a stale COMMENTED/APPROVED no longer false-readies unreviewed code (#186).
#
# `requested` reports exactly one fact: a review request for that login is still
# pending on the PR (#369). It is NOT a "has this review been triggered" flag.
# A delivered review clears its own request, so `requested` is false once
# `state` is set. The policy reviewer is PUSH-triggered — review-codex.yml runs
# on the push, never on a request — so its `requested` is false on every PR
# unless someone requests it by hand, and an in-flight policy review reads
# `state: "none", requested: false`. Resolve a reviewer's arrival by how it is
# triggered (rules/ci-safety.md Always Watch CI), never by this field alone.
#
# `merge_state.status == "DIRTY"` / `mergeable == "CONFLICTING"` means GitHub
# couldn't create `refs/pull/N/merge` and silently skipped `pull_request:`
# workflows — agent should surface a rebase recommendation rather than keep
# polling `ci.status: none`.

set -euo pipefail

# Bot logins, by surface. A reviewer does not necessarily author its reviews
# and its inline comments under the same login, so each surface keeps its own
# login set:
#
#   surface          Policy reviewer
#   ---------------  ---------------------
#   review           github-actions[bot]
#   inline comment   github-actions[bot]
#
# The policy reviewer is the review-codex.yml workflow (Codex CLI) submitting
# with the workflow's GITHUB_TOKEN, so its author is `github-actions[bot]` in
# every repo — this plugin's own and each onboarded consumer. The login sets
# stay ARRAYS so a second identity can be added without touching the
# resolver; `latest_review_by` aggregates fail-safe across every login it is
# given (each login's own latest, CHANGES_REQUESTED wins).
#
# Comment counting matches a SET of logins per reviewer: counting against the
# wrong login reads 0 on every PR, which vacuously satisfies the release
# skill's Step 7 "every inline comment has a reply" merge gate. A comment
# carries exactly one author, so listing multiple logins cannot double-count.
#
# Review logins come from the lane classifier (review-lanes.sh): one login can
# carry several lanes, so main() reads each verdict per LANE, never per login.
# shellcheck source=skills/release/review-lanes.sh
source "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/review-lanes.sh" \
  || { echo "error: cannot source review-lanes.sh beside poll-pr-reviews.sh — reinstall the release skill so both files ship together" >&2; exit 2; }
CODEX_REVIEW_LOGINS=("${CODEX_POLICY_LOGINS[@]}")
CODEX_COMMENT_LOGINS=("github-actions[bot]")

# Slurp a paginated `gh api` array into one JSON array, dropping any element
# that is not an object. A degraded or partial response can carry a string
# element where an object belongs; indexing it (`.in_reply_to_id`,
# `.user.login`) aborts jq mid-filter and fails the whole poll, which
# watch-pr-reviews.sh then burns its full attempt budget on and reports as
# `pending_at_budget` — "no reviewer posted" when the truth is "the tool
# broke" (issue #300). A non-object element carries neither a verdict nor a
# comment, so dropping it loses nothing; the warning keeps the drop visible
# rather than silent (rules/error-handling.md — best-effort work that
# continues past a failure warns, never nothing).
#
# `--paginate` is mandatory: GitHub's default per-page is 30, and a PR with
# more than that many reviews/comments would otherwise return only the first
# page. `--jq` is incompatible with `--paginate` here (it applies per page,
# not across the stream), so slurp every page into one array with `jq -s`
# before filtering. `per_page=100` is the API maximum and keeps request
# volume bounded.
slurp_api_array() {
  local endpoint="$1" what="$2" payload malformed
  payload=$(gh api --hostname github.com --paginate "$endpoint" | jq -s '(add // [])') \
    || { echo "error: failed to fetch ${what} from ${endpoint}" >&2; return 1; }
  malformed=$(printf '%s' "$payload" | jq '[.[] | select(type != "object")] | length') \
    || { echo "error: failed to inspect the ${what} payload from ${endpoint}" >&2; return 1; }
  if (( malformed > 0 )); then
    echo "warning: ${endpoint} returned ${malformed} non-object element(s) in the ${what} payload — dropped; re-run poll-pr-reviews.sh if the snapshot looks wrong, and inspect the response with 'gh api --hostname github.com --paginate ${endpoint}' if it persists" >&2
  fi
  printf '%s' "$payload" | jq '[.[] | select(type == "object")]'
}

# Missing a page would let the `last` filter pick the last entry on page 1 —
# not the actual latest review — and the gate could approve a merge against
# stale data; slurp_api_array above owns the pagination.
# Variadic on login so one reviewer's multiple identities collapse to a single
# verdict (see the login table above). Today the policy reviewer has one login,
# but this is a MERGE GATE: aggregate fail-safe rather than assume. Take each login's
# OWN latest review, then if ANY of those is CHANGES_REQUESTED surface that
# (an active block from one identity must never be masked by a later clean
# review from another); otherwise surface the newest among them.
# `max_by([.submitted_at, .id])` for the per-login latest: jq `group_by`
# sorts only by the group key and preserves input order within a group, so
# `last` returns the newest review only when the API happened to return that
# login's reviews in chronological order. A merge gate must not rest on that
# assumption — a login whose re-review came back out of order would gate on a
# superseded verdict — so select the max by submitted_at explicitly.
# Aggregation over an already-filtered review array, shared by
# latest_review_by and latest_review_in_lane.
# shellcheck disable=SC2016 # jq program, not shell expansions
LATEST_REVIEW_JQ='
        | (group_by(.user.login) | map(max_by([.submitted_at, .id]))) as $per_login_latest
        | ( ($per_login_latest | map(select(.state == "CHANGES_REQUESTED")) | first)
            // ($per_login_latest | max_by([.submitted_at, .id])) )
        # Normalize to the documented schema states. GitHub also emits
        # DISMISSED and PENDING; neither is a live verdict, but the watcher
        # treats any non-"none" state as "a bot posted" and would let a
        # dismissed/pending review satisfy the ready gate. Collapse anything
        # outside {APPROVED, CHANGES_REQUESTED, COMMENTED} to "none" (absent),
        # keeping submitted_at/body/commit_id visible for diagnosis.
        | if . == null then {state: "none", submitted_at: null, body: null, commit_id: null}
          else {state: (if (.state | IN("APPROVED", "CHANGES_REQUESTED", "COMMENTED")) then .state else "none" end),
                submitted_at, body, commit_id} end'

latest_review_by() {
  local owner="$1" repo="$2" pr="$3"; shift 3
  local logins_json
  logins_json=$(jq -n '$ARGS.positional' --args "$@") \
    || { echo "error: failed to encode login list for review lookup" >&2; return 1; }
  slurp_api_array "repos/${owner}/${repo}/pulls/${pr}/reviews?per_page=100" "review" \
    | jq --argjson logins "$logins_json" "[.[] | select(.user.login | IN(\$logins[]))] ${LATEST_REVIEW_JQ}"
}

# The same verdict, restricted to one review LANE (review-lanes.sh): a review
# counts only when the classifier puts it in <lane>, so a Claude-lane comment
# under the Codex login never stands in for the Codex verdict (ADR 0010).
latest_review_in_lane() {
  local owner="$1" repo="$2" pr="$3" lane="$4" cfg
  cfg=$(review_lanes_config) \
    || { echo "error: failed to build the review-lane config" >&2; return 1; }
  slurp_api_array "repos/${owner}/${repo}/pulls/${pr}/reviews?per_page=100" "review" \
    | jq --argjson cfg "$cfg" --arg lane "$lane" \
        "$(review_lanes_jq) [.[] | select(review_lane(\$cfg) == \$lane)] ${LATEST_REVIEW_JQ}"
}

# Resolve a latest_review_by result against the PR head SHA. A review's verdict
# approves only the commit it reviewed (rules/ship-on-green.md), so a
# review whose `commit_id` is not the head collapses to state "none" — absent,
# not clean — while its verdict stays visible for diagnosis under a `stale`
# flag. `head` is always the live headRefOid in production (main asserts it
# non-empty); an empty head would mark every real review stale, which is why
# main refuses to proceed without one rather than silently voiding the gate.
#
# NOTE on ordering vs the CHANGES_REQUESTED-wins aggregation in
# latest_review_by: today exactly one policy-reviewer identity posts per PR, so
# aggregation collapses to that one review and resolving here is equivalent to
# resolving before aggregation. The hypothetical mixed-freshness-two-logins PR
# does not occur (see the login table above); if it ever does, fold this
# binding into the jq above so stale reviews drop before the CR-wins pick.
resolve_review_against_head() {
  local review="$1" head="$2"
  printf '%s' "$review" | jq --arg head "$head" '
    if .state == "none" then . + {stale: false}
    elif .commit_id == $head then . + {stale: false}
    else {state: "none", submitted_at, body, commit_id, stale: true} end'
}

# Count top-level (non-reply) inline comments authored by ANY of <login...>.
# Variadic on login so one reviewer's multiple author identities collapse to a
# single count — see the login table at the top of this file.
toplevel_comments_by() {
  local owner="$1" repo="$2" pr="$3"; shift 3
  local logins_json
  logins_json=$(jq -n '$ARGS.positional' --args "$@") \
    || { echo "error: failed to encode login list for comment count" >&2; return 1; }
  slurp_api_array "repos/${owner}/${repo}/pulls/${pr}/comments?per_page=100" "inline comment" \
    | jq --argjson logins "$logins_json" '
        [.[] | select(.in_reply_to_id == null) | select(.user.login | IN($logins[]))]
        | length'
}

# Active verdict per login for every review no lane claims (review-lanes.sh),
# with the author's bot/human type, resolved the way GitHub resolves a
# reviewer's state (see the header): a later COMMENTED never clears an earlier
# CHANGES_REQUESTED. `stale` marks a review bound to an older commit without
# collapsing its state.
unlaned_reviews() {
  local owner="$1" repo="$2" pr="$3" head="$4" cfg
  cfg=$(review_lanes_config) \
    || { echo "error: failed to build the review-lane config" >&2; return 1; }
  slurp_api_array "repos/${owner}/${repo}/pulls/${pr}/reviews?per_page=100" "review" \
    | jq --argjson cfg "$cfg" --arg head "$head" \
        "$(review_lanes_jq)"' [.[] | select(review_lane($cfg) == null) | select((.user.login // "") != "")]
          | group_by(.user.login)
          | map( (map(select(.state | IN("APPROVED", "CHANGES_REQUESTED", "DISMISSED"))) | max_by(.submitted_at)) as $decisive
                 | (map(select(.state == "COMMENTED")) | max_by(.submitted_at)) as $commented
                 | (if $decisive != null and ($decisive.state | IN("APPROVED", "CHANGES_REQUESTED")) then $decisive
                    elif $commented != null then $commented
                    else ($decisive // (max_by(.submitted_at))) | .state = "none" end) as $v
                 | {login: $v.user.login, is_bot: ($v.user.type == "Bot"),
                    state: (if ($v.state | IN("APPROVED", "CHANGES_REQUESTED", "COMMENTED")) then $v.state else "none" end),
                    submitted_at: $v.submitted_at, body: $v.body, commit_id: $v.commit_id,
                    stale: ($v.commit_id != $head),
                    reviews: (sort_by(.submitted_at) | map({state, submitted_at, body, commit_id}))})
          | sort_by(.submitted_at)'
}

# Count top-level (non-reply) inline comments authored by NONE of <login...>.
toplevel_comments_excluding() {
  local owner="$1" repo="$2" pr="$3"; shift 3
  local logins_json
  logins_json=$(jq -n '$ARGS.positional' --args "$@") \
    || { echo "error: failed to encode login list for comment count" >&2; return 1; }
  slurp_api_array "repos/${owner}/${repo}/pulls/${pr}/comments?per_page=100" "inline comment" \
    | jq --argjson logins "$logins_json" '
        [.[] | select(.in_reply_to_id == null) | select((.user.login // "") | IN($logins[]) | not)]
        | length'
}

# Also carries the PR head and base SHAs and the review decision so review
# verdicts, enrollment and gate evidence bind to one consistent read. main
# splits head_sha, base_sha and review_decision to top-level fields and keeps
# merge_state as {status, mergeable}. reviewDecision reads "" for null; an
# omitted or unrecognized reviewDecision fails the read.
fetch_merge_state() {
  local owner="$1" repo="$2" pr="$3"
  gh pr view "$pr" --repo "github.com/${owner}/${repo}" --json mergeStateStatus,mergeable,headRefOid,baseRefOid,reviewDecision \
    | jq -c 'if has("reviewDecision") and (.reviewDecision == null
                 or (.reviewDecision | IN("", "APPROVED", "REVIEW_REQUIRED", "CHANGES_REQUESTED")))
             then . else error("the PR read returned no valid reviewDecision") end
             | {status: .mergeStateStatus, mergeable: .mergeable, head_sha: .headRefOid,
                base_sha: .baseRefOid, review_decision: (if (.reviewDecision // "") == "" then null else .reviewDecision end)}'
}

# Stdout must be exactly one JSON array whose every record carries a string
# `name` and `workflow` (empty for a commit status) and a `bucket` gh defines.
# A record outside that shape fails the poll, so it can never read green.
# shellcheck disable=SC2016 # jq program, not shell expansions
CHECK_RECORDS_JQ='length == 1 and (.[0] | type == "array" and all(.[];
  type == "object" and (.name | type) == "string" and .name != "" and (.workflow | type) == "string"
  and (.bucket | IN("pass", "fail", "pending", "skipping", "cancel")))) '

# `gh pr checks --json` with stdout and stderr kept apart, classified per the
# header's `ci` contract. Prints {"checks": [...], "reported": bool,
# "pending_exit": bool}. gh 2.106.1 returns the no-checks error before its JSON
# exporter, and exits 8 for pending only outside it; both shapes are handled.
fetch_checks() {
  local owner="$1" repo="$2" pr="$3" tmp out err rc=0
  tmp=$(mktemp -d) \
    || { echo "error: could not create a temp dir for 'gh pr checks' output — check that \$TMPDIR is writable" >&2; return 1; }
  gh pr checks "$pr" --repo "github.com/${owner}/${repo}" --json name,bucket,workflow >"${tmp}/out" 2>"${tmp}/err" || rc=$?
  out=$(<"${tmp}/out")
  err=$(<"${tmp}/err")
  if ! rm -rf "$tmp"; then
    echo "warning: could not remove ${tmp} — remove it by hand" >&2
  fi
  # gh may add advisory lines (a `hint:` block) to stderr, so the no-checks
  # message counts when it is one whole line of it, never a substring.
  local line no_checks_line=false
  while IFS= read -r line; do
    if [[ "$line" =~ ^no\ checks\ reported\ on\ the\ \'.*\'\ branch$ ]]; then
      no_checks_line=true
    fi
  done <<<"$err"
  if (( rc == 0 || rc == 8 )) && jq -se "$CHECK_RECORDS_JQ" >/dev/null 2>&1 <<<"$out"; then
    jq -c --argjson pending "$( (( rc == 8 )) && echo true || echo false )" \
      '{checks: ., reported: true, pending_exit: $pending}' <<<"$out"
  elif (( rc == 1 )) && [[ -z "$out" && "$no_checks_line" == true ]]; then
    echo '{"checks": [], "reported": false, "pending_exit": false}'
  else
    echo "error: gh pr checks ${pr} --repo github.com/${owner}/${repo} --json name,bucket,workflow failed or returned no well-formed check array (rc=${rc}): stdout='${out}' stderr='${err}' — run it directly to inspect, then re-run" >&2
    return 1
  fi
}

# Ruleset rule types that never hold a merge back. Every other type, and any
# type GitHub adds later, counts as a gate (fail closed).
NON_GATING_RULE_TYPES=("CREATION" "DELETION" "NON_FAST_FORWARD")

# One read of everything enrollment and the no-hosted-gate decision need, at
# the exact base and head OIDs from fetch_merge_state. Every value travels as a
# GraphQL variable; the object expressions are `<oid>:<path>` strings.
# shellcheck disable=SC2016 # `$owner` and the rest are GraphQL variables, not shell expansions
GATE_EVIDENCE_QUERY='
  query($owner: String!, $repo: String!, $pr: Int!, $base: GitObjectID!, $head: GitObjectID!,
        $baseWorkflow: String!, $headWorkflow: String!, $baseDir: String!, $headDir: String!) {
    viewer { login }
    repository(owner: $owner, name: $repo) {
      owner { __typename login ... on Organization { viewerCanAdminister } }
      pullRequest(number: $pr) {
        isCrossRepository
        headRefOid
        baseRefOid
        baseRef {
          branchProtectionRule { requiresStatusChecks requiresApprovingReviews requiresCodeOwnerReviews requiresDeployments }
          rules(first: 100) { totalCount nodes { type } }
        }
      }
      baseCommit: object(oid: $base) { __typename oid }
      headCommit: object(oid: $head) { __typename oid }
      baseWorkflow: object(expression: $baseWorkflow) { __typename oid }
      headWorkflow: object(expression: $headWorkflow) { __typename oid }
      baseWorkflowDir: object(expression: $baseDir) { __typename ... on Tree { entries { name type } } }
      headWorkflowDir: object(expression: $headDir) { __typename ... on Tree { entries { name type } } }
    }
  }'

# Validates the raw response and normalizes it; any missing field, invalid
# object or GraphQL error raises, so the caller fails closed.
# shellcheck disable=SC2016 # jq program, not shell expansions
GATE_EVIDENCE_JQ='
  def fail($m): error("gate evidence: " + $m);
  # A key GitHub may set to null must be present: an omitted key is a
  # malformed response, never "absent".
  def field($o; $k; $what):
    if ($o | type) == "object" and ($o | has($k)) then $o[$k] else fail("\($what) lacks \($k)") end;
  def boolean($v; $what): if ($v | type) == "boolean" then $v else fail("\($what) is not a boolean") end;
  def commit($o; $oid; $what):
    if ($o | type) == "object" and $o.__typename == "Commit" and $o.oid == $oid then true
    else fail("the \($what) commit \($oid) did not resolve to that Commit") end;
  def file($o; $what):
    if $o == null then false
    elif ($o | type) == "object" and $o.__typename == "Blob" then true
    else fail("the \($what) workflow path is not a file") end;
  def entries($o; $what):
    if $o == null then []
    elif ($o | type) == "object" and $o.__typename == "Tree" and ($o.entries | type) == "array"
         and all($o.entries[]; type == "object" and (.name | type) == "string" and .name != ""
                               and (.type | IN("blob", "tree", "commit")))
    then $o.entries
    else fail("the \($what) .github/workflows path is not a directory of named, typed entries") end;
  def yaml_files($e): [$e[] | select(.type == "blob" and (.name | test("\\.ya?ml$")))] | length;
  # The workflow lookup and the directory listing come from one commit and
  # must agree on the reviewer file.
  def agree($file; $e; $what):
    if $file == any($e[]; .name == $wf_name and .type == "blob") then $file
    else fail("the \($what) workflow lookup and .github/workflows listing disagree on \($wf_name)") end;
  if (.errors // []) != [] then fail("GraphQL errors: \(.errors | tostring)") else . end
  | (.data // fail("no data")) as $d
  | ((field($d; "viewer"; "data") | .login?) // fail("no viewer login")) as $viewer
  | (field($d; "repository"; "data") // fail("repository not found")) as $r
  | (field($r; "pullRequest"; "repository") // fail("pull request not found")) as $p
  | (if $p.headRefOid == $head then . else fail("the PR head moved during the snapshot; re-run") end)
  | (if $p.baseRefOid == $base then . else fail("the PR base moved during the snapshot; re-run") end)
  | (field($p; "baseRef"; "pullRequest") // fail("the base branch was not found")) as $b
  | (field($b; "rules"; "baseRef") // fail("no ruleset rules field")) as $rules
  | (if ($rules.totalCount | type) == "number" and ($rules.nodes | type) == "array"
         and all($rules.nodes[]; (.type | type) == "string")
     then . else fail("malformed ruleset rules") end)
  | field($b; "branchProtectionRule"; "baseRef") as $bp
  | (if $bp == null or ($bp | type) == "object" then . else fail("malformed branch protection rule") end)
  | (field($r; "owner"; "repository") // fail("no repository owner")) as $o
  | (if ($o.__typename | IN("User", "Organization")) and ($o.login | type) == "string"
     then . else fail("unrecognized repository owner") end)
  | entries(field($r; "baseWorkflowDir"; "repository"); "base") as $base_entries
  | entries(field($r; "headWorkflowDir"; "repository"); "head") as $head_entries
  | commit(field($r; "baseCommit"; "repository"); $base; "base") as $_b
  | commit(field($r; "headCommit"; "repository"); $head; "head") as $_h
  | {viewer: $viewer,
     owner: {type: $o.__typename, login: $o.login,
             can_administer: (if $o.__typename == "Organization"
                              then boolean(field($o; "viewerCanAdminister"; "owner"); "viewerCanAdminister") else false end)},
     cross_repository: boolean(field($p; "isCrossRepository"; "pullRequest"); "isCrossRepository"),
     protection: (if $bp == null then null else
       {requires_status_checks: boolean($bp.requiresStatusChecks; "requiresStatusChecks"),
        requires_approving_reviews: boolean($bp.requiresApprovingReviews; "requiresApprovingReviews"),
        requires_code_owner_reviews: boolean($bp.requiresCodeOwnerReviews; "requiresCodeOwnerReviews"),
        requires_deployments: boolean($bp.requiresDeployments; "requiresDeployments")} end),
     rules: {total: $rules.totalCount, types: [$rules.nodes[].type]},
     rex_base: any($base_entries[]; .name == "rex-policy.md"),
     rex_head: any($head_entries[]; .name == "rex-policy.md"),
     workflow_at_base: agree(file(field($r; "baseWorkflow"; "repository"); "base"); $base_entries; "base"),
     workflow_at_head: agree(file(field($r; "headWorkflow"; "repository"); "head"); $head_entries; "head"),
     workflow_files: (yaml_files($base_entries) + yaml_files($head_entries))}'

fetch_gate_evidence() { # <owner> <repo> <pr> <base-sha> <head-sha> <workflow-path>
  local owner="$1" repo="$2" pr="$3" base="$4" head="$5" path="$6" raw
  local sha_re='^[0-9a-f]{40}([0-9a-f]{24})?$'
  if [[ ! "$pr" =~ ^[1-9][0-9]*$ || ! "$base" =~ $sha_re || ! "$head" =~ $sha_re ]]; then
    echo "error: gate evidence needs a positive PR number and full base/head SHAs; got pr='${pr}' base='${base}' head='${head}'" >&2
    return 1
  fi
  raw=$(gh api --hostname github.com graphql -f query="$GATE_EVIDENCE_QUERY" \
          -f owner="$owner" -f repo="$repo" -F pr="$pr" -f base="$base" -f head="$head" \
          -f baseWorkflow="${base}:${path}" -f headWorkflow="${head}:${path}" \
          -f baseDir="${base}:.github/workflows" -f headDir="${head}:.github/workflows") \
    || { echo "error: the gate-evidence GraphQL query failed for ${owner}/${repo}#${pr}" >&2; return 1; }
  jq -c --arg base "$base" --arg head "$head" --arg wf_name "${path##*/}" "$GATE_EVIDENCE_JQ" <<<"$raw"
}

# Logins with a review request still pending on the PR, lowercased and with the
# `[bot]` suffix stripped so one spelling compares against another. GraphQL, not
# the REST `requested_reviewers` endpoint: that endpoint omits bot reviewers
# entirely (#276), so every bot lane would read "never requested" there.
#
# Owner, repo and PR number travel as GraphQL variables, never interpolated
# into the query text. `-F` types the number as `Int!`; it would also read a
# file for an `@`-prefixed value, so the number is validated first.
# shellcheck disable=SC2016 # `$owner`, `$repo`, `$pr` are GraphQL variables, not shell expansions
REQUESTED_LOGINS_QUERY='
  query($owner: String!, $repo: String!, $pr: Int!) {
    repository(owner: $owner, name: $repo) {
      pullRequest(number: $pr) {
        reviewRequests(first: 50) { nodes { requestedReviewer {
          __typename
          ... on Bot { login }
          ... on User { login }
          ... on Team { slug }
        } } }
      }
    }
  }'

fetch_requested_logins() {
  local owner="$1" repo="$2" pr="$3"
  if [[ ! "$pr" =~ ^[1-9][0-9]*$ ]]; then
    echo "error: pr-number must be a positive integer; got '${pr}'" >&2
    return 1
  fi
  gh api --hostname github.com graphql -f query="$REQUESTED_LOGINS_QUERY" -f owner="$owner" -f repo="$repo" -F pr="$pr" \
    --jq 'if (.data.repository.pullRequest.reviewRequests.nodes | type) != "array"
          then error("reviewRequests.nodes is missing or not an array") else . end
          | [.data.repository.pullRequest.reviewRequests.nodes[]
             | ((.requestedReviewer // {}) | (.login // .slug // "")) | ascii_downcase | sub("\\[bot\\]$"; "")]' \
    | jq -c '.'
}

# Is any of <login...> among the pending review requests?
requested_among() { # <requested-json> <login...>
  local requested="$1"; shift
  local logins_json
  logins_json=$(jq -n '$ARGS.positional' --args "$@") || return 1
  printf '%s' "$requested" | jq --argjson logins "$logins_json" \
    '[$logins[] | ascii_downcase | sub("\\[bot\\]$"; "")] as $want
     | any(.[]; . as $have | $want | index($have) != null)'
}

# The no-hosted-gate blockers (see the header), from one snapshot's parts.
# shellcheck disable=SC2016 # jq program, not shell expansions
NO_HOSTED_GATE_JQ='
  def owner_ok:
    ($ev.owner.type == "User" and ($ev.owner.login | ascii_downcase) == ($ev.viewer | ascii_downcase))
    or ($ev.owner.type == "Organization" and $ev.owner.can_administer == true);
  [ (if ($ci.checks | length) > 0 or $ci.pending_exit then "hosted_checks_present" else empty end),
    (if $ev.workflow_files > 0 then "workflow_files_present" else empty end),
    (if any($lanes[]; .expected) then "reviewer_enrolled" else empty end),
    (if owner_ok then empty else "not_owner" end),
    (if $ev.cross_repository then "cross_repository" else empty end),
    (if $ev.protection == null then empty else
       ($ev.protection | to_entries[] | select(.value == true) | "protection:\(.key)") end),
    ($ev.rules.types[] | select(IN($non_gating[]) | not) | "ruleset:\(.)"),
    (if $ev.rules.total > ($ev.rules.types | length) then "ruleset:truncated" else empty end),
    (if $ms.review_decision == null or $ms.review_decision == "APPROVED" then empty
     else "review_decision:\($ms.review_decision)" end),
    (if ($requested | length) > 0 then "review_requested" else empty end),
    (if any($lanes[]; .state == "CHANGES_REQUESTED") or any($others[]; .state == "CHANGES_REQUESTED")
        or ($unowed | length) > 0
     then "changes_requested" else empty end),
    (if $ms.status == "CLEAN" then empty else "merge_state:\($ms.status)" end),
    (if $ms.mergeable == "MERGEABLE" then empty else "mergeable:\($ms.mergeable)" end)
  ] | unique
  | {eligible: (length == 0), blockers: .,
     local_checks_head: $local, local_checks_match: ($local != null and $local == $ms.head_sha)}'

main() {
  local local_checks_head=""
  local -a positional=()
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --local-checks-head)
        [[ $# -ge 2 ]] || { echo "usage: $0 [--local-checks-head <sha>] <owner> <repo> <pr-number>" >&2; exit 2; }
        local_checks_head="$2"; shift 2 ;;
      *) positional+=("$1"); shift ;;
    esac
  done
  if [[ ${#positional[@]} -ne 3 ]]; then
    echo "usage: $0 [--local-checks-head <sha>] <owner> <repo> <pr-number>" >&2
    exit 2
  fi
  local owner="${positional[0]}" repo="${positional[1]}" pr_number="${positional[2]}"
  if [[ ! "$pr_number" =~ ^[1-9][0-9]*$ ]]; then
    echo "error: pr-number must be a positive integer; got '${pr_number}' — pass the PR's number, e.g. '$0 ${owner} ${repo} 42'" >&2
    exit 2
  fi
  if [[ -n "$local_checks_head" && ! "$local_checks_head" =~ ^[0-9a-f]{40}([0-9a-f]{24})?$ ]]; then
    echo "error: --local-checks-head must be a full lowercase commit SHA (40 or 64 hex); got '${local_checks_head}' — pass the output of 'git rev-parse HEAD' from the clean checkout the checks ran on" >&2
    exit 2
  fi

  local merge_state
  merge_state=$(fetch_merge_state "$owner" "$repo" "$pr_number") \
    || { echo "error: failed to fetch merge state for ${owner}/${repo}#${pr_number} — run 'gh auth status --hostname github.com' to verify auth, then retry 'gh pr view ${pr_number} --repo github.com/${owner}/${repo} --json mergeStateStatus,mergeable,headRefOid,baseRefOid,reviewDecision' to inspect the failing call directly" >&2; exit 1; }

  # PR identity is read before the checks and re-validated by the gate
  # read after them, so checks, enrollment and verdicts bind to one head.
  # Head SHA binds every review verdict to the commit it reviewed. Refuse to
  # proceed without it: an empty head would mark every real review stale and
  # silently void the review gate — the opposite of the fail-safe intent.
  local head_sha base_sha
  head_sha=$(printf '%s' "$merge_state" | jq -r '.head_sha // empty')
  if [[ -z "$head_sha" ]]; then
    echo "error: 'gh pr view ${pr_number} --repo github.com/${owner}/${repo}' returned no headRefOid — cannot bind review verdicts to the PR head; verify the PR number and 'gh auth status --hostname github.com', then retry" >&2
    exit 1
  fi
  base_sha=$(printf '%s' "$merge_state" | jq -r '.base_sha // empty')

  local checks_result checks_json pending_exit
  checks_result=$(fetch_checks "$owner" "$repo" "$pr_number") \
    || { echo "error: could not read hosted checks for ${owner}/${repo}#${pr_number} — run 'gh auth status --hostname github.com', then 'gh pr checks ${pr_number} --repo github.com/${owner}/${repo} --json name,bucket,workflow' to inspect" >&2; exit 1; }
  checks_json=$(jq -c '.checks' <<<"$checks_result")
  pending_exit=$(jq -r '.pending_exit' <<<"$checks_result")

  # `cancel` is NOT failure. Pushing a fix to an open PR auto-cancels the prior
  # SHA's in-flight runs, and a re-dispatched workflow cancels its own earlier
  # run on the same head via concurrency, so a cancelled bucket is a superseded
  # run whose replacement drives the state (#182). Supersession is per check
  # NAME on head: a cancel is settled only by a live run of the same name, never
  # by other checks passing. An unreplaced cancel reads `pending`, so a
  # cancelled required job that never re-ran can never read success
  # (rules/ship-on-green.md Red). A real `fail` takes precedence. A cancel whose
  # replacement never appears is bounded by the watcher's own budget
  # (watch-pr-reviews.sh pending_at_budget), never an agent-chosen timeout.
  # `skipping` stays success-equivalent (a skipped required check is a pass).
  # gh's exit 8 says a check is pending: it never reads success or none.
  local ci_status
  ci_status=$(echo "$checks_json" | jq -r --argjson pending_exit "$pending_exit" '
    (map(select(.bucket != "cancel"))) as $live
    | (map(select(.bucket == "cancel") | .name) - ($live | map(.name))) as $unreplaced
    | if (. | length) == 0 then "none"
      elif ($live | any(.bucket == "fail")) then "failure"
      elif ($live | any(.bucket == "pending")) then "pending"
      elif ($unreplaced | length) > 0 then "pending"
      elif ($live | all(.bucket | IN("pass", "skipping"))) then "success"
      else "pending" end
    | if $pending_exit and (. == "success" or . == "none") then "pending" else . end
  ')


  local lanes_cfg codex_path codex_workflow evidence
  lanes_cfg=$(review_lanes_config) \
    || { echo "error: failed to build the review-lane config" >&2; exit 1; }
  codex_path=$(jq -r '.["codex-policy"].workflow_path' <<<"$lanes_cfg")
  codex_workflow=$(jq -r '.["codex-policy"].workflow' <<<"$lanes_cfg")
  evidence=$(fetch_gate_evidence "$owner" "$repo" "$pr_number" "$base_sha" "$head_sha" "$codex_path") \
    || { echo "error: could not decide policy-review enrollment for ${owner}/${repo}#${pr_number} — run 'gh auth status --hostname github.com', confirm 'gh pr view ${pr_number} --repo github.com/${owner}/${repo} --json baseRefOid,headRefOid' returns both SHAs, then re-run; the gate stays closed until this read succeeds" >&2; exit 1; }

  local requested_logins codex_requested
  requested_logins=$(fetch_requested_logins "$owner" "$repo" "$pr_number") \
    || { echo "error: failed to fetch pending review requests for ${owner}/${repo}#${pr_number} — run 'gh auth status --hostname github.com' to verify auth, then inspect the PR's reviewRequests with 'gh api --hostname github.com graphql' (the REST requested_reviewers endpoint omits bot reviewers)" >&2; exit 1; }
  codex_requested=$(requested_among "$requested_logins" "${CODEX_REVIEW_LOGINS[@]}") \
    || { echo "error: could not match the policy reviewer against the pending review requests on ${owner}/${repo}#${pr_number} — inspect the list with 'gh api --hostname github.com graphql' for that PR's reviewRequests, then re-run this snapshot once it returns an array of reviewer logins" >&2; exit 1; }

  local codex_review claude_review codex_comments
  codex_review=$(latest_review_in_lane   "$owner" "$repo" "$pr_number" "codex-policy") \
    || { echo "error: failed to fetch Codex review state" >&2; exit 1; }
  claude_review=$(latest_review_in_lane  "$owner" "$repo" "$pr_number" "claude-quality") \
    || { echo "error: failed to fetch Claude review state" >&2; exit 1; }
  # Resolve each verdict against head — stale reviews collapse to "none".
  codex_review=$(resolve_review_against_head   "$codex_review"   "$head_sha")
  claude_review=$(resolve_review_against_head  "$claude_review"  "$head_sha")
  codex_review=$(printf '%s' "$codex_review" | jq --argjson r "$codex_requested" '. + {requested: $r}')
  codex_comments=$(toplevel_comments_by "$owner" "$repo" "$pr_number" "${CODEX_COMMENT_LOGINS[@]}") \
    || { echo "error: failed to count Codex inline comments" >&2; exit 1; }
  local stale_blocks unresolved_blocks lanes_jq all_reviews
  lanes_jq=$(review_lanes_jq)
  all_reviews=$(slurp_api_array "repos/${owner}/${repo}/pulls/${pr_number}/reviews?per_page=100" "review") \
    || { echo "error: failed to fetch reviews for the lane block counts" >&2; exit 1; }
  stale_blocks=$(jq --argjson cfg "$lanes_cfg" "${lanes_jq} stale_lane_blocks(\$cfg)" <<<"$all_reviews") \
    || { echo "error: cannot order reviews for ${owner}/${repo}#${pr_number} — inspect timestamps and IDs with 'gh api --hostname github.com --paginate repos/${owner}/${repo}/pulls/${pr_number}/reviews?per_page=100', then re-run" >&2; exit 1; }
  # Head binding reads a CHANGES_REQUESTED on an older commit as "none", which
  # an owed lane waits out. A lane that is no longer owed never posts again,
  # so its unresolved block is kept here instead.
  unresolved_blocks=$(jq -c --argjson cfg "$lanes_cfg" "${lanes_jq} unresolved_lane_blocks(\$cfg)" <<<"$all_reviews") \
    || { echo "error: could not order the lane verdicts on ${owner}/${repo}#${pr_number} — inspect them with 'gh api --hostname github.com --paginate repos/${owner}/${repo}/pulls/${pr_number}/reviews?per_page=100', then re-run" >&2; exit 1; }
  local other_reviews other_comments
  other_reviews=$(unlaned_reviews "$owner" "$repo" "$pr_number" "$head_sha") \
    || { echo "error: failed to fetch reviews outside the review lanes" >&2; exit 1; }
  other_comments=$(toplevel_comments_excluding "$owner" "$repo" "$pr_number" "${CODEX_COMMENT_LOGINS[@]}") \
    || { echo "error: failed to count inline comments from other reviewers" >&2; exit 1; }

  local enrollment lanes no_hosted_gate non_gating
  enrollment=$(jq -cn --argjson ev "$evidence" --argjson checks "$checks_json" \
      --arg path "$codex_path" --arg wf "$codex_workflow" '
    any($checks[]; .workflow == $wf and (.bucket | IN("pass", "fail", "pending"))) as $seen
    | {"rex-policy": {at_base: $ev.rex_base, at_head: $ev.rex_head,
                      enrolled: ($ev.rex_base or $ev.rex_head),
                      eligible: ($ev.cross_repository == false and
                        (($ev.owner.type == "User" and ($ev.owner.login | ascii_downcase) == ($ev.viewer | ascii_downcase))
                         or ($ev.owner.type == "Organization" and $ev.owner.can_administer == true)))},
       "codex-policy": {workflow_path: $path, at_base: $ev.workflow_at_base, at_head: $ev.workflow_at_head,
                        check_on_head: $seen,
                        enrolled: ($ev.workflow_at_base or $ev.workflow_at_head or $seen)}}')
  lanes=$(jq -cn --argjson codex "$codex_review" --argjson claude "$claude_review" \
      --argjson cfg "$lanes_cfg" --argjson checks "$checks_json" --argjson enrollment "$enrollment" '
    {"codex-policy":   ($codex  + {gating: $cfg["codex-policy"].gating,
                                   expected: $enrollment["codex-policy"].enrolled}),
     "claude-quality": ($claude + {gating: $cfg["claude-quality"].gating,
                                   expected: ($cfg["claude-quality"].workflow as $wf
                                     | $wf != null and any($checks[]; .workflow == $wf and (.bucket | IN("pass", "fail", "pending"))))})}')
  local unowed_blocks
  unowed_blocks=$(jq -cn --argjson lanes "$lanes" --argjson u "$unresolved_blocks" \
    '[$u[] | select($lanes[.].expected != true)]')
  non_gating=$(jq -cn '$ARGS.positional' --args "${NON_GATING_RULE_TYPES[@]}")
  no_hosted_gate=$(jq -cn --argjson ev "$evidence" --argjson ci "$checks_result" --argjson lanes "$lanes" \
      --argjson ms "$merge_state" --argjson requested "$requested_logins" --argjson others "$other_reviews" \
      --argjson non_gating "$non_gating" --argjson unowed "$unowed_blocks" \
      --argjson local "$(if [[ -n "$local_checks_head" ]]; then jq -cn --arg s "$local_checks_head" '$s'; else echo null; fi)" \
      "$NO_HOSTED_GATE_JQ")

  jq -n \
    --argjson pr_number "$pr_number" \
    --arg head_sha "$head_sha" \
    --arg ci_status "$ci_status" \
    --argjson checks "$checks_json" \
    --argjson reported "$(jq '.reported' <<<"$checks_result")" \
    --argjson codex "$codex_review" \
    --argjson codex_comments "$codex_comments" \
    --argjson merge_state "$merge_state" \
    --argjson lanes "$lanes" \
    --argjson enrollment "$enrollment" \
    --argjson no_hosted_gate "$no_hosted_gate" \
    --argjson stale_blocks "$stale_blocks" \
    --argjson unowed_blocks "$unowed_blocks" \
    --argjson other_reviews "$other_reviews" \
    --argjson other_comments "$other_comments" \
    '{
      pr_number: $pr_number,
      head_sha: $head_sha,
      base_sha: $merge_state.base_sha,
      review_decision: $merge_state.review_decision,
      ci: {status: $ci_status, checks: $checks, reported: $reported},
      reviews: {codex: $codex},
      lanes: $lanes,
      enrollment: $enrollment,
      no_hosted_gate: $no_hosted_gate,
      unowed_lane_blocks: $unowed_blocks,
      stale_lane_blocks: $stale_blocks,
      other_reviews: $other_reviews,
      inline_comments: {codex: $codex_comments, other: $other_comments},
      merge_state: ($merge_state | {status, mergeable})
    }'
}

[[ "${BASH_SOURCE[0]}" == "${0}" ]] && main "$@"
