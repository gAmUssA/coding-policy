---
# cp-z9bo
title: 'ACR: fit daily rules in the smallest supported agent context'
status: in-progress
type: task
priority: high
tags:
    - daily-driver
created_at: 2026-12-12T02:26:17Z
updated_at: 2026-12-12T05:08:40Z
parent: cp-7dfu
---

This is the cross-agent delivery constraint already identified in the publishing worktree, scoped here to the daily policy. Keep one authoritative policy.

## Evidence

- rule: context-artifacts, Rules Are Prose and Rule Frontmatter. `agent-plugin.yaml:8-157` declares 30 rules. Anchored frontmatter counts show 26 always-on files with 12,209 words (76,108 bytes). `scripts/check-rules-budget.sh:24-27` allows 95,000 bytes across all files. At 94,272 bytes it passes with only 728 bytes left.
- `acr validate . --json` passed. In a clean temporary clone tagged v3.7.0 locally, `acr publish . --dry-run --json` with ACR 0.14.0 exited 1 with `adapter_realization_failed`. Antigravity would receive 92,619 bytes in AGENTS.md against a 24,000-byte limit. See also the draft ADR 0064 on chore/drop-tessl-publish. Flipping only alwaysApply cannot meet that limit.
- `rules/ci-safety.md:54-68` carries publication details and `rules/agent-team-operation.md:23-49` carries team-only operations into solo work. `skills/rex-teamlead/SKILL.md:30-76` is a candidate for moving the command table into a linked reference under rule: skill-authoring, Keep Skills Compact.

## Acceptance

- [ ] Keep the everyday decisions and guardrails in a short entry point. Put role, publishing and stack-specific detail in shipped references with explicit triggers. Prove those paths resolve from a consumer checkout on each target before removing any inlined guidance.
- [ ] Measure the rendered instructions with existing project instructions present. Check the actual adapter limit alongside the source budget. Repeat the clean tagged dry run and report any remaining blockers.
- [ ] Exercise the same question, small fix, enabled reviewer and explicit team request across supported agents. Preserve safety, test and permission requirements when a host lacks native hooks. Fix stale native installation counts in `docs/codex-setup.md:10-11` (currently 3 skills and 8 handlers).

From the solo workflow review cp-lfkf at 23349d9.

Consumer path check under rule: skill-authoring, Typed Calls and Script References. In a scratch consumer after scaffolding, the bare skills/release/watch-pr-reviews.sh at skills/release/SKILL.md:90 did not exist relative to the app. The native Codex adapter maps .tessl/plugins paths at hooks/codex-session-start.sh:85-93. Verify the installed root is used for the bare release calls too. Keep git and gh operating in the consumer. Test resolution via the agent adapter before claiming a particular host fails.



## Decision 2026-12-12: option 1 (operator)
Binding detail and carve-out preconditions may live in skill references; the rule names the exception, links the reference and states the default (ADR 0066, context-artifacts amended).
- [x] ci-safety 7,390 -> 2,270 B; exceptions and mechanics in skills/release/references/ci-safety-details.md; skills declared in agent-plugin.yaml
- [ ] testing-standards, context-artifacts, dependency-management, skill-authoring, stateful-artifacts, error-handling, language-diagnostics, review-severity, script-delegation, then the rest
- [ ] guardrails (check-rules-budget, per-rule byte test, docs/codex-setup.md counts), scratch realize proof
