# Bound Rex repairs per task

## Status

accepted

## Date

2026-12-15

## Context

In cp-l3yf, ten of 27 tasks with verdicts had consecutive rejections. The tester found a real defect after other approvals on cp-ayrr. Dropping testing would lose that signal. Adding a judge to every repair would add another handoff. Counting only marked sends on a worker lets replacing it reset the limit.

## Decision

This supersedes the sequencing and allowance in ADRs 0020 and 0021, the automatic escalation and writer stop behavior in ADR 0023 and the board gate described by ADR 0058. Keep their other decisions, including delivery evidence, independent testing, explicit diagnosis checks and the board JSON interface.

- Share one scope. Dispatch testing before waiting for review. Collect current verdicts and send one repair brief. On recheck address the delta, remaining findings and any rebuttal. Escalate a sustained dispute once.
- Give a task one repair and one more with progress evidence. Count every writer assignment after the first. Preserve removed writers' counts under the task lock. A refused paste rolls back. An unconfirmed send counts.
- Only the operator requests further diagnosis. Preserve the existing verified remedy ladder for those requests. A stop blocks all writer assignments.
- Rexlead owns schema 16 and upgrades records in place. Migration preserves excess repairs already spent above the new allowance so diagnosis stays available without another automatic attempt. The board waits for applicable design and architecture approvals on the candidate. The hooks and board ship together with the owner.

## Consequences

Replacing a worker cannot buy extra attempts. The lead must distinguish evidence of progress from a repeated assertion. Some tasks will stop for a product decision earlier. Older records cannot recover removed dispatches. Update readers before reopening a migrated task with another installation.
