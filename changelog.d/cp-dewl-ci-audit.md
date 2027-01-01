---
bump: minor
---
### Added

- **Ask for a CI audit to find where a workflow spends time.** The new `ci-audit` skill compares GitHub Actions runs for one workflow and event, estimates the time that shortening a job could save and flags risks to test coverage. The collector reads metadata without pulling logs or modifying CI. See [ADR 0081](docs/adr/0081-on-demand-ci-audit.md).
