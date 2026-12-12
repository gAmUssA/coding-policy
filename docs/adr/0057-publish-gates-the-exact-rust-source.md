# Publication Is Bound to the Rust-Validated Source

## Status

superseded by 0064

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
- `scripts/check-gated-tip.sh` fails the `publish` job before it assembles when a `chore(release):` commit already sits between the pinned SHA and the remote tip, as after a re-run of only the failed jobs. Recovery is re-running ALL jobs of the original push run, so the checks run on the new tip.
- Only a `push` run pushes a release commit or publishes, which keeps every publication bound to its push event and merge commit. A `workflow_dispatch` is a dry run that pins its own branch, in its own concurrency group, so a change to this workflow can run end to end before it merges.
- `scripts/push-release.sh` no longer rebases the runner checkout. A rejected push cherry-picks the release commit onto the new tip in a throwaway worktree and pushes from there, so the working tree the registry receives stays the gated source and `main` still records the release. A conflict fails with nothing pushed.
- This supersedes the clause of [ADR 0003](0003-version-on-merge.md) that rebases once when a merge lands meanwhile. Everything else it decided still holds.

## Consequences

- Every published version has its Rust checks run on the same tree in the same workflow run.
- A merge during a run no longer fails it: the release commit lands above the merge, and the merge's fragment is assembled into the next version by the queued run.
- Each publish costs one macOS runner job, about seven minutes, before the Ubuntu job starts.
- `rust` and `publish` run on different machines; only the SHA connects them.
- A merge that edits a release file (a manifest or `CHANGELOG.md`) conflicts with the release commit: the run fails with nothing published and a full re-run recovers.
