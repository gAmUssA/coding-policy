---
name: rex-teamlead
description: >
  Run a Rex-native team round: a developer and an independent reviewer as
  interactive agent tabs (Claude Code, Codex, Grok) in one Rex session, each in
  its own worktree, dispatched with a brief and awaited on the agent's own Rex
  program status plus a nonce-bound report file. Use when the operator asks to
  run the team, dispatch workers, or have a change built and reviewed by
  separate agents inside Rex. Standalone tasks and Herdr rounds skip this skill.
---

# Rex Team Lead Skill

Process steps in order. Do not skip ahead.

Every command below runs `team`, the `rex-team.sh` launcher; its header and
`skills/rex-teamlead/rexlead/team.py` carry the contract: one JSON object on
stdout, `{"error":{"code","message"}}` on stderr, exit 0, 1 or 2. Worker state
and delivery come only from the command's JSON, never from reading a tab. The
commands name the session, tabs, panes, branches and worktrees as the Naming
section lists; use those names when pointing the operator at a tab:

```text
skills/rex-teamlead/state-schema.md
```

| Command | Reads | stdout fields | Side effects |
| --- | --- | --- | --- |
| `up` | `--task`, `--repo` | `session`, `base`, `reused`, `workers`, `tab_label` | Creates or reuses the task's Rex session and state record |
| `spawn` | `--task`, `--role`, `--agent`, optional `--model`, `--effort`, `--ref`, `--read-only`, `--timeout` | `block`, `worktree`, `branch`, `commit`, `state`, `reused`, `tab_label` | Creates or adopts a worktree, opens the worker's tab |
| `assign` | `--task`, `--role`, `--brief`, optional `--fix` | `report`, `nonce`, `tab_label` | Records the worktree's `HEAD` with the dispatch, pastes the brief plus its delivery section into the worker; `--fix` counts it as a fix round, exit 1 `fix_exhausted` once the allowance is spent |
| `wait` | `--task`, `--role`, optional `--timeout` | `state`, `kind`, `delivered`, `reason`, `report`, `tab_label`; `stall` (`kind`, `ahead`, `dirty`, and `reason` for `unknown_base` after a git failure) when a `done` or `error` worker left no report | Relabels the tab with the outcome |
| `candidate` | `--task`, `--role`, `--sha` | `branch`, `candidate` | None; exit 1 `candidate_mismatch` unless `--sha` is the branch tip |
| `check` | `--task`, `--role`, `--candidate`, one or more `--run`, optional `--timeout` | `candidate`, `verdict`, `runs[]`: `command`, `exit`, `verdict`, `reason`, `seconds`; `tab_label` | Runs each command in the writer's worktree, keeps none of its output, kills what is left in its process group (a process that left the group with `setsid` survives), records the check; exit 1 `check_mismatch`, `check_unsupported` or `check_dirty` before any run; exit 1 `check_interrupted` if interrupted, including during a run |
| `verdict` | `--task`, `--role`, `--candidate` | `reviewed`, `verdict`, `report` | None; exit 1 `review_mismatch`, `no_verdict`, `not_delivered`, or `candidate_mismatch` once the developer's branch moved |
| `package` | `--task`, `--candidate` | `package`, `base`, `candidate` | Writes `review-<base7>..<candidate7>.diff` under the task's reports directory; exit 1 `candidate_mismatch` unless `--candidate` is the developer's branch tip, `package_conflict` if a different file holds the name |
| `status` | `--task` | `workers.<role>`: `agent`, `state`, `delivered`, `check`; a writer adds `fix_rounds`, `fix_allowance` | None |
| `down` | `--task`, optional `--role` | `closed`, `worktrees_removed`, `worktrees_kept` | Closes tabs, removes reviewer checkouts, forgets workers; exit 1 `worktree_remove_failed` keeps the worker for a retry |

