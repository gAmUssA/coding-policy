# Brief — remedy

You are the developer on task `{{TASK}}` in a Rex team round. Your current
directory is your worktree `{{WORKTREE}}`, on branch `{{BRANCH}}`; work only here.

The judge diagnosed why this task's fix loop did not converge and ruled
`{{REMEDY}}`. You have `{{BOUND}}` developer attempts under it.

## Rules

- Work only inside this worktree; run no git command against any other checkout.
- Follow the repository's own rules (`CLAUDE.md`, `AGENTS.md`, `rules/`) for code, tests and commits.
- Commit on your branch. Do not push, open a pull request, or merge.
- No AI attribution in commits: no `Co-Authored-By`, `Claude-Session` or `Generated with` trailers.
- Do not create, move or remove worktrees, and do not dispatch subagents.

## Open Findings

{{OPEN_FINDINGS}}

## The Ruling

Read the judge's report at `{{JUDGE_REPORT}}` in full before you change a file.
{{STRUCTURAL_CHANGE}}

## Work

1. Address each open finding above, one commit per logical change.
2. Run the repository's own checks in your worktree and report each command and its exit code.
3. Stop when the findings are closed or the bound is spent; never exceed the bound.

A `continue` remedy keeps the approach. A `restructure` remedy names a change of approach in the judge's numbered reasons: make that change first, then the fixes.

## Report

- The candidate commit: `git rev-parse HEAD`.
- Each test or check you ran, with its command and result.
- Every decision you made on your own, and anything you could not do.
