---
name: rex-teamlead
description: >
  Run an explicitly requested Rex round with a developer, independent reviewer
  and tester in separate tabs and worktrees, followed by a retrospective and
  release within scope. Use when the operator requests a team or asks to
  dispatch workers in Rex. A suggestion alone never starts a round.
---

# Rex Team Lead Skill

Process steps in order. Do not skip ahead.

Every command below runs `team`, the `skills/rex-teamlead/rex-team.sh` launcher; its header and
`skills/rex-teamlead/rexlead/src/lib.rs` carry the contract: one JSON object on
stdout, `{"error":{"code","message"}}` on stderr, exit 0, 1 or 2. Worker state
and delivery come only from the command's JSON, never from reading a tab.
`skills/rex-teamlead/rex-team.sh` runs the Rust `rexlead` binary, built with cargo 1.100+ on the
first command of each plugin version (macOS on Apple Silicon only); give that
first call a few minutes. A `setup_error` from the build names its fix. The
commands name the session, tabs, panes, branches and worktrees as the Naming
section lists; use those names when pointing the operator at a tab:

```text
skills/rex-teamlead/state-schema.md
```

Set `REX_TEAMLEAD_DIR` to the absolute directory containing this installed SKILL.md for each shell call. Keep the consumer checkout as the working directory. Read command inputs, outputs and side effects before dispatch:

```text
skills/rex-teamlead/references/commands.md
```

Any command that succeeds may add `warnings`, a list of strings, to its JSON; relay each to the operator before going on, as the lead marker warnings of `up`, `spawn` and `down` are. Relay too each `{"warning":…}` line the launcher writes to stderr (`cleanup_failed`, `lead_session_unknown`); `lead_session_unknown` means the round is not bound to this terminal, so the operator exports `REX_SESSION` from `rex whoami --json` (`session_id`) and the command runs again.
Exit 0 is success; exit 1 carries an error `code` such as `not_ready`,
`agent_failed`, `not_independent`, `model_mismatch`, `worker_busy`, `role_taken`,
`worktree_conflict`, `check_mismatch`, `check_unsupported`, `check_dirty`, `check_interrupted`, `rex_failed`, `git_failed` or `state_corrupt`, with the fix in its `message`; exit 2 is `usage_error`.
Every tab label is cosmetic: `tab_label_error` reports a label Rex refused.

The operator asking where everyone stands mid-round: run `standup`, which prints a
table from the record and Rex's live status, and relay the table without commentary.

The operator asking each worker to speak for itself: run `standup --ask`, which sends the
four-line question (DONE, PLAN, BLOCKED, REPORT) to every ready worker and relay the
answers without commentary. A busy worker is answered from the record and never interrupted.
An `unconfirmed` row means the question may sit unsubmitted in that tab: tell the operator to look at it, and never assign to that worker until they say the prompt is empty.

