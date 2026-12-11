---
bump: minor
---
### Added

- **`agent-plugin.yaml`, an ACR package manifest** (schema 2, `os: [darwin, linux]`): the 30 rules with their activation mapped from each rule's frontmatter, the three skills, and five hooks (session-start: `check-git-sync.sh`, `beans-prime.sh`, `rex-team-status.sh`; stop: `stop-handoff-hygiene.sh`, `rex-team-stop.sh`). `acr validate .` passes. Tessl is sunset; the version sync, tag and release steps follow in separate changes (bean `cp-7dfu`).

### Changed

- **`hooks/beans-prime.sh` is executable**, as ACR runs a hook directly and needs mode 0755 and a shebang.
