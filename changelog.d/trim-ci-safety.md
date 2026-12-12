---
bump: minor
---
### Changed

- **`rules/ci-safety.md` keeps only its directives**. The watch mechanics, publication forms, review-dismissal reasoning, branch-naming detail and the queued-checks diagnosis moved word for word into `skills/release/references/ci-safety-details.md`, which the release skill points to. The rule drops from 7,390 to 3,828 bytes and keeps every directive and both carve-outs' preconditions. `agent-plugin.yaml` now declares the three skills so their references ship in the ACR package (163 files, `acr validate` green). ADR 0066 records the approach, the first step of fitting the rules into ACR's 24 KB rendered limit.