`attention` lists a blocked, errored or stalled worker, an exhausted allowance,
an unconfirmed delivery and a `stop` ruling; every other refusal is in the
command's error. Before you hand the round to another lead, `stow` a note of
where it stands:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" stow --task <task> --note <note-file>
```

## Step 1 — Confirm the Round

A round needs a Rex terminal (`REX_SESSION` or `REX_BLOCK` set), a git repository and an
explicit request for a team round. A terminal that exports only `REX_BLOCK` gets its session from
`rex whoami --json` (`skills/rex-teamlead/rex-session.sh`). A suggestion never authorizes a round. Without an explicit request, continue standalone and finish this skill here.

If a requested round lacks a repository, a reachable Rex session or a supported host, report the missing prerequisite. Keep required team checks outstanding. Continue only separately authorized work and finish this skill here.

Keep the operator's limits through every brief and release decision.
Write one scope with numbered acceptance criteria and exclusions before any consult.
Follow the same decision procedure at each handoff and gate:

```text
skills/rex-teamlead/references/convergence.md
```

An agent's trust prompt for a new worktree surfaces at
spawn as `not_ready` (Step 4).

Pick a short task id (`[a-z][a-z0-9-]{0,30}`, never starting with `lead-`). Prefer the bean id when it fits and is unused so Trellis can match it. Trust no agent kind.

- Take every agent from `suggest --task <task> --role <role>`
- Run it once Step 2 has opened the task
- Steps 4, 11 and 15 and the adviser and judge sequences run it before each `spawn`
- Its `pick` is that `--agent`
- A role already seated gets its held kind as `pick` (`seated: true`), the kind `spawn` reconnects to on a repeated step
- `--avoid` never moves that pick: its `note` says `down` the role first to change the kind
- `suggest` reads usage from `openusage` (`skills/rex-teamlead/state-schema.md` Agent Usage)
- A kind at the limit of a counted window is excluded, its reason naming that window and its reset
- Unknown usage ranks after known usage
- A seated role at the limit keeps its kind
- The `note` of a seated role at the limit names the window
- Deviate from the `pick` only for a stated reason: the operator names an agent, a Pi check requires a stronger model, or one is out of quota or broken, which the next `suggest` skips with `--avoid <agent>`
- A candidate's or worker's usage `reason` of `not_found` means `openusage` is missing or cannot start: report it to the operator
- Never install `openusage`
- Without `openusage` every kind's usage is unknown
- Developer, reviewer, tester, judge, designer and architect are different kinds wherever the installed kinds allow
- One kind never holds two adjacent checks of the same candidate while another eligible kind sits unused
- Vary the model and the effort too: a reviewer or tester runs at an effort at or above the developer's, and a judge or architect on the strongest model on offer at its floor or higher
- Name the model: an omitted `--model` is the agent's own default, which may be the same family as the developer's
- The lead's own agent kind earns no preference

Pick the repository's own check
entry points: the test, lint and diagnostics commands its CI runs, as its CI
workflow, `CLAUDE.md` or `AGENTS.md` names them.

- Order quick diagnostics and focused checks before long suites, respecting dependencies
- Pass each entry point to `--run` verbatim (Step 10)
- Never compose, wrap or rewrite a command

Proceed immediately to Step 2.

## Step 2 — Open the Team

Creates or reuses the task's Rex session and records the base commit:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" up --task <task> --repo <repo-path>
```

`open_attention` above 0 or `stows` above 0 means an earlier lead left the
round, whether or not the Rex session survived (`reused`): read what it kept
before anything else:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" resume --task <task>
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" attention --task <task>
```

- `resume` returns a hint, never the round's state: rebuild the state from `status` and `ledger`
- `memory_unverified` or `no_stow` — carry on from `status` and `ledger` alone
- Every obligation is a last-seen snapshot: check it against `status` before you present it
- `standup --ask` opens a `delivery_unconfirmed` obligation for a question it cannot confirm
- `standup --ask` opens a `blocked` or `error` obligation for a worker whose question turn ended so
- A `blocked`, `error` or `stall` obligation whose worker `status` now shows working or delivered is recovered: `resolve` it, quoting that `status`
- A `stopped` or `delivery_unconfirmed` obligation stands until the operator answers: present it
- On an open `fix_exhausted` obligation, follow Step 21 before dispatching more work
- Mark an obligation `unverified` when `status` cannot show its worker
- Present each standing obligation to the operator before any other action
- `status` reports `retro.due: true` when work exists and the last retrospective is a day old or absent
- Run Step 22 before the next dispatch when it is due
- Run Step 22 again whenever `status` or `standup` says due between waits
- A due retrospective never blocks a command
- `down` of a worker with an assignment is refused with `retro_required` until Step 22 has saved a retrospective after that worker's latest assignment
- One retrospective covers every worker assigned before it
- `resolve` an obligation only once the operator's answer or the worker's recovery settles it, quoting what settled it

Once `up` has succeeded and any earlier obligations are presented, check this project's
earlier team sessions for ones that look idle or empty:

```text
skills/rex-teamlead/references/earlier-sessions.md
```

- None found and the check complete: proceed silently
- Some found: report them once with their full session ids, without waiting for an answer
- Check incomplete or failed: say so in one line and proceed
- Close one only as that reference's Close one section allows
- Never close one automatically

ACR does not ship the native Stop hook (`hooks/rex-team-stop.sh`). Where active,
it blocks the first stop in the Rex terminal that ran `up` if a worker's latest
report is missing or an obligation is open.

Before stopping, with or without the hook, run `wait --task <task> --role <role>`
for each outstanding assignment, then `attention --task <task>`. Confirm every
report was delivered and `open` is zero. To hand off unfinished work, run
`stow --task <task> --note <note-file>` with a note newer than and covering
all outstanding assignments and obligations.

Proceed immediately to Step 3.

## Step 3 — Verify the Authority

Answers whether the operator owns the repository (namespace ownership; write
permission never decides), from `gh` and the repository's `origin` push URL:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" authority --task <task>
```

