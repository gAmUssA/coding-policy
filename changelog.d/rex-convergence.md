---
bump: minor
---
### Changed

- **Rex combines review and testing into one repair decision.** The team shares acceptance criteria, verifies disputed findings once and reports progress to the operator. One repair is available by default and a second needs evidence. Further diagnosis requires an explicit request (ADR 0071).

### Fixed

- **Writer replacement preserves the repair budget.** Task records migrate to schema 16. Older tasks above the new limit remain exhausted and eligible for diagnosis. A stop blocks plain assignments too, and the board waits for current adviser approvals. Regression tests cover replacement, terminal stops, missing progress and adviser verdicts.
