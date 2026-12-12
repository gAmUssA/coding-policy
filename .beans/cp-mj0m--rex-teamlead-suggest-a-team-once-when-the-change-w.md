---
# cp-mj0m
title: 'rex-teamlead: suggest a team once when the change warrants it'
status: completed
type: feature
priority: normal
tags:
    - daily-driver
created_at: 2026-12-12T02:27:07Z
updated_at: 2026-12-12T06:14:47Z
---

Keep the solo path fast. Make independent review discoverable when it can help.

## Evidence

- rule: agent-team-operation, Two Modes. `rules/agent-team-operation.md:10-21` correctly requires an explicit request. `skills/rex-teamlead/SKILL.md:78-84` exits without one. Risk signals at lines 242-253 only affect an existing round. The command named suggest chooses an agent for a role after a round opens.
- The skill description at `skills/rex-teamlead/SKILL.md:3-9` highlights two roles. Steps 17-24 at lines 478-625 also require a tester, retrospective and release on the successful path. A full round is a significant choice.

## Acceptance

- [x] Reuse existing cross-boundary and security signals to offer one short, reasoned suggestion for a risky change such as an incompatible API migration. Keep ordinary fixes silent. No automatic dispatch or inference from being inside Rex.
- [x] State the cost of accepting in plain terms, including independent tests and release. Respect explicit task limits. Without a team request, continue standalone where authorized and preserve checks.
- [x] Check a small fix, a risky migration, an explicit team request and an unavailable Rex host. Preserve the existing worker and authority rules. No new risk scoring system.

From the solo workflow review cp-lfkf at 23349d9.

## Summary of Changes

Added the one-time offer and explicit opt-in rule, explained round costs, and guarded the release step. Walked through ordinary, incompatible migration, requested and unavailable scenarios against the five installed instruction sets. No live team was dispatched.

Followed up on #247 by resolving brief templates from the installed Rex skill, keeping shared path guidance in the always-on file hygiene rule and splitting combined authoring directives.