- `authorized: true` — proceed immediately to Step 4
- `authorized: false` — proceed to Step 4 only when a permission source `rules/external-repo-contributions.md` recognizes names this repository and the action
- Without that grant, tell the operator the repository is not theirs
- Without that grant, write nothing
- Without that grant, finish here after telling them
- `no_remote`, `authority_failed`, `git_failed` or any other error — report the message verbatim
- Then finish here
- An unanswered check is never permission

Step 6 states the verified `owner_login` and `viewer_login` in the developer brief as fact.
For an `authorized: false` round it also quotes the operator's grant: the repository, the action and every limit they gave.

## Step 4 — Spawn the Developer

Provisions a writer worktree on branch `team/<task>-dev` under
`~/.worktrees/` and starts the agent in its own tab. Take `--agent` from the `pick` of:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" suggest --task <task> --role dev
```

`no_agent` means no installed kind can take the role: report the missing kinds and their install commands to the operator and install nothing, drop an `--avoid`, or tell the operator which windows are at the limit and when they reset.

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" spawn --task <task> --role dev --agent <claude|codex|grok|pi|copilot|agy> [--model <id>] [--effort <level>]
```

Allow-all mode (`rules/agent-team-operation.md` Workers):

- `spawn` starts each worker in its agent's allow-all mode
- `--safe` passes the kind's ask-first flags
- claude and grok: `--permission-mode default`
- codex: `--ask-for-approval on-request --sandbox workspace-write`
- codex asks only for what the model escalates past the workspace sandbox, never per command
- The operator answers the prompts in the tab
- agy, pi and copilot: `--safe` is exit 2 `usage_error`
- The message names the kind
- A reconnected worker's `launch` is rebuilt from the recorded `launch_mode`
- `ask-first` reports the kind's ask-first flags
- `allow-all` reports the allow-all flags
- `legacy` reports the agent argv with no permission flags
- At schema 13, `launch_mode` `allow-all` requires `allow_all` true
- `ask-first` and `legacy` require `allow_all` false
- `ask-first` is admitted for claude from schema 13, grok and codex from 15
- A mismatch is `state_corrupt` naming `launch_mode`
- A repeated `spawn --safe` against a live allow-all or `legacy` claude, grok or codex worker is exit 1 `tier_mismatch`
- `down` that worker, then spawn again with `--safe`
- A repeated `spawn` without `--safe` against a `legacy` worker reconnects
- A follow-up live check uses a fresh spawn

```text
skills/rex-teamlead/references/safe-spawn.md
```

- Every worker starts with the API-key and cloud-billing variables removed (`skills/rex-teamlead/state-schema.md` Worker Environment)
- pi runs only on a local provider (`skills/rex-teamlead/state-schema.md` Worker Environment)
- No flag keeps a removed variable or seats pi on a hosted provider

`not_ready` means a startup dialog the agent does not report. Tell the
operator which tab (`dev · <agent>`) waits on them, then run this step again:
a repeated `spawn` reconnects to the same worker and reports its `state`.
`agent_failed` means the agent itself errored at startup; relay its tab to the
operator, and once they fix the agent, run `down --task <task> --role dev` and
this step again.
For Copilot `--model fusion` choose `--effort standard`, `high` or `max`. The launcher maps this to `--fusion-tier`. Judge and architect seats need `high` or `max`. Use `high` when a developer ran at medium and `max` for xhigh.

