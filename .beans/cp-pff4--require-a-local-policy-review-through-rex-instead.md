---
# cp-pff4
title: Require a local policy review through Rex instead of the hosted Codex job
status: completed
type: task
priority: high
created_at: 2026-12-17T17:22:19Z
updated_at: 2026-12-17T17:34:28Z
---

Keep deterministic CI and require a fresh, independent policy verdict for the reviewed revision.

- [x] Switch the repository review workflow.
- [x] Validate review and delivery.

## Summary of Changes

Moved this repository to a single local Rex policy review. Preserved deterministic CI, hosted quality comments and consumer opt-in. Exercised Claude and Grok locally and verified watcher, poll and packaging contracts.
