# Rules Carry Directives, References Carry Detail

## Status

accepted

## Date

2026-12-11

## Context

ACR renders every rule into the root `AGENTS.md`, and its publish gate always realizes the package for Codex and Antigravity. Antigravity truncates that file above 24,000 bytes; the 30 rules render to 92,619 bytes (`acr publish --dry-run`, ACR 0.14.0), and the gate refuses the package ([ADR 0063](0063-acr-replaces-tessl-distribution.md), bean cp-z9bo). The gate has no per-agent opt-out, and asking ACR to add one is ruled out. A reference package fits the limit with 27 rules and about 24 KB.

Options considered:

- **Publish a core subset.** Drops requirements for every ACR user.
- **Trim every rule to its directives and move the rest into skill references.** Keeps every requirement, loses only the always-loaded explanation.
- **Merge small rules.** Fewer files, but changes what a rule means.

## Decision

Each rule keeps only its always-on directives: what to do, when, and every MUST and NEVER, with carve-out preconditions in full. Rationale, mechanics, examples, tables and procedures move into `references/` files owned by the skill that runs them, linked from the rule.

- A moved sentence keeps its wording; no requirement is weakened or dropped. Deleting a rule or changing what it means needs the operator.
- The target is at most about 22,000 bytes of rendered `AGENTS.md`, measured by the gate (`acr publish . --dry-run --json` from a clean tagged checkout), never by summing file sizes. Rules are trimmed one logical change per PR, largest first.
- A moved reference must resolve from an installed package: it sits under a skill directory the ACR manifest declares (`agent-plugin.yaml` now lists `release`, `onboard-repo` and `rex-teamlead`; ADR 0063 had them join one at a time) and is linked by a path that works from a consumer checkout.
- `scripts/check-rules-budget.sh` and a per-rule byte test hold the result once the trim is done.

## Consequences

- Agents read the directives always and the detail when a skill or link sends them there. A requirement living only in a reference binds when its rule or skill points to it.
- Rules shrink to a list of directives; a reader wanting the reasoning follows the link.
- Later work must honor: add detail to a reference, never back into a rule; keep a carve-out's preconditions in the rule that grants it.
- The ACR publish switch (`ACR_PUBLISH`, [ADR 0065](0065-acr-publish-path-behind-a-switch.md)) stays off until a clean tagged dry run passes for both agents.