Copilot's allow-all sets `COPILOT_ALLOW_ALL=true` in the tab's environment, which also trusts the worktree so its folder-trust dialog never opens. `assign` to a copilot worker presses Enter again until its status moves, bounded by `SUBMIT_RETRIES` in `skills/rex-teamlead/rexlead/src/commands/session/dispatch.rs`; a worker that never reacts, or whose status cannot be read, is `delivery_unconfirmed`.
Agy's trust dialog is not skipped by allow-all; it surfaces as `not_ready` once per worktree and the operator answers it in the tab.
Pi seats a developer only and needs `--model <provider>/<id>` on a local provider (`PI_LOCAL_PROVIDERS`; any other is a usage error); `--effort` is its
thinking level. `model_mismatch` means pi's footer did not name that model
within the confirm budget, `model_confirm_sec` in `skills/rex-teamlead/rexlead/src/commands/session.rs`:
the tab and what that `spawn` created are already removed (an adopted worktree and branch stay): tell the operator to start the model's
server, then run this step again. The first `assign` to a pi worker repeats the model check and exits 1 `model_mismatch` on a worker that fails it.
Once `state` is `idle` or `done`, proceed immediately to Step 5.

## Step 5 — Consult the Advisers

Seat a designer for a task that changes a UI. Seat an architect for a task that
changes a shared contract, adds a dependency, draws a boundary or has a security
surface. Run each seated role's spec consult, then read its report in full:

```text
skills/rex-teamlead/references/advisory-roles.md
```

A task with none of those triggers: proceed silently to Step 6. Otherwise proceed
immediately to Step 6, and cite each spec report in the developer brief.

## Step 6 — Write the Developer Brief

Fill `"${REX_TEAMLEAD_DIR:?}/templates/brief-developer.md"` for this task into a
file outside the repository with Step 1’s criteria and exclusions, stating Step 3's `owner_login` and `viewer_login` as verified facts, and for an `authorized: false` round the operator's quoted grant. `assign` appends the delivery section, report
path and nonce; the brief never names them. Proceed immediately to Step 7.

## Step 7 — Dispatch the Developer

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" assign --task <task> --role dev --brief <brief-file> [--fix] [--progress <evidence>]
```

Before a repeat writer dispatch, read `status` and apply the repair budget in
`skills/rex-teamlead/references/convergence.md`. Every follow-up counts across
writer replacements, including check corrections and resends. Add `--fix`.
On the second repair add `--progress` with the verified improvement and remaining reproduction.

- At the limit or on `fix_exhausted`, proceed immediately to Step 21
- On `progress_missing`, supply verified evidence once or stop for the operator
- On `fix_stopped`, run Steps 22 and 23 and finish without release
- On `diagnosis_unverified`, report the error and stop

A failed `assign` is routed by its error code; run `down` only for `model_mismatch`:

- `rex_failed` — Rex refused the paste; nothing was sent or counted
- Fix what the message names
- Run this step again
- `delivery_unconfirmed` — the brief may sit in the worker's prompt
- Tell the operator which tab and stop
- Operator reports the worker running: run Step 8
- Operator reports the brief visible and unsubmitted: they press Enter, then run Step 8
- Operator reports the prompt empty or cleared: run this step again, and that round counts again
- `model_mismatch` — the pi worker is on another model and nothing was sent
- Tell the operator to start the model's server
- Run `down --task <task> --role dev`, then Step 4 again
- `fix_exhausted` and `fix_stopped` — handled above
Steps 13 and 16 handle a failed `assign` the same way.
Otherwise proceed immediately to Step 8.

## Step 8 — Wait for the Developer

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" wait --task <task> --role dev
```

`wait` returns by its default budget, `DEFAULT_WAIT_TIMEOUT_SEC` in
`skills/rex-teamlead/rexlead/src/cli.rs`. Run it as a background command, never in the
foreground and never detached with its output discarded, then yield until the host
reports it finished. A `state: timeout` means the worker is still working: run this step again.

- `delivered: true` — read the report in full
- Check the criterion and finding tables against Step 1, then proceed immediately to Step 9
- `state: blocked` — relay the `kind` and tab to the operator
- Once the operator answers, run this step again
- `stall` present — the worker stopped without a valid report; route on `stall.kind`
- `no_work` — the dispatch produced nothing; send the same brief once more through Step 7
- `partial_work`, `committed` or `diverged` — the worker's output is unreviewed; send one correction brief through Step 7 that names `stall.dirty` and `stall.ahead`
- Never commit a stalled worker's changes yourself
- `unknown_base` — nothing is established about the checkout; relay `stall.reason` when present
- Tell the operator which tab
- Stop
- Continue only on the operator's instruction
- `state: error` — the agent itself failed; tell the operator which tab
- Once the operator reports it recovered, route on `stall.kind` as above
- `state: timeout` — the worker is still working
- Run this step again

