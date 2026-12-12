---
bump: minor
---
### Added

- **Rules-only `agent-plugin.yaml`**. The 30 rules, with their activation, are declared for the ACR registry. `acr validate .` reports the package valid. Skills and hooks stay out until each stops assuming Tessl. ADR 0063 records the staged move from Tessl to ACR.