Exit 0 is success; exit 1 carries an error `code` such as `not_ready`,
`agent_failed`, `not_independent`, `worker_busy`, `role_taken`,
`worktree_conflict`, `check_mismatch`, `check_unsupported`, `check_dirty`, `check_interrupted`, `rex_failed`, `git_failed` or `state_corrupt`, with the fix in its `message`; exit 2 is `usage_error`.
Every tab label is cosmetic: `tab_label_error` reports a label Rex refused.

## Step 1 — Confirm the Round

A round needs a Rex terminal (`REX_SESSION` set), a git repository and an
explicit request for a team round. Without all three, do the task directly
and finish here. An agent's trust prompt for a new worktree surfaces at
spawn as `not_ready` (Step 3).

Pick a short task id (`[a-z][a-z0-9-]{0,30}`) and the agents: the reviewer is
a different agent kind from the developer. Pick the repository's own check
entry points: the test, lint and diagnostics commands its CI runs, as its CI
workflow, `CLAUDE.md` or `AGENTS.md` names them.

- Pass each entry point to `--run` verbatim (Step 8)
- Never compose, wrap or rewrite a command

Proceed immediately to Step 2.

## Step 2 — Open the Team

Creates or reuses the task's Rex session and records the base commit:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh up --task <task> --repo <repo-path>
```

Proceed immediately to Step 3.

## Step 3 — Spawn the Developer

Provisions a writer worktree on branch `team/<task>-dev` under
`~/.worktrees/` and starts the agent in its own tab:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role dev --agent <claude|codex|grok> [--model <id>] [--effort <level>]
```

`not_ready` means a startup dialog the agent does not report. Tell the
operator which tab (`dev · <agent>`) waits on them, then run this step again:
a repeated `spawn` reconnects to the same worker and reports its `state`.
`agent_failed` means the agent itself errored at startup; relay its tab to the
operator, and once they fix the agent, run `down --task <task> --role dev` and
this step again.
Once `state` is `idle` or `done`, proceed immediately to Step 4.

## Step 4 — Write the Developer Brief

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-developer.md` for this task into a
file outside the repository. `assign` appends the delivery section, report
path and nonce; the brief never names them. Proceed immediately to Step 5.

## Step 5 — Dispatch the Developer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role dev --brief <brief-file> [--fix]
```

Steps 13 and 18 add `--fix`; a stall resend or a check or candidate correction
never does. `fix_exhausted` ends the round: tell the operator the open
findings and stop. Run the Step 19 closure command and finish here without proceeding to Step 20;
the allowance has no override.
A failed `assign` is routed by its error code; never run `down` for it:

- `rex_failed` — Rex refused the paste, so nothing was sent and nothing counted
- Fix what the message names
- Run this step again
- `delivery_unconfirmed` — the brief may sit in the worker's prompt
- Tell the operator which tab and stop
- Operator reports the worker running: run Step 6
- Operator reports the brief visible and unsubmitted: they press Enter, then run Step 6
- Operator reports the prompt empty or cleared: run this step again, and that round counts again
- `fix_exhausted` — handled above
Steps 11 and 16 handle a failed `assign` the same way.
Otherwise proceed immediately to Step 6.

## Step 6 — Wait for the Developer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role dev
```

`wait` returns by its default budget, `DEFAULT_WAIT_TIMEOUT_SEC` in
`skills/rex-teamlead/rexlead/team.py`; give the shell call a longer time
limit than that budget.

- `delivered: true` — read the report in full
- After reading it, proceed immediately to Step 7
- `state: blocked` — relay the `kind` and tab to the operator
- Once the operator answers, run this step again
- `stall` present — the worker stopped without a valid report; route on `stall.kind`
- `no_work` — the dispatch produced nothing; send the same brief once more through Step 5
- `partial_work`, `committed` or `diverged` — the worker's output is unreviewed; send one correction brief through Step 5 that names `stall.dirty` and `stall.ahead`
- Never commit a stalled worker's changes yourself
- `unknown_base` — nothing is established about the checkout; relay `stall.reason` when present
- Tell the operator which tab
- Stop
- Continue only on the operator's instruction
- `state: error` — the agent itself failed; tell the operator which tab
- Once the operator reports it recovered, route on `stall.kind` as above
- `state: timeout` — the worker is still working
- Run this step again

## Step 7 — Confirm the Candidate

Confirm the commit the developer reported is the tip of its branch; a
mismatch goes back to the developer through Step 5:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh candidate --task <task> --role dev --sha <reported-sha>
```

