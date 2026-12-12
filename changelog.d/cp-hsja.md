---
bump: minor
---
### Fixed
- Check the reviewed head, actual PR base and expected push runs for the merge commit before cleanup. Discover expected workflows from the merged YAML with Ruby’s standard library (ADR 0069). Distinguish PR-only workflows from a missing push run.
