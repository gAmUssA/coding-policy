---
bump: minor
---
### Added

- **Code comment hygiene rule**: explanatory comments an agent writes or edits must carry information absent from the code. The rule preserves intent and constraints, removes decorative and redundant narration, requires specific TODO tasks, limits notes to two lines, and keeps cleanup from changing code or tool directives. Contract documentation and legal notices may retain the text they need beyond two lines; this preserves script headers, docstrings, and comments required by other rules. TODOs may cite their tracking issues; fix history, version history, and reasoning chains stay excluded. Adapted from the comment-hygiene ideas in [miqdadbadjuber/anti-slop](https://github.com/miqdadbadjuber/anti-slop) (MIT), with original wording and the repository's rule format. Registered in the plugin manifest, README rules table, and maintainer imports.
