---
# cp-rhwn
title: Cover native hook citations and clarify response detail reads
status: completed
type: task
priority: normal
created_at: 2026-12-25T00:56:24Z
updated_at: 2026-12-25T00:59:01Z
---

Resolve GitHub #274 from the review of #273.

- [x] Cover shipped hooks and keep the checkout ADR fixture working.
- [x] Clarify when an agent needs to read the response detail.
- [x] Verify the guard rejects an unshipped hook citation and the current files pass.

## Summary of Changes

Replaced both checkout paths with Coding Policy ADR numbers. Extended the citation check to native hooks, omitting checkout tests. In an isolated fixture it caught both original hook references and passed with the fixes. All nine source checks and the session-start suite passed. Verified the short-answer rule and detail in a fresh ACR installation.
