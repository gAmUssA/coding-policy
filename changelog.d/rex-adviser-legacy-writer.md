---
bump: patch
---
### Fixed

- **Rex adviser spawn refuses a legacy writer**. A schema-12 record could hold a writer with a branch under the role `design` or `architect`; `spawn` reconnected to it as the read-only adviser. It now exits 1 `role_taken` and names `down --role`, so no persisted field is reinterpreted. Proven by a regression test that fails with the check reverted. Closes #149.
