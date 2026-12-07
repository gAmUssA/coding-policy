---
bump: minor
---
### Added

- **Code comment hygiene rule**: comments an agent writes or edits must carry information absent from the code. The rule preserves intent and constraints, removes decorative and redundant narration, requires actionable TODOs, limits notes to two lines, and keeps cleanup from changing code. Required licensing notices retain their mandated text. Adapted from the comment-hygiene ideas in [miqdadbadjuber/anti-slop](https://github.com/miqdadbadjuber/anti-slop) (MIT), with original wording and the repository's rule format. Registered in the plugin manifest, README rules table, and maintainer imports.
