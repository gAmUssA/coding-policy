#!/usr/bin/env bash
# Review-lane classifier shared by poll-pr-reviews.sh, watch-pr-reviews.sh
# (through the poll snapshot) and dismiss-stale-reviews.sh.
#
# Several reviewers can post under ONE login: the Codex policy reviewer and a
# future Claude quality reviewer both submit with the workflow GITHUB_TOKEN,
# so both author their reviews as `github-actions[bot]`. Reading "the latest
# review by that login" would then let a clean Claude comment stand in for the
# Codex verdict, and dismiss a blocking Codex CHANGES_REQUESTED on its strength
# (docs/adr/0010-review-lanes.md). Each review is therefore classified into a
# lane by its login PLUS a lane marker at the very start of its body; gating,
# "latest verdict" and "same reviewer all-clear" are all read per lane.
#
# Classification of one review object (GitHub REST shape: .user.login, .body),
# first match wins:
#   1. body starts with CLAUDE_QUALITY_MARKER, login in
#      CLAUDE_QUALITY_LOGINS                                     -> claude-quality
#   2. body starts with CODEX_POLICY_MARKER, login in
#      CODEX_POLICY_LOGINS                                       -> codex-policy
#   3. login in CODEX_POLICY_LOGINS (legacy, unmarked)           -> codex-policy
#   4. anything else                                             -> null (no lane)
# Rule 3 keeps every Codex review posted before the marker existed in the
# Codex lane. A marker must be the body's first bytes: a marker quoted inside
# a finding never reclassifies a review.
#
# Gating: a lane gates the merge when its *_GATES constant is true. The Claude
# lane starts advisory (ADR 0010 trial); flipping CLAUDE_QUALITY_GATES is the
# promotion. A reviewer outside every lane (Copilot, where a consumer repo
# still enables it) classifies null; no lane gate reads it, and the poll
# snapshot reports it under other_reviews (docs/adr/0067-codex-lane-owed-where-enrolled.md).
#
# Expectation: a lane's verdict is owed on a PR only where the repository
# runs its reviewer. `workflow` is the reviewer's workflow display name, as
# `gh pr checks --json workflow` reports it; `workflow_path` is the workflow
# file whose presence at the PR's base or head commit enrolls the lane. The
# Codex lane carries both: poll-pr-reviews.sh enrolls it when the file exists
# at base or head, or its check ran on head
# (docs/adr/0067-codex-lane-owed-where-enrolled.md). The Claude lane carries
# only `workflow`: it is expected exactly when its check ran on head. Gating and expectation are separate: a
# gating lane's CHANGES_REQUESTED blocks whether or not the lane is expected.
#
# Usage (sourced): defines the constants plus
#   review_lanes_config  -> prints the lane config JSON (below) on stdout
#   review_lanes_jq      -> prints jq defs: `review_lane($cfg)` returns the
#                           lane name or null for the input review object;
#                           `ordered_lane_reviews` orders one lane by
#                           submission time and breaks ties by review ID.
#                           `stale_lane_blocks($cfg)` counts, over an input
#                           array of reviews, each CHANGES_REQUESTED a later
#                           COMMENTED or APPROVED from the same lane superseded
#                           (the reviews dismiss-stale-reviews.sh dismisses);
#                           `unresolved_lane_blocks($cfg)` lists each gating
#                           lane whose latest verdict (CHANGES_REQUESTED,
#                           APPROVED or COMMENTED only; a separate PENDING or
#                           DISMISSED review is not an all-clear) is
#                           CHANGES_REQUESTED on any commit; ordered by
#                           [submitted_at, id]; it raises when a lane with
#                           several verdicts lacks a submitted_at, or when
#                           tied reviews lack distinct positive integer IDs
# Usage (executed): review-lanes.sh
# Out:   the lane config JSON on stdout:
#   {"codex-policy":   {"marker": "...", "logins": [...], "gating": true,
#                       "workflow": "...", "workflow_path": "..."},
#    "claude-quality": {"marker": "...", "logins": [...], "gating": false,
#                       "workflow": "...", "workflow_path": null}}
# Exit:  0 on success; 2 with a stderr diagnostic when jq is missing.

set -euo pipefail

CODEX_POLICY_MARKER="<!-- coding-policy:codex-policy-review:v1 -->"
CLAUDE_QUALITY_MARKER="<!-- coding-policy:claude-quality-review:v1 -->"

