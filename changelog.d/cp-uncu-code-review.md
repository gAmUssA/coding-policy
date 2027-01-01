---
bump: minor
---
### Added

- **Request a code review in the current session.** The new `code-review` skill adapts [Eric Amodio's MIT-licensed workflow](https://github.com/eamodio/code-review-skill) for local changes, Git history, files, directories, PRs and MRs. It verifies candidate defects, checks trusted `REVIEW.md` instructions and reports locally unless the user explicitly requests action. Git fixtures and a read-only GitHub check exercised scope, filtering and comment anchors. See [ADR 0082](docs/adr/0082-portable-code-review.md).
