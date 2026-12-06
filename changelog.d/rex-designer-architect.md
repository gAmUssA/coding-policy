---
bump: minor
---
### Added

- **Rex designer and architect roles**. Both are read-only advisers seated before development (a spec report the developer brief cites) and after it (a verdict at the Step 14 gate). The designer judges web accessibility, responsive layout and states, and Apple Human Interface Guidelines for iOS. The architect judges integration contracts, ADRs, documentation and security, and `spawn` refuses one without `--model` or below the `high` effort floor. New templates `brief-designer.md` and `brief-architect.md`, the reference `references/advisory-roles.md` and [ADR 0041](docs/adr/0041-rex-designer-and-architect-roles.md). Proven by `AdvisoryRoleTest`, which fails with the spawn guards reverted.
