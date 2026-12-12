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
- **Keep every precondition in the rule.** Keeps the text always loaded, but the rules cannot fit the limit.

## Decision

Trim every rule to its directives and link skill references for the detail, approved by the operator on 2026-12-12: each rule keeps its always-on directives; binding detail moves into `references/` files owned by the skill that runs it, and the rule links them.

- Binding detail means a carve-out's preconditions, publication forms and procedure mechanics. The rule names the exception, links the reference that holds its preconditions in full and states the default: absent a met precondition the rule applies unchanged.
- No requirement is weakened or dropped; moved text keeps its wording. Deleting a rule or changing what it means needs the operator.
- `rules/context-artifacts.md` Rules Are Prose now reads "Keep carve-out preconditions in full, in the rule or in the skill reference the rule links as binding".
- The target is at most about 22,000 bytes of rendered `AGENTS.md`, measured by realizing the package in a scratch project (`acr install` then `acr realize`), never by summing file sizes. Rules are trimmed one logical change per PR, largest first.
- A moved reference must resolve from an installed package: it sits under a skill directory the ACR manifest declares (`agent-plugin.yaml` now lists `release`, `onboard-repo` and `rex-teamlead`) and is linked by a path that works from a consumer checkout.
- `scripts/check-rules-budget.sh` and a per-rule byte test hold the result once the trim is done.

## Consequences

- Agents read the directives always and the detail when a skill or link sends them there. A requirement living only in a reference binds when its rule or skill points to it.
- Rules shrink to a list of directives; a reader wanting the reasoning follows the link.
- Later work must honor: add detail to a reference, never back into a rule; keep a carve-out's preconditions in full, in the rule that grants it or in the binding reference that rule links.
- The ACR publish switch (`ACR_PUBLISH`, [ADR 0065](0065-acr-publish-path-behind-a-switch.md)) stays off until a clean tagged dry run passes for both agents.
