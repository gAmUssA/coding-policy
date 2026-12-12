---
# cp-lfkf
title: Review coding-policy as a solo developer’s daily driver
status: completed
type: task
priority: normal
tags:
    - daily-driver
created_at: 2026-12-12T02:21:48Z
updated_at: 2026-12-12T02:27:49Z
---

Evaluate the shipped rules, hooks and skills against everyday coding workflows. Keep findings in Beans.

- [x] Map default behavior and existing work in progress
- [x] Walk through common tasks and check friction against the implementation
- [x] Record prioritized findings, evidence and acceptance criteria in Beans

## Summary of Changes

Reviewed 3.7.0 at 23349d9 against the operator’s answers. Recorded eight follow-ups tagged `daily-driver`. Only Beans files changed. This is a workflow review. The priorities order changes to the plugin and do not gate a current PR.

**Keep standalone work as the default.** The biggest source of friction is that a plain install, enabling CI review and shipping a fix all assume the same GitHub setup. Keep the existing skills. Let the request and the repo determine which steps run.

## Desired behavior

| Request | What the agent should do |
| --- | --- |
| Where is this parsed? | Answer from the checkout. No bean for a lookup. |
| Investigate a regression | Reuse or create a bean for substantial investigation in a Beans repo. Save findings and reproduction evidence. |
| Fix a small bug in an owned repo | Branch from the fresh default, test the fix, open the PR and merge on green. Preserve any explicit narrower request. |
| Same fix without CI or a reviewer | Require relevant local checks on the candidate and confirmation that the PR has no required gates. Unknown status stays unresolved. |
| Install the policy | Make the guidance usable on every supported agent. Enable the hosted reviewer only when requested. |
| Change a risky contract | Suggest a Rex team once. Start workers only on an explicit request. |

## Recommended order

1. Fix the release decision first. cp-ayrr removes the impossible reviewer wait while protecting enrolled repos. cp-hsja binds the merge and follow-up checks to the right commits.
2. Separate installation from enrollment in cp-pfiu. In parallel with that design, cp-z9bo under cp-7dfu addresses the confirmed cross-agent package size limit.
3. Simplify daily requests in cp-od6f and add the risk suggestion in cp-mj0m. Keep existing checks, independent review and permission boundaries. Additional Rex roles can wait.
4. Remove the extra release-entry round in cp-by8q and the consumer prompt’s unconditional Renovate claim in cp-spp9.

## Evidence and scope

- Read all 30 in-tree rules and all three skills. Compared native and portable hook wiring, review scripts, onboarding templates, existing Beans and the separate chore/drop-tessl-publish worktree at c8f82f8. The parent Tessl rules pointer was missing here. The in-tree policy is authoritative.
- Ran the eight bash harnesses for poll_pr_reviews, watch_pr_reviews, preflight, scaffold, codex_session_start, session_start, beans_prime and check_git_sync. All 240 checks passed. A passing suite includes tests for the current mandatory reviewer behavior.
- Used temporary repositories, fake gh responses and a clean local tag for the ACR dry run. Confirmed the wait without a bot, optional-setup friction, the consumer prompt mismatch and the ACR adapter refusal. No live credential upload, publication, merge, agent fleet run or Rex round.
- Kept cp-7dfu and cp-l3pv intact. The publishing worktree already addresses Tessl retirement. Of the 18 original todo and draft beans, 15 had Rex-related titles. Prioritize the ordinary request path before extending the team system.
