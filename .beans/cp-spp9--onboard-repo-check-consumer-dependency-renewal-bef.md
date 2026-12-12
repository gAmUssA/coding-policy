---
# cp-spp9
title: 'onboard-repo: check consumer dependency renewal before claiming it'
status: completed
type: bug
priority: normal
tags:
    - daily-driver
created_at: 2026-12-12T02:27:07Z
updated_at: 2026-12-12T15:19:44Z
---

A newly installed policy reviewer should apply the consumer’s actual dependency controls.

## Evidence

- rule: dependency-management, Freshness. `rules/dependency-management.md:52-54` requires renewal for pinned dependencies. `skills/onboard-repo/templates/prompt.md:34-39` tells the reviewer every consumer has Renovate and a custom manager.
- `skills/onboard-repo/scaffold.sh:50-60` copies no Renovate config. `skills/onboard-repo/templates/review-codex.yml.md:48-66` introduces action and CLI pins. A new repo can get an exemption based on a fact true only in the producer.

## Acceptance

- [x] Replace the blanket exemption with a direction to inspect the consumer’s actual renewal configuration. Keep any producer-specific statement local.
- [x] Exercise an empty consumer and one with renewal coverage. The former must surface the gap. The latter should recognize the covered pins. Avoid installing another service as a side effect.

From the solo workflow review cp-lfkf at 23349d9.

A scratch git repository confirmed the mismatch. Running scaffold.sh created six files. The prompt at line 36 promised .github/renovate.json and that file was absent. A second run with --override returned no-op.

## Summary of Changes

Scaffolded two temporary consumers. The empty one lacked renewal for checkout, setup-node and the Codex CLI. The configured one had recommended action tracking and a matching custom npm capture for the actual version. Neither scaffold installed a scanner.
