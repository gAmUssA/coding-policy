---
# cp-mpml
title: 'onboard-repo: document sharedSkills: true for Antigravity ACR consumers'
status: completed
type: task
created_at: 2026-12-12T16:32:52Z
updated_at: 2026-12-12T16:32:52Z
---

acr realize refuses antigravity skills without sharedSkills: true in agents.yaml (found in the v3.15.4 consumer check). Add to onboarding docs. Also: resolve-publish-run.sh timed out on a 7-char SHA.

- [x] sharedSkills note: already documented in skills/onboard-repo/SKILL.md, README.md and docs/consumer-setup.md
- [x] Short-SHA resolver timeout: now rejected up front with exit 2

## Summary of Changes

The sharedSkills docs landed earlier with the ACR onboarding work. resolve-publish-run.sh now validates a full 40-hex head SHA, with a test that fails without it.
