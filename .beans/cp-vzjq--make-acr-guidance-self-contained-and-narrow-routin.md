---
# cp-vzjq
title: Make ACR guidance self-contained and narrow routine reads
status: completed
type: bug
priority: normal
created_at: 2026-12-24T23:54:23Z
updated_at: 2026-12-25T00:07:10Z
---

Track GitHub #270, #271 and #272.

- [x] Explain how to stop a Rex round with and without the native hook.
- [x] Remove consumer-local release ADR lookups and guard against regressions.
- [x] Limit the two binding reads to the cases that need them.
- [x] Verify the packaged guidance and tests.

## Summary of Changes

Made Rex stop checks explicit without a hook, removed consumer-local references to Coding Policy decisions, and narrowed the two binding reads. Added regression coverage for relative citations and allowed links. Verified rendered installs across six adapters in two compatible groups. Pinned diagnostics passed. All 58 suites passed across the main run and a clean onboarding rerun after removing an exported repo variable.
