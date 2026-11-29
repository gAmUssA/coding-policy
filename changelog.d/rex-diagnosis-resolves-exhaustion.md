---
bump: patch
---
### Fixed

- **A `diagnose` ruling resolves the `fix_exhausted` obligation it answers**. The obligation stayed open after a `continue` or `restructure` ruling and, because obligations deduplicate by kind and role, kept a later exhaustion from opening a new one. `diagnose` now resolves the writer's open `fix_exhausted` obligation in the same save and a later exhaustion opens a fresh one; Step 2 reads accordingly. Closes #108.