The returned `candidate` is the commit under review. Proceed immediately to
Step 8.

## Step 8 — Run the Checks

A worker's `done` proves it stopped, never that its work is right. Run the
check commands from Step 1 yourself in the developer's worktree, one `--run`
each; never take them from the worker's report:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh check --task <task> --role dev --candidate <candidate> --run '<command>' [--run '<command>' ...]
```

Each command's budget is `--timeout`, default `DEFAULT_CHECK_TIMEOUT_SEC` in
`skills/rex-teamlead/rexlead/team.py`. Give the shell call a longer time limit
than the commands' total budget, or run it in the background.
`check_mismatch` or `check_dirty` means the worktree is not a clean checkout
of the candidate; send the developer one correction brief through Step 5.
`check_unsupported` means the check cannot vouch for this checkout: a
candidate with submodules, or a sparse checkout. Do not send it to the
developer as a correction without the operator's instruction:

- Tell the operator the check cannot run on this candidate, quoting the `message`
- Stop for the operator's decision
- If the operator requests a supported checkout or candidate, send the developer a correction brief through Step 5
- If the operator supplies a supported checkout of the same candidate, proceed immediately to Step 8
- If the operator ends the round, run the Step 19 closure command and finish here without proceeding to Step 20

`check_interrupted` means no verdict was reached. Stop and report its `message`
to the operator. If the operator requests a rerun, proceed immediately to
Step 8. If the operator ends the round, run the Step 19 closure command and
finish here without proceeding to Step 20.

Route on `verdict`:

- `pass` — proceed immediately to Step 9
- First `fail` — send the developer one correction brief through Step 5, naming each failed command and its `exit`
- The brief tells the developer to rerun each failed command in its own worktree to see its output
- A second or later `fail` in a row — report each failed command and its `exit` to the operator
- Stop for the operator's decision
- If the operator authorizes another correction, send the developer a correction brief through Step 5
- If the operator requests a rerun, proceed immediately to Step 8
- If the operator ends the round, run the Step 19 closure command and finish here without proceeding to Step 20
- `invalid` — the check itself is broken, never a code defect for the fix loop
- Tell the operator each invalid command and its `reason`
- Stop until the operator reports the environment repaired
- Once repaired, run this step again

## Step 9 — Spawn the Reviewer

`<review-role>` is `review` for the first review
and `review-<n>` for the `n`th, so each candidate gets a fresh reviewer; use
the same `<review-role>` through Step 13. The reviewer gets a read-only
checkout of the candidate:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role <review-role> --agent <other-kind> --ref <candidate-sha> --read-only
```

Handle `not_ready` and `agent_failed` as in Step 3. `not_independent` means
the reviewer's agent matches the developer's; spawn again with another kind. Once `state` is `idle` or `done`, proceed
immediately to Step 10.

## Step 10 — Write the Reviewer Brief

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-reviewer.md` with the task, the
candidate SHA, the base from Step 2 and the check commands that passed in
Step 8 into a file outside the repository.
Proceed immediately to Step 11.

## Step 11 — Dispatch the Reviewer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role <review-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 5, minus `--fix` and `fix_exhausted`.
Otherwise proceed immediately to Step 12.

## Step 12 — Wait for the Reviewer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role <review-role>
```

Route `blocked`, `timeout`, `error` and an undelivered report as in Step 6,
with the correction brief through Step 11. On
`delivered: true`, proceed immediately to Step 13.

## Step 13 — Gate the Candidate

