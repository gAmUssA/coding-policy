---
bump: major
---

### Removed

- Remove `herdr-teamlead`, `herdr-standup`, the Rex-to-Herdr adapter, Herdr session status and supervision hooks, trigger configuration and the Herdr-only trigger eval. Consumers lose Herdr dispatch, standup, saved-state commands and their report protocol; use `rex-teamlead` for team rounds, standup and saved attention. Existing consumer Herdr state is left untouched and is not imported into Rex.
- Remove Herdr environment and Python configuration, hook registrations and bootstrap/review-package policy exceptions. Only standalone work and Rex team rounds remain (ADR 0045).

### Changed

- Retain Rex worker protection against shared-checkout synchronization and worktree cleanup, including conservative portable SessionStart handling. Move live policy and documentation references to Rex and retarget routing, standup and release-gate evals. Use Rex's nonce and candidate report markers, reviewer `approve`/`changes-requested` verdicts and tester `pass`/`fail` verdicts.
- Bind the accepted-defect exception to Rex's recorded judge diagnosis. A `stop` ends its round; reduced shipped scope requires a separate operator-authorized plan.
