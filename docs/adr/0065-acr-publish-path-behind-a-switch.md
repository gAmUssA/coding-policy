# ACR Publish Path Behind a Switch

## Status

accepted

## Date

2026-12-11

## Context

[ADR 0064](0064-stop-publishing-to-tessl.md) stopped publishing and left ACR as the next channel. ACR publishes from a `v*` tag on a clean checkout whose manifest version equals the tag, and its realization gate currently refuses the 30 rules: Antigravity truncates the root `AGENTS.md` above 24 KB and the rules total about 94 KB (bean cp-7dfu). A publish step wired on now would turn every release run red again.

A tag pushed with the workflow's `GITHUB_TOKEN` starts no workflow run, so a separate tag-triggered workflow cannot publish the release the assigning run pushes. ACR's reusable workflow also rejects non-tag refs.

Options considered:

- **Wire it on.** Every release fails the gate until the size problem is solved.
- **A separate tag-triggered workflow.** The tag must come from a user token, a manual step that creates an immutable artifact with none of the release gates.
- **Publish inside the assigning run, behind a switch.** One run owns assignment, tag and publication; the repository variable `ACR_PUBLISH` keeps it off until the gate passes.

## Decision

Publish inside `.github/workflows/publish.yml`, behind the repository variable `ACR_PUBLISH`. This supersedes ADR 0064.

- Carried forward from ADR 0064: Tessl publication stays stopped; `tests.yml` keeps `scripts/check-plugin-structure.sh` in place of the Tessl lint; the assembler does not read a registry; a repo with no publication channel assigns versions and publishes nothing, which is the state while the switch is off.

- While `ACR_PUBLISH` is not `true`, no ACR step runs and releases publish nowhere, as under ADR 0064.
- When it is `true`, a push run installs the pinned `acr` (`scripts/install-acr.sh`: release tarball, SHA-256 checked, version confirmed), then `scripts/publish-acr.sh` tags the checked-out release commit `v<version>` (annotated, the CHANGELOG section as notes), pushes the tag and runs `acr publish`. A dispatch run only validates (`acr publish` needs a pushed tag).
- A version at or below the highest published release (`skills/release/github-release-version.sh`) is not published again; a tag already at HEAD is reused, so re-running all jobs retries a failed publish.
- A release commit that landed on a newer tip than the gated source is not published; the run fails and asks for a re-run of all jobs, which gates and publishes the new tip. This keeps ADR 0057's rule that the published tree is the checked tree.
- The `Publish` step runs only when `scripts/publish-acr.sh --check` reports a version above the highest published release, so a merge that assigned nothing leaves it skipped.
- The step is named `Publish` so `skills/release/publish-outcome.sh` classifies the run; `skills/release` Step 7 and `rules/ci-safety.md` read the workflow-tagged release with `skills/release/verify-github-release.sh`.

## Consequences

- Turning ACR on is one variable once `acr publish --dry-run` accepts the package. Until then nothing about releases changes.
- An ACR release is immutable. A failed publish leaves its tag; the re-run reuses it, and a tag at another commit is refused.
- The pin `ACR_VERSION` is renewed by Renovate (`datasource=github-releases`). ACR is pre-alpha; a CLI change can break the step, which stays off until enabled.
- Later work must honor: resolve the 24 KB limit before enabling the switch (bean cp-7dfu), and restore the rexlead source bundle (ADR 0060) if an ACR install omits Rust sources.
