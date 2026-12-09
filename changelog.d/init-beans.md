---
bump: minor
---
### Changed

- **The repository tracks its work with beans** (ADR 0053). `.tesslignore` excludes `.beans/` and `.beans.yml`, so no bean ships in the plugin.
- **A backlog of `draft` or `todo` beans can be committed without code** (`rules/work-tracking.md`).
- **State files a third-party tool owns follow that tool's format** (`rules/stateful-artifacts.md`).
