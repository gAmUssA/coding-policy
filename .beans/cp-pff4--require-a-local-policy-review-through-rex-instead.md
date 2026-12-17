---
# cp-pff4
title: Require a local policy review through Rex instead of the hosted Codex job
status: completed
type: task
priority: high
created_at: 2026-12-17T17:22:19Z
updated_at: 2026-12-17T17:42:43Z
---

Keep deterministic CI and require a fresh, independent policy verdict for the reviewed revision.

- [x] Switch the repository review workflow.
- [x] Validate review and delivery.

## Summary of Changes

Moved this repository to a single local Rex policy review. Preserved deterministic CI, hosted quality comments and consumer opt-in. Exercised Claude and Grok locally and verified watcher, poll and packaging contracts.

See [ADR 0077](../docs/adr/0077-local-policy-review.md). A review found that an oversized blocking report could hide its findings. The prompt now states the budget and long blocks retain their first findings with a truncation notice. All 16 integration cases passed, including both policy sources and oversized packets. No workflow still uses the obsolete Tessl or Codex credential.

Supported an untracked ACR realization by reading only the managed policy block in the trusted installation. Checked the local installation and 18 integration cases, including exclusion of unrelated instruction text.

Enabled the Grok sandbox alongside its Read-only tool selection. Verified reading a synthetic packet in the sandbox. Use Claude when read isolation is uncertain.
