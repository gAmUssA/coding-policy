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
- `scripts/check-gated-tip.sh` fails the `publish` job before it assembles when the remote tip is not the pinned SHA, so a merge, or a release commit an earlier attempt pushed, never meets a stale pin.
- `scripts/push-release.sh` no longer rebases. A rejected push fails the run with nothing pushed or published. Recovery is re-running ALL jobs, or dispatching the workflow, so the checks run on the new tip; re-running only the failed jobs reuses the old pin and fails again.
- This supersedes the clause of [ADR 0003](0003-version-on-merge.md) that rebases once when a merge lands meanwhile. Everything else it decided still holds.

## Consequences

- Every published version has its Rust checks run on the same tree in the same workflow run.
- A merge during a run fails that run, not the release: its queued successor publishes both fragments. `skills/release/SKILL.md` Step 7 resolves the run by the merge's own SHA and reports that failed run as a failed release, so the operator confirms the release through the successor run's registry evidence until the skill learns it (tracked in a bean).
- Each publish costs one macOS runner job, about seven minutes, before the Ubuntu job starts.
- `rust` and `publish` run on different machines; only the SHA connects them.