# Login sets stay arrays iterated with quoted expansion: the `[bot]` suffix is
# a glob bracket.
CODEX_POLICY_LOGINS=("github-actions[bot]")
CLAUDE_QUALITY_LOGINS=("github-actions[bot]")

# Workflow display names (`gh pr checks --json workflow`) and the Codex
# workflow file that enrolls its lane; see Expectation above. The names match
# `.github/workflows/review-*.yml` and the onboard-repo template.
CODEX_POLICY_WORKFLOW="PR Policy Review (Codex, subscription)"
CODEX_POLICY_WORKFLOW_PATH=".github/workflows/review-codex.yml"
CLAUDE_QUALITY_WORKFLOW="PR Code Review (Claude, subscription)"

CODEX_POLICY_GATES=true
CLAUDE_QUALITY_GATES=false

review_lanes_config() {
  local codex claude
  codex=$(jq -n '$ARGS.positional' --args "${CODEX_POLICY_LOGINS[@]}") || return 1
  claude=$(jq -n '$ARGS.positional' --args "${CLAUDE_QUALITY_LOGINS[@]}") || return 1
  jq -cn \
    --arg codex_marker "$CODEX_POLICY_MARKER" \
    --arg claude_marker "$CLAUDE_QUALITY_MARKER" \
    --arg codex_workflow "$CODEX_POLICY_WORKFLOW" \
    --arg codex_workflow_path "$CODEX_POLICY_WORKFLOW_PATH" \
    --arg claude_workflow "$CLAUDE_QUALITY_WORKFLOW" \
    --argjson codex "$codex" --argjson claude "$claude" \
    --argjson codex_gates "$CODEX_POLICY_GATES" \
    --argjson claude_gates "$CLAUDE_QUALITY_GATES" \
    '{"codex-policy":   {marker: $codex_marker,  logins: $codex,  gating: $codex_gates,
                         workflow: $codex_workflow, workflow_path: $codex_workflow_path},
      "claude-quality": {marker: $claude_marker, logins: $claude, gating: $claude_gates,
                         workflow: $claude_workflow, workflow_path: null}}'
}

review_lanes_jq() {
  cat <<'JQ'
def review_lane($cfg):
  ((.user.login // "") | tostring) as $login
  | ((.body // "") | tostring) as $body
  | def has_login($lane): $login | IN($cfg[$lane].logins[]);
    def marked($lane): $body | startswith($cfg[$lane].marker);
    if has_login("claude-quality") and marked("claude-quality") then "claude-quality"
    elif has_login("codex-policy") and marked("codex-policy") then "codex-policy"
    elif has_login("codex-policy") then "codex-policy"
    else null end;
def ordered_lane_reviews:
  if length > 1 and any(.[]; (.submitted_at | type) != "string" or .submitted_at == "")
  then error("review-lanes: missing submitted_at in \(.[0].lane), cannot order reviews") else . end
  | if any(group_by(.submitted_at)[];
           length > 1 and (any(.[].id; type != "number" or . <= 0 or floor != .)
                           or (unique_by(.id) | length) != length))
    then error("review-lanes: tied reviews in \(.[0].lane) need distinct positive integer IDs")
    else sort_by([.submitted_at, .id]) end;
def stale_lane_blocks($cfg):
  [.[] | select(type == "object") | {id, state, submitted_at, lane: review_lane($cfg)} | select(.lane != null)]
  | group_by(.lane)
  | map(ordered_lane_reviews
        | if (last.state | IN("COMMENTED", "APPROVED"))
          then [.[:-1][] | select(.state == "CHANGES_REQUESTED")] | length else 0 end)
  | add // 0;
def unresolved_lane_blocks($cfg):
  [.[] | select(type == "object") | select(.state | IN("CHANGES_REQUESTED", "APPROVED", "COMMENTED"))
   | {id, state, submitted_at, lane: review_lane($cfg)} | select(.lane != null and $cfg[.lane].gating == true)]
  | group_by(.lane)
  | map(ordered_lane_reviews | last | select(.state == "CHANGES_REQUESTED") | .lane);
JQ
}

main() {
  if ! command -v jq >/dev/null 2>&1; then
    echo "error: jq is not installed; install with 'brew install jq' (macOS) or 'apt install jq' (Debian/Ubuntu) and re-run" >&2
    return 2
  fi
  review_lanes_config | jq .
}

if [[ "${BASH_SOURCE[0]}" == "${0}" ]]; then
  main "$@"
fi
