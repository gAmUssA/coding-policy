# Keeping a Rex round in scope

## One brief for all roles

Use the same `{{TASK_TEXT}}` in every brief, including consults and repairs. Include the requested outcome, numbered observable criteria (C1, C2), exclusions and delivery limit. Derive these from the request and binding repository rules. Resolve a material ambiguity once with the operator. Keep the scope fixed unless the operator changes it.

On a repair append the previous candidate, open finding IDs, original reports and developer responses. Preserve that context in a handoff note. Give a replacement worker the same brief and the remaining budget from `status`. Never start another task to reset a limit.

## One decision per candidate

- Read every report in full, including advisory feedback. Keep each source and its classification.
- Require a blocker to name a failed criterion, a regression introduced by the change or a binding rule, with a reproducer or concrete evidence. Ask the originating reviewer once for missing evidence. Never downgrade an existing blocker yourself.
- If the operator enabled decision advice and two reports on this candidate remain ambiguous after matching IDs and evidence, consult this procedure once before grouping them.

  ```text
  skills/rex-teamlead/references/decision-advice.md
  ```

- Assign stable IDs (F1, F2). Group duplicate symptoms only when the same failing behavior, conditions and smallest fix cover them. Keep each source's text verbatim under that ID. A group closes only when every blocking source clears it.
- Keep unrelated improvements outside this change. Record them in a follow-up bean where enabled. Carry advisories to release. A disputed blocker stays open under `rules/review-severity.md`.
- For a rejected finding, give the originating review role the rebuttal and evidence once. Require withdrawal or a specific counterexample. If the reviewer maintains the objection, present both claims and a recommendation to the operator. Pause implementation. Never send the dispute back for another rewrite.
- On a changed candidate each required role verifies its open findings and the delta from the previous candidate, including affected callers and regressions. Keep all required checks and fresh verdicts on this tip. A new idea about unchanged code cannot expand the task.
- Report a single update when the decision changes. Include criteria met, repair count and limit, open IDs, deferred scope, next action and any decision needed. A worker transition alone needs no extra update.

## Review wait limit

For each reviewer and tester assignment, announce a budget of two default `wait` calls before the first wait. The worker can keep running after the lead stops waiting. Run each wait in the background and yield. A timeout consumes one call, never a repair or an approval.

On the first timeout report the role, candidate and remaining wait. Wait once more for that same assignment. On a second timeout, check `status` for a just-delivered report. If present, verify its verdict as usual. Otherwise report the pending role and candidate, stow a handoff with the exhausted wait count and next verification step, and stop without release. Keep the worker and worktree. On resume check for delivery first. Only an explicit operator request can extend an exhausted wait.

## Repair budget

Read `status` before sending a writer another brief. All writer seats share the task's `fix_rounds` and `fix_allowance`. A new writer's first assignment can be a repair.

1. The initial task brief is free. A refused paste consumes nothing. A possibly delivered assignment counts. Confirm uncertain delivery before any resend.
2. After the initial brief, combine the remaining blockers into one minimal repair through Step 7 with `--fix`. Include all sources and a test for each. Check and candidate corrections and stall resends count too.
3. After one repair, require evidence of progress, a reproducible remaining failure and unchanged scope. Supply `--progress` with the proof of what changed and what still fails. The runtime checks presence. The lead checks the evidence. A repeated claim without progress, disputed requirement or wider scope goes to the operator once. Stop implementation and preserve the work.
4. At the limit, report the smallest unresolved decision. Stop before sending another brief. Never treat a limit as approval. Only an explicit request for diagnosis on an exhausted task enters Step 21. Each diagnosis requires a fresh request. Otherwise stow the evidence and finish without release, or close through Steps 22 and 23 without release if the operator ends the round.
5. A recorded stop forbids all writer assignments. An explicitly requested non-stop remedy permits only its recorded bound. Recheck progress before every additional repair. Never renew it automatically.

If reports conflict, ask for a decision only when the conflict affects the outcome. Preserve the candidate and original reports. An operator reclassification needs the approval record from Step 20. Rerun the decision on this same tip after the answer. Any new commit returns to Step 9.
