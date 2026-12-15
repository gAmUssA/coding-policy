---
# cp-l1gm
title: Add on-demand dashboard design guidance
status: completed
type: feature
priority: normal
created_at: 2026-12-15T15:42:32Z
updated_at: 2026-12-15T15:46:02Z
---

Add practical dashboard design principles for occasional design, implementation and review work. Source suggested by the operator: https://github.com/dastoyan/skills/blob/b7e24143cbcdadf09e0888892e934e7efbbf3806/design-dashboards/references/dashboard-design-principles.md

- [x] Write scoped guidance with a concrete validation example.
- [x] Register the guidance and document how to use it.
- [x] Verify discovery, packaging and scope across supported agents.

## Summary of Changes

Added the design-dashboards skill, a local guide adapted from Stoyan Stoitsev with the MIT notice, and a rollout example with fresh and stale readings. Verified the skill path, adapted reference and notice in five ACR 0.14.0 layouts. Codex package checks passed. No changes to always-on rules or hooks. Tested installation and routing metadata without live model evaluations.
