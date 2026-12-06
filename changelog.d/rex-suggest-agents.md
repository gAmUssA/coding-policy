---
bump: minor
---
### Added

- **`team suggest` ranks agent kinds so no kind is trusted twice**. For a role it lists the installed kinds that role admits, least used in the round first, rotating equal ones by task and role, never the developer's kind for a read-only role and never `pi`; `--avoid <agent>` skips an agent that is out of quota. `SKILL.md` Step 1 now tells the lead to take every `--agent` from it and to vary model and effort per role. Rounds were landing on Claude with codex in every other seat and the other kinds unused. [ADR 0043](docs/adr/0043-rex-suggests-agent-kinds.md). Proven by `SuggestTest`.