## Step 9 — Confirm the Candidate

Confirm the commit the developer reported is the tip of its branch; a
mismatch goes back to the developer through Step 7:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" candidate --task <task> --role dev --sha <reported-sha>
```

The returned `candidate` is the commit under review. Proceed immediately to
Step 10.

## Step 10 — Run the Checks

A worker's `done` proves it stopped, never that its work is right. Run the
check commands from Step 1 yourself in the developer's worktree, one `--run`
each; never take them from the worker's report:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" check --task <task> --role dev --candidate <candidate> --fail-fast --run '<command>' [--run '<command>' ...]
```

Compare `runs` with the requested commands. Name every unrun command in the failure report.
After a correction rerun the full list on the new tip. Only a complete passing list can clear the gate.
If a tool is missing, restore the documented environment within authority and rerun the full list on the same clean tip.
If blocked by setup, report the missing prerequisite and stop without assigning a code repair.

Each command's budget is `--timeout`, default `DEFAULT_CHECK_TIMEOUT_SEC` in
`skills/rex-teamlead/rexlead/src/cli.rs`. Give the shell call a longer time limit
than the commands' total budget, or run it in the background.
`check_mismatch` or `check_dirty` means the worktree is not a clean checkout
of the candidate; send the developer one correction brief through Step 7.
`check_unsupported` means the check cannot vouch for this checkout: a
candidate with submodules, or a sparse checkout. Do not send it to the
developer as a correction without the operator's instruction:

- Tell the operator the check cannot run on this candidate, quoting the `message`
- Stop for the operator's decision
- If the operator requests a supported checkout or candidate, send the developer a correction brief through Step 7
- If the operator supplies a supported checkout of the same candidate, proceed immediately to Step 10
- If the operator ends the round, run Step 22, then Step 23, then finish without proceeding to Step 24

`check_interrupted` means no verdict was reached. Stop and report its `message`
to the operator. If the operator requests a rerun, proceed immediately to
Step 10. If the operator ends the round, run Step 22, then Step 23,
then finish without proceeding to Step 24.

Route on `verdict`:

- `pass` — proceed immediately to Step 11
- First `fail` — send the developer one correction brief through Step 7, naming each failed command and its `exit`
- The brief tells the developer to rerun each failed command in its own worktree to see its output
- A second or later `fail` in a row — report each failed command and its `exit` to the operator
- Stop for the operator's decision
- If the operator authorizes another correction, send the developer a correction brief through Step 7
- If the operator requests a rerun, proceed immediately to Step 10
- If the operator ends the round, run Step 22, then Step 23, then finish without proceeding to Step 24
- `invalid` — the check itself is broken, never a code defect for the fix loop
- Tell the operator each invalid command and its `reason`
- Stop until the operator reports the environment repaired
- Once repaired, run this step again

## Step 11 — Spawn the Reviewer

`<review-role>` is `review` for the first review
and `review-<n>` for the `n`th, so each candidate gets a fresh reviewer; use
the same `<review-role>` through Step 18. The reviewer gets a read-only
checkout of the candidate. Take `--agent` from the `pick` of:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" suggest --task <task> --role <review-role>
```

For a Pi developer, use a named frontier model at high effort or higher for both this reviewer and the Step 15 tester on every candidate. Choose the strongest available subscription model that meets the developer's effort floor. Exclude providers that cannot meet it with `--avoid`. If none qualify, follow the `no_agent` path in Step 4. Use the existing two seats and repair limit.

`<level>` is at or above the developer's effort and `<id>` names a model other than the developer's:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" spawn --task <task> --role <review-role> --agent <pick> --model <id> --effort <level> --ref <candidate-sha> --read-only
```

Handle `no_agent`, `not_ready` and `agent_failed` as in Step 4. `not_independent` means
the reviewer's agent matches the developer's; spawn again with another kind. Once `state` is `idle` or `done`, proceed
immediately to Step 12.

## Step 12 — Write the Reviewer Brief

