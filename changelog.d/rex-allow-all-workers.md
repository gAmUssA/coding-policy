---
bump: minor
---

### Added

- `rex-team.sh spawn` starts each worker in its agent's allow-all mode (`--permission-mode bypassPermissions` for claude, `--dangerously-bypass-approvals-and-sandbox` for codex, `--always-approve` for grok), so a round no longer stalls on permission prompts; `--safe` keeps the prompts, and a worker's `allow_all` field records the choice (#92)
- `spawn --safe` on a live allow-all worker exits 1 `tier_mismatch`
