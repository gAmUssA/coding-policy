---
bump: minor
---
### Changed

- **`rules/ci-safety.md` points to a release reference for its exceptions and mechanics**. The preconditions of both exceptions, the publication forms, the review-trigger rules and the queued-checks diagnosis moved word for word into `skills/release/references/ci-safety-details.md`; the rule keeps every directive, names each exception and states the default. `rules/context-artifacts.md` now allows carve-out preconditions in a skill reference the rule links as binding. `agent-plugin.yaml` declares the three skills so references ship. The rule drops from 7,390 to 2,270 bytes. ADR 0066 records the approach, the first step of fitting the rules into ACR's 24 KB rendered limit.
