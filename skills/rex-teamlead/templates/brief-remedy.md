# Brief — remedy

The judge diagnosed why this task's fix loop did not converge, and ruled
`{{REMEDY}}`. You have `{{BOUND}}` developer attempts under it.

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
