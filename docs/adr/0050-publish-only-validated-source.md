# Publish Only the Validated Source

## Status

accepted

## Date

2026-12-08

## Context

Issue [#191](https://github.com/gAmUssA/coding-policy/issues/191). ADR 0003 has
`scripts/push-release.sh` rebase the release commit once onto `main` when a merge lands
while the publish run validates. The published tree then holds that merge, which the run
never tested, while the merge's own fragment goes into the following version. Once the
team lead runs Rust built on the consumer's machine (ADR 0049), a merge that breaks the
crate could be published without a Rust check.

An earlier attempt, in PR #189, kept the rebase and added a check before `tessl plugin
publish` that refused a tree other than the validated commit plus its release commit.
When the incoming merge carried its own fragment, the rebased release commit reached
`main` but was never published, and the next run bumped past it: a version was skipped
and the publish failed. The check was dropped before merge.

Options considered:

- **Keep the rebase and check before publishing.** The release commit is already on
  `main` when the check refuses, which is the version skip above.
- **Rebase, then validate again.** It doubles the run on every race and still publishes
  a version whose fragments belong partly to the next merge.
- **Never rebase.** Push the release commit only as a fast-forward of the validated
  commit. When `main` has moved, push nothing: the run queued for the newer merge
  validates the new tip and assembles every pending fragment.

## Decision

Never rebase, and bind every job of a publish run to one commit.

- `publish.yml` reads the tip of `main` once (job `source`). Job `rust` checks out that
  commit on `macos-15` and runs `.github/actions/rust-checks`. Job `publish` checks out
  `main` and binds it with `scripts/bind-publish-source.sh`: `validated` when it is that
  commit; `released` when it is one commit on it that changes only the release paths, a
  re-run after this run's own push; `moved` otherwise, which releases nothing. It then
  runs lint, diagnostics and the suites, and assembles unless `moved`.
- `scripts/push-release.sh` commits `chore(release): <version>` on the validated commit
  and pushes it only as a fast-forward. When `main` has moved past the validated commit,
  it pushes nothing and answers `superseded`, exit 0. A push refused while `main` still
  sits at the validated commit is a failure, exit 1.
- `tessl plugin publish` runs only when `main` is not `moved` and an assembled release was
  pushed, or when no assembly happened and the committed version is still ahead of the
  registry.
- This supersedes ADR 0003's rebase-once push and its consequence that a published
  artifact can hold a merge its run did not test. The rest of ADR 0003 stands.

## Consequences

- The published tree is always a commit that passed lint, diagnostics, the suites and
  the macOS Rust checks, plus its release commit, which changes only the manifests'
  versions, `CHANGELOG.md` and the consumed fragments.
- No release commit reaches `main` without its run publishing it, so the race no longer
  skips a version. `scripts/tests/test_push_release.sh` runs a mid-run merge carrying its
  own fragment: nothing is pushed, and the next run publishes both fragments as one
  version contiguous with the last release.
- A publish that fails after the push is recovered by re-running the run. Re-running the
  failed job alone binds `main` as `released`; re-running all jobs validates the release
  commit itself. Either way no fragment is left and the committed version publishes
  (`scripts/tests/test_bind_publish_source.sh`).
- A superseded run ends green with its `Publish` step skipped, so the release skill's
  `publish-outcome.sh` reads that merge as `no_publication`. Its fragment ships with the
  next run; the merge that superseded it reports the publication.
- Every push to `main` now uses a macOS runner, which costs more minutes than Linux.
- A third merge that arrives while a run waits still cancels the waiting run, as ADR 0003
  records; the newest run assembles every pending fragment.
- The workflow change is proven only by the first publish runs after merge; the scripts
  it calls are proven by their harnesses.
