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

## Task

{{TASK_TEXT}}

## Open Findings

{{OPEN_FINDINGS}}

## The Ruling

Read the judge's report at `{{JUDGE_REPORT}}` in full before you change a file.
{{STRUCTURAL_CHANGE}}

## Work

1. Answer each open finding above, one commit per logical change.
2. Run the repository's own checks in your worktree and report each command and its exit code.
3. Stop when the findings are closed or the bound is spent; never exceed the bound.

A `continue` remedy keeps the approach. A `restructure` remedy names a change of approach in the judge's numbered reasons: make that change first, then the fixes.

## Acceptance evidence

- Use only the supplied criteria and scope. For each behavior change run the focused test before the fix and again after it. Report any unavailable proof and its limits.
- Make the smallest change that meets the criteria. Record unrelated work separately.
- On a repair, address each finding ID once. Reject an incorrect claim with a reproduction or a binding rule. A rejection leaves the finding open for its reviewer.

## Report

- Include a table with one row per criterion. Give the ID, test command, observed result before and after, and pass or unmet.
- On repairs include a second table with one row per finding ID. Mark fixed with commit and test evidence or rejected with reason and evidence.

- The candidate commit: `git rev-parse HEAD`.
- Each test or check you ran, with its command and result.
- Every decision you made on your own, and anything you could not do.