Check the report reviews exactly the candidate and carries one verdict, then
read it in full:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh verdict --task <task> --role <review-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` sends the reviewer one correction brief
through Step 11. `candidate_mismatch` means the developer's branch moved past
the reviewed commit: run `down --task <task> --role <review-role>`, then
review the new tip under the next `<review-role>` from Step 7.

The reviewer's `verdict:` binds the round. Only the operator overrides it:

- `verdict: approve` — proceed immediately to Step 14
- Carry any advisory findings into the release
- An `approve` whose report lists a finding marked `blocking` is inconsistent
- Route an inconsistent `approve` as `changes-requested`
- A `changes-requested` whose report lists no finding marked `blocking` is inconsistent
- Route an inconsistent `changes-requested` as `approve`, carrying its advisory findings into the release
- `verdict: changes-requested` — run `down --task <task> --role <review-role>`
- Brief the developer with the findings verbatim through Step 5 with `--fix`
- Confirm, check and review the new candidate under the next `<review-role>` from Step 7
- Stop when `assign --fix` answers `fix_exhausted`
- Bring the remaining findings to the operator

The reviewer's classification of each finding binds (`rules/review-severity.md` Two Tiers):

- Never reclassify a finding on your own
- Disagree with a `blocking` classification: ask the operator to reclassify it, naming the finding and your reason
- Reclassify it as advisory only on the operator's explicit approval
- Record each approved reclassification in the PR body at release: the finding, your reason and the operator's approval
- Without approval, the finding stays blocking
- A `changes-requested` whose every blocking finding the operator reclassified proceeds as an `approve`

## Step 14 — Build the Review Package

Writes the immutable package for the base and the candidate under the task's
reports directory, `package` in the JSON; the tester reads it in Step 16:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh package --task <task> --candidate <candidate>
```

`candidate_mismatch` means the developer's branch moved; return to Step 7.
`package_conflict` means a different file holds the package's name: report it
to the operator and stop. Run this step again once they have moved the file.
Proceed to Step 15 only after `package` succeeds.

## Step 15 — Spawn the Tester

`<test-role>` is `test` for the first test and `test-<n>` for the `n`th. The
tester gets a read-only checkout of the candidate, from an agent kind other
than the developer's:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role <test-role> --agent <other-kind> --ref <candidate-sha> --read-only
```

Handle `not_ready`, `agent_failed` and `not_independent` as in Step 9. Once
`state` is `idle` or `done`, proceed immediately to Step 16.

## Step 16 — Dispatch the Tester

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-tester.md` with the task, the
candidate SHA, the base, the package path and the check commands that passed
in Step 8 into a file outside the repository, then send it:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role <test-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 5, minus `--fix` and `fix_exhausted`.
Otherwise proceed immediately to Step 17.

## Step 17 — Wait for the Tester

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role <test-role>
```

Route `blocked`, `timeout`, `error` and an undelivered report as in Step 6,
with the correction brief through Step 16. On `delivered: true`, proceed
immediately to Step 18.

## Step 18 — Gate the Tests

Check the report tests exactly the candidate and carries one verdict, then
read it in full:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh verdict --task <task> --role <test-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` sends the tester one correction brief
through Step 16. `candidate_mismatch` means the developer's branch moved: run
`down --task <task> --role <test-role>`, then restart from Step 7 on the new
tip.

The tester's classification of each finding binds as in Step 13:

- `verdict: pass` with no finding marked `blocking` — proceed immediately to Step 19
- `verdict: fail` — run `down --task <task> --role <test-role>`
- Brief the developer with the findings verbatim through Step 5 with `--fix`
- Confirm, check, review and test the new candidate from Step 7
- These loops count with Step 13's: they are the developer's fix rounds
- A `pass` listing a `blocking` finding is routed as `fail`
- A `fail` listing no `blocking` finding is routed as `pass`

## Step 19 — Close the Round

Close the worker tabs. Reviewer checkouts are removed; the developer's
worktree stays for the release:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh down --task <task>
```

Proceed immediately to Step 20.

## Step 20 — Release the Branch

Ship `team/<task>-dev` from the developer's worktree through the release
skill, whose cleanup removes that worktree and branch:

```text
Skill(skill: "release")
```

Finish here.
