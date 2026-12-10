# Publication Is Bound to the Rust-Validated Source

## Status

accepted

## Date

2026-12-10

## Context

`rust-macos` in `tests.yml` checks a pull request's head. After merge, `publish.yml` ran on Ubuntu, which skips the Cargo checks, and `scripts/push-release.sh` rebased the release commit onto a later `main` before publishing (#191). A merge that landed mid-run could therefore be published without a Rust check of the tree the registry received. An earlier guard, `scripts/check-publish-source.sh`, skipped a version and failed the publish when that merge carried its own fragment, and was dropped.

Options considered:

- Keep the PR gate alone. The merged tree is never checked together.
- Check before the push. A merge can still land after the check.
- Run the Rust checks in the publish run on a pinned SHA, publish exactly that SHA, and never rebase.

## Decision

- `publish.yml` gains a `rust` job on `macos-15` that checks out the tip of `main`, records its SHA and runs `.github/actions/rust-checks`.
- The `publish` job needs `rust` and checks out that SHA, so the tree that is assembled and published is the tree the checks ran on.
- `scripts/push-release.sh` no longer rebases. A rejected push fails the run with nothing pushed or published; the queued run, or a re-run, assembles from the new tip, where the unconsumed fragments still sit.

## Consequences

- Every published version has its Rust checks run on the same tree in the same workflow run.
- A merge during a run fails that run, not the release: its queued successor publishes both. `skills/release/publish-outcome.sh` reads the first run as failed, so the release flow resolves the later run before it reports.
- Each publish costs one macOS runner job, about seven minutes, before the Ubuntu job starts.
- `rust` and `publish` run on different machines; only the SHA connects them.
