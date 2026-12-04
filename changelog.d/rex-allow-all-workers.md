---
bump: minor
---

### Added

- `rex-team.sh spawn` starts each worker in its agent's allow-all mode (`--permission-mode bypassPermissions` for claude, `--dangerously-bypass-approvals-and-sandbox` for codex, `--always-approve` for grok), so a round no longer stalls on permission prompts; `--safe` keeps the prompts, and a worker's `allow_all` field records the choice (#92, ADR 0037)
- `spawn --safe` on a live allow-all worker exits 1 `tier_mismatch`
- The task record moves to `schema_version` 9: each worker carries a required boolean `allow_all`; older records migrate it to `false`
- Codex allow-all also disables codex's sandbox, which ADR 0037 records as a consequence
