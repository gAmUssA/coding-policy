---
# cp-9tgd
title: Run OpenCode with local helpers and an opt-in Go lead
status: completed
type: feature
priority: normal
created_at: 2027-01-01T20:06:27Z
updated_at: 2027-01-01T20:30:42Z
---

Track the Agent Bench study and make it repeatable in normal development.

- [x] Publish the benchmark evidence and feature request
- [x] Implement setup checks, local and subscription workflows
- [x] Document daily use, privacy and rollback
- [x] Exercise offline tests and live smoke checks


## Summary of Changes

Added the opencode-team consultation workflow and ADR 0083. Feature request #284 includes the original 45 attempts, the extra Kafka controls and a nine-attempt Kimi comparison. Verified ACR installation, OpenCode discovery, OAuth-only preflight, real solo, local team and Kimi patches, fixture tests and clean rollback. The benchmark uses tool-enabled fixture agents. The daily skill limits context to selected files and leaves checkout edits to the calling agent.
