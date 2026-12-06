# Native Launch-Readiness Checks Instead of the preflight.sh Dependency

## Status

accepted

## Date

2026-12-05

## Context

Issue #135 evaluated preflight.sh, an MIT CLI with 26 pre-deploy checks for web projects. Options: do nothing, scaffold the tool into consumer CI, or write a rule naming it as the gate. The operator has web projects and asked for the useful checks without the dependency.

Against adopting the tool: a single maintainer (314 of about 325 commits) on a project created 2025-12-06; a `curl | sh`, brew, npm or Docker install that needs consent on a machine and a pinned version with a renewal mechanism in CI; Docker reports `secrets` and `vulnerability` inconclusive, which must read as failure; and 18 of its 26 checks need a deployed URL a PR does not have.

## Decision

- `onboard-repo` scaffolds its own gate with `scaffold.sh --web`: `.github/workflows/launch-readiness.yml` and `.github/launch-readiness/check.sh`.
- The script scans a built web root at PR time with fixed patterns: document `lang`, viewport, title (errors); description, canonical, Open Graph, favicon, `robots.txt`, `sitemap.xml`, `404.html`, `console.log` (warnings); a `debugger` statement (error).
- Exit 0 on no error finding, 1 on an error finding, 2 when nothing could be scanned. A scan that read no document never passes.
- Checks for secrets, env parity and dependency audits stay with `rules/no-secrets.md` and `rules/dependency-management.md`. Checks needing a deployed site are out of scope.
- No new rule: a rule would restate a check list that changes with the site's stack.

## Consequences

- A web consumer gets a PR gate with no third-party binary, install consent or version renewal.
- The check list is ours to maintain; it covers a small subset of preflight.sh, and a markup a fixed pattern cannot read (a title set by script) reports missing, never passing.
- A post-deploy gate for `ssl`, headers and redirects is not built; a later ADR can add it if a consumer needs one.
- The check ideas follow preflight.sh's public checks page; no code is copied.