Fill `"${REX_TEAMLEAD_DIR:?}/templates/brief-reviewer.md"` with the task, the
candidate SHA, the base from Step 2 and the check commands that passed in
Step 10 into a file outside the repository.
Proceed immediately to Step 13.

## Step 13 — Dispatch the Reviewer

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" assign --task <task> --role <review-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 7, minus `--fix` and `fix_exhausted`.
For a correction to a reviewer report return directly to Step 17.
Otherwise proceed immediately to Step 14.

## Step 14 — Build the Review Package

Writes the immutable package for the base and the candidate under the task's
reports directory, `package` in the JSON; the tester reads it in Step 16:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" package --task <task> --candidate <candidate>
```

`candidate_mismatch` means the developer's branch moved; drain outstanding read-only assignments, save Step 22 and restart at Step 9 with fresh roles.
`package_conflict` means a different file holds the package's name: report it
to the operator and stop. Run this step again once they have moved the file.
Proceed to Step 15 only after `package` succeeds.

## Step 15 — Spawn the Tester

`<test-role>` is `test` for the first test and `test-<n>` for the `n`th. The
tester gets a read-only checkout of the candidate, from an agent kind other
than the developer's. Take `--agent` from the `pick` of:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" suggest --task <task> --role <test-role>
```

`<level>` and `<id>` follow Step 11:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" spawn --task <task> --role <test-role> --agent <pick> --model <id> --effort <level> --ref <candidate-sha> --read-only
```

Handle `no_agent`, `not_ready`, `agent_failed` and `not_independent` as in Step 11. Once
`state` is `idle` or `done`, proceed immediately to Step 16.

## Step 16 — Dispatch the Tester

Fill `"${REX_TEAMLEAD_DIR:?}/templates/brief-tester.md"` with the task, the
candidate SHA, the base, the package path and the check commands that passed
in Step 10 into a file outside the repository, then send it:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" assign --task <task> --role <test-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 7, minus `--fix` and `fix_exhausted`.
On a tester report correction, return directly to Step 19.
Otherwise start the seated advisers' review sequence on this candidate and proceed immediately to Step 17.

## Step 17 — Wait for the Reviewer

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" wait --task <task> --role <review-role>
```

Apply the review wait limit in `skills/rex-teamlead/references/convergence.md`.
Run in the background and yield. For outcomes other than timeout or delivery,
follow Step 8, with the correction brief through Step 13. On
`delivered: true`, proceed immediately to Step 18.

## Step 18 — Collect Review Findings

Check the report reviews exactly the candidate and carries one verdict, then
read it in full:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" verdict --task <task> --role <review-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` gets one correction through Step 13.
After a correction dispatch return to Step 17 without creating a second tester.
On a repeated invalid report, stop for the operator.
On `candidate_mismatch`, drain outstanding reviews and tests, save Step 22 and restart at Step 9 with fresh roles.

Read every seated adviser's report and record its verdict on this commit.
Use `skills/rex-teamlead/references/advisory-roles.md`.
Keep all findings open until Step 20. Proceed immediately to Step 19 even on `changes-requested`.

## Step 19 — Wait for the Tester

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" wait --task <task> --role <test-role>
```

Apply the review wait limit in `skills/rex-teamlead/references/convergence.md`.
Run in the background and yield. For outcomes other than timeout or delivery,
follow Step 8, with the correction brief through Step 16. On `delivered: true`, proceed
immediately to Step 20.

## Step 20 — Decide the Candidate

Check the report tests exactly the candidate and carries one verdict, then
read it in full:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" verdict --task <task> --role <test-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` gets one correction through Step 16.
On a repeated invalid report, stop for the operator.
On `candidate_mismatch`, save Step 22 and restart at Step 9 with fresh roles.

Apply `skills/rex-teamlead/references/convergence.md` to all reports on this candidate.
When using optional comparisons, report the provider result and lead disposition with
`evidence` per `skills/rex-teamlead/references/board.md`. Report pending Jev approval
only when awaiting an operator decision and update it when the request ends.

