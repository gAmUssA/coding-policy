---
# cp-od6f
title: 'policy: route everyday requests from question to verified fix'
status: completed
type: feature
priority: normal
tags:
    - daily-driver
created_at: 2026-12-12T02:27:07Z
updated_at: 2026-12-12T06:30:25Z
---

“Where is this option parsed?” should get an answer. “Investigate why it resets and record findings” should leave a bean. “Fix it” in an owned repo should reach a verified merge without a second shipping prompt.

## Evidence

- rule: work-tracking, A Bean Per Task. `rules/work-tracking.md:10-21` and the verbatim guide from `hooks/beans-prime.sh:5-10` leave no distinction between a lookup and an investigation. `rules/response-clarity.md:25-29,36-40` asks for estimates and a user action even when the answer is complete.
- rule: sync-before-work, Sync Before Reading. `rules/sync-before-work.md:10-15` demands a fetch for each read, even for a local question. `hooks/check-git-sync.sh:277-285` already handles no origin. A successful session fetch can duplicate an immediate manual one.
- rule: ship-on-green, Green Gate Is the Approval. `rules/ship-on-green.md:9-12` decides a merge already underway. `skills/release/SKILL.md:10-11` triggers on shipping language. The plain fix request has no equally explicit handoff. `rules/boy-scout.md:16-18` can expand it into unrelated work.

## Acceptance

- [x] Add a short decision paragraph to existing guidance. A lookup needs no tracker write, estimate, follow-up chore or extra network round trip. Keep the freshness requirement for remote claims and new branches. Align the injected Beans instructions with the distinction.
- [x] Track substantial investigations in Beans repos when the request calls for diagnosis, reproducible evidence or durable findings. Reuse an existing bean. Record findings without launching release for an investigation.
- [x] Route an authorized change in an owned repo through focused verification and the existing release flow. Respect explicit local-only or review-only limits. Record unrelated defects without expanding the fix.
- [x] Use those three prompts as behavior checks in the same checkout. Verify changed paths, bean count and where the agent stops. No new skill or mode flag is needed.

From the solo workflow review cp-lfkf at 23349d9.

## Summary of Changes

Aligned the hook, daily rules and release trigger. Ran the three scenarios manually in one scratch checkout. A lookup left zero beans and a clean tree, diagnosis added one findings file, and a verified fix added only option.py and its bean. Checked the release handoff without publishing the fixture.

ADR 0068 supersedes ADR 0053 for tracking scope. The release skill now has explicit exits for restricted delivery.
