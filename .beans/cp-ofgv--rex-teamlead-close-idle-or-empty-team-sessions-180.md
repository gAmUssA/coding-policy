---
# cp-ofgv
title: 'rex-teamlead: close idle or empty team sessions (#180)'
status: completed
type: feature
priority: normal
tags:
    - gh-180
created_at: 2026-12-08T23:52:25Z
updated_at: 2026-12-16T05:19:43Z
---

Tracked in https://github.com/gAmUssA/coding-policy/issues/180 — the issue holds the detail and discussion.

- [x] Report leftover team sessions at Step 2
- [x] Tell workers not to rename the session
- [x] Decide on automatic closing

## Summary of Changes

- Step 2 reports earlier team sessions that look idle or empty, per `skills/rex-teamlead/references/earlier-sessions.md`, selected by the read-only `skills/rex-teamlead/earlier-sessions.sh` over existing board, status and Rex commands, with tests through its CLI. Unavailable evidence excludes a session and is surfaced as an incomplete check.
- The generated Delivery section tells every worker to leave the shared session name alone, with a regression test through `assign`.
- Decision: no automatic closing. An idle-looking session can hold background jobs or work the operator wants to come back to, the check cannot see either, and `rex session kill` ends every program irreversibly. Closing needs an explicit yes for a particular session id, a fresh eligibility check and the warning. The Step 2 and Step 23 offers are separate.

- [x] Move earlier-session selection into a tested read-only script

- [x] Fix packaged layout, session-scoped block reads and unresolved-project rows

- [x] Verify the missing jq error and prove that timeout fixtures actually stop early

PR #261 review clarified both setup failures and the jq installation command. The harness checks the missing-tool response and fails if a simulated hang reaches normal completion. All 47 cases passed.