- Require the reviewer, every applicable adviser and the tester to return a valid verdict on this commit
- Treat an approval or pass with a blocking finding as a rejection
- Treat a rejection with advisory findings only as approval for that role
- A failed gate or unmet criterion remains blocking
- Keep each role's classification under `rules/review-severity.md`
- Only the operator may reclassify a blocker
- Present a disputed classification or a re-raised rebuttal to the operator once with both positions and a recommendation
- Stop implementation pending that decision
- Record each explicit reclassification, its reason and approval in the PR body
- Carry advisory findings to release
- With all gates passing and no open blockers, proceed immediately to Step 22
- Otherwise consolidate the open IDs into one repair brief using Step 6
- Include each original finding verbatim with its source and the narrow proof required
- At the limit proceed immediately to Step 21
- With a permitted repair, save Step 22 once for this batch
- Close the finished reviewer, tester and candidate advisers with `down --task <task> --role <role>` for each
- Keep the developer and spec advisers seated
- Return to Step 7 with the consolidated brief
- Verify the new candidate from Step 9 with fresh read-only roles

## Step 21 — Stop at the Repair Limit

Report the open IDs, evidence, spent budget and smallest decision needed.
Keep the worktree. Stow a handoff note and finish without release.
If the operator ends the round, resolve the exhaustion with that decision, run Steps 22 and 23 and finish without release.

Only on an explicit operator request for diagnosis of this exhaustion, run the sequence once:

```text
skills/rex-teamlead/references/exhaustion.md
```

Its last command records the judge's ruling:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" diagnose --task <task> --role <judge> --assessment <investigator> --candidate <candidate>
```

- `remedy: continue` or `restructure` — send the developer the remedy brief the reference describes through Step 7 with `--fix`
- For `continue` or `restructure`, never close the round
- `remedy: stop` — tell the operator the remaining blocking findings
- For `stop` only, run Step 22
- For `stop` only, run Step 23
- For `stop` only, finish without proceeding to Step 24
- Any error — route it by the error table in the reference

## Step 22 — Write the Retrospective

Run this before the workers are closed. It runs on every route that ends the round,
whether or not the branch ships. For mid-round coverage, save a short note with changed evidence, open IDs and next action.
At round end read the ledger, reports and diagnoses and write one retrospective in a note file.
Save the note. The command prepends a digest it computes from the record:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" retro --task <task> --note <note-file>
```

- Put the retrospective's `path` in the pull request body's Policy and risks section
- `retros` lists the saved ones and `retros --id <id>` shows one after checking its hash
- Sent here mid-round for a correction, restart, teardown or `retro.due`: return to the step that sent you here and skip Step 23
- Round ending: proceed immediately to Step 23

## Step 23 — Close the Round

Close the worker tabs. Reviewer checkouts are removed; the developer's
worktree stays for the release:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" down --task <task>
```

If the output carries `warnings`, relay each to the operator before going on: the lead marker was kept, and the retry is named in the warning.

Offer the operator the task's own Rex session to close; close it only on their yes:

- `<session>` is the full `session:` id `down` reported in `session`, never a label or a suffix
- With `workers_left: 0` from `down` and `open: 0` from `attention --task <task>`, report `<session>` to the operator as ready to close
- Give the command with it: `rex session kill <session>` (it ends every program in the session)
- Run that command only on the operator's yes
- A tab count, a pane count or a tab label never stands in for that yes
- Under this offer, never close a session other than the one `down` reported
- Step 2's earlier-session offer is separate: a yes to one never authorizes the other
- Never close the lead's own `REX_SESSION`
- Workers left or an obligation open: leave the session open
- Name to the operator what keeps it open

Proceed immediately to Step 24, unless the route that brought you here says to finish after this step.

## Step 24 — Release the Branch

For local-only or review-only work, report the verified result and retained worktree and finish here. For a narrower delivery limit, pass it to the release skill and stop at that boundary.

Run `ledger`, and put its authority, check, review and test entries and each
diagnosis in the pull request body's Policy and risks section, one line each:

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" ledger --task <task>
```

Ship `team/<task>-dev` from the developer's worktree through the release
skill, whose cleanup removes that worktree and branch. Record the PR number and
observed release transitions with `evidence` per `skills/rex-teamlead/references/board.md`.
Report publication only once verified. A missing observation never changes the release process.

```text
Skill(skill: "release")
```

Finish here.
