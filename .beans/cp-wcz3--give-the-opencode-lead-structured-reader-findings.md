---
# cp-wcz3
title: Give the OpenCode lead structured reader findings and one self-check
status: in-progress
type: feature
priority: normal
created_at: 2027-01-01T22:19:24Z
updated_at: 2027-01-01T22:22:46Z
---

Use the two existing readers and one lead. Keep solo unchanged. Compare assisted local proposals with the hardened driver from #287. Include the cancellation diagnostic and test follow-ups from both reviewers.

- [x] Preserve the original failure when cancellation races with exit and prove process cleanup.
- [x] Add structured reader evidence with confidence, including a counterexample or the next check.
- [x] Require one bounded lead verification on assisted proposals and keep human review and project checks authoritative.
- [ ] Benchmark identical scoped fixtures on both versions and report all outcomes.
- [ ] Verify the CLI, plugin and repository gates.
