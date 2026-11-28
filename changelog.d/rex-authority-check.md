---
bump: minor
---
### Added

- **`rex-teamlead` authority check**. `team authority --task` reports whether the operator owns the repository (their namespace, or an organization they administer; write permission never decides) from the `origin` push URL and `gh`; a missing remote, a missing or logged-out `gh` and an unanswered API are errors, never a verdict. The skill gains Step 3, which proceeds on `authorized: true`, or on `authorized: false` only with a permission source `rules/external-repo-contributions.md` recognizes, and stops on every error. Every later step moves by one. See [ADR 0022](docs/adr/0022-rex-authority-check.md), slice 3 of [ADR 0019](docs/adr/0019-rex-teamlead-herdr-parity-roadmap.md).
