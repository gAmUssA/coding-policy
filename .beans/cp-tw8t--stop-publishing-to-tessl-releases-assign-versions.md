---
# cp-tw8t
title: stop publishing to Tessl; releases assign versions only
status: completed
type: task
priority: normal
created_at: 2026-12-12T01:22:11Z
updated_at: 2026-12-16T05:31:39Z
---

Operator: drop Tessl (2026-12-11, 'drop Tessl'). Remove the Tessl publish and lint steps from publish.yml and tests.yml, the registry lookup from assemble-release.sh, the Tessl publication form from rules/ci-safety.md and skills/release Step 7, and the Tessl-only release scripts. ACR publication follows in cp-7dfu.

- [x] publish.yml, tests.yml, assemble-release.sh and tests, publish-plugin.sh removal
- [x] ADR 0064 and changelog fragment
- [x] replace tessl lint with scripts/check-plugin-structure.sh (+tests); release skill channel predicate; ADR 0064 supersedes 0060 and 0063
- [x] gates, PR, release

Tessl-only release scripts (capture-registry-baseline, registry-version, verify-publish-landed, verify-moderation-cleared) stay: ci-safety and release keep the Tessl form for other plugin repos.

## Summary of Changes

[PR #240](https://github.com/gAmUssA/coding-policy/pull/240) passed checks and merged as a44b392. Release commit d9fcf01 assigned 3.8.0 without publishing to Tessl. Other repositories retain their release helpers.
