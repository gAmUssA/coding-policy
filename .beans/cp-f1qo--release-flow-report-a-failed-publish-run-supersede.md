---
# cp-f1qo
title: 'release flow: report a failed publish run superseded by a queued successor'
status: scrapped
type: task
priority: low
created_at: 2026-12-10T10:09:15Z
updated_at: 2026-12-10T10:09:15Z
---

Follow-up for PR #213 (ADR 0057). skills/release Step 7 resolves the run by the PR's merge SHA; when a merge lands mid-run that run fails (check-gated-tip.sh) and its queued successor publishes both fragments, yet the skill reports the first as a failed release.

- [ ] Teach Step 7 to resolve the successor run and confirm the version from the registry
- [ ] Test the mid-run merge case in skills/release/tests

## Reasons for Scrapping

The premise went stale in the final design of PR #213: a merge landing mid-run no longer fails the publish run, because `push-release.sh` lands the release commit on the new tip from a throwaway worktree. The run that remains failed is the re-run of only the failed jobs after an earlier attempt pushed a release commit, and `skills/release` Step 7 correctly reports that run as failed.
