---
# cp-f1qo
title: 'release flow: report a failed publish run superseded by a queued successor'
status: todo
type: task
priority: low
created_at: 2026-12-10T10:09:15Z
updated_at: 2026-12-10T10:09:15Z
---

Follow-up for PR #213 (ADR 0057). skills/release Step 7 resolves the run by the PR's merge SHA; when a merge lands mid-run that run fails (check-gated-tip.sh) and its queued successor publishes both fragments, yet the skill reports the first as a failed release.

- [ ] Teach Step 7 to resolve the successor run and confirm the version from the registry
- [ ] Test the mid-run merge case in skills/release/tests
