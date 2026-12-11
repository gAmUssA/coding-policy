---
name: rex-teamlead
description: >
  Run a Rex-native team round: a developer and an independent reviewer as
  interactive agent tabs (Claude Code, Codex, Grok, Pi, Copilot, Antigravity) in one Rex session, each in
  its own worktree, dispatched with a brief and awaited on the agent's own Rex
  program status plus a nonce-bound report file. Use when the operator asks to
  run the team, dispatch workers, or have a change built and reviewed by
  separate agents inside Rex. Standalone tasks skip this skill.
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

| Command | Reads | stdout fields | Side effects |
| --- | --- | --- | --- |
| `up` | `--task`, `--repo`, optional `--title` (one line, 1 to 80 characters after trimming, no control characters; a bad value is exit 2 `usage_error` naming that limit) | `session`, `base`, `reused`, `workers`, `open_attention`, `stows`, `title` (the stored string, or null), `tab_label` | Creates or reuses the task's Rex session and state record. `--title` stores `title` on the record and a later `up` without it leaves that value. Binds the round to this terminal's `REX_SESSION` for the Stop gate; in a Rex terminal it writes the lead marker `$REX_TEAM_HOME/leads/<session id>` (the line `schema_version: 1`) once it has succeeded, and only warns if the marker cannot be written |
| `spawn` | `--task`, `--role`, `--agent`, optional `--model`, `--effort`, `--ref`, `--read-only`, `--safe`, `--timeout` | `block`, `worktree`, `branch`, `commit`, `state`, `reused`, `launch` (the agent's argv: the model and effort flags it was started with, none meaning the agent's own default; plus the agent's allow-all flag, with `--safe` the ask-first flags of claude, grok or codex, or for a `legacy` worker the agent argv with no permission flags), `tab_label` | Creates or adopts a worktree (an adopted writer worktree reports the commit it is really at; `--ref` ahead of it fast-forwards a clean tree, any other mismatch is exit 1 `worktree_conflict`), opens the worker's tab; exit 2 for a `judge` role without an `--effort` at or above the judge floor, exit 1 `tier_mismatch` when a live worker was started at another model or effort, a judge below the floor, `--safe` on a live allow-all claude, grok or codex worker, `--safe` on a `legacy` claude, grok or codex worker, a repeated `spawn` whose `--ref` resolves to another commit than the one the worker was spawned at (`team down --task <task> --role <role>` and spawn again at the new commit), or a repeated `spawn` that asks read-only of a writer or a writer of a read-only worker; exit 2 for a `design` or `architect` role without `--read-only`, or an `architect` without `--model` or an `--effort` at or above the architect floor; exit 2 for `pi` without `--model` or with `--read-only`, exit 2 for `--safe` on `agy`, `pi` or `copilot`, exit 1 `model_mismatch` when a `pi` tab's footer does not name the requested model |
| `assign` | `--task`, `--role`, `--brief`, optional `--fix` | `report`, `nonce`, `tab_label` | Records the worktree's `HEAD` with the dispatch, pastes the brief plus its delivery section into the worker; `--fix` counts it as a fix round, exit 1 `fix_exhausted` once the allowance is spent, `fix_stopped` after a `stop` ruling, `diagnosis_unverified` when a recorded judge report is missing or changed |
| `wait` | `--task`, `--role`, optional `--timeout` | `state`, `kind`, `delivered`, `reason`, `report`, `tab_label`; `stall` (`kind`, `ahead`, `dirty`, and `reason` for `unknown_base` after a git failure) when a `done` or `error` worker left no report | Relabels the tab with the outcome |
| `candidate` | `--task`, `--role`, `--sha` | `branch`, `candidate` | None; exit 1 `candidate_mismatch` unless `--sha` is the branch tip |
| `check` | `--task`, `--role`, `--candidate`, one or more `--run`, optional `--timeout` | `candidate`, `verdict`, `runs[]`: `command`, `exit`, `verdict`, `reason`, `seconds`; `tab_label` | Runs each command in the writer's worktree, keeps none of its output, kills what is left in its process group (a process that left the group with `setsid` survives), records the check; exit 1 `check_mismatch`, `check_unsupported` or `check_dirty` before any run; exit 1 `check_interrupted` if interrupted, including during a run |
| `verdict` | `--task`, `--role`, `--candidate` | `reviewed`, `verdict`, `report` | Records a valid verdict in the ledger; exit 1 `review_mismatch`, `no_verdict`, `not_delivered`, or `candidate_mismatch` once the developer's branch moved |
| `package` | `--task`, `--candidate` | `package`, `base`, `candidate` | Writes `review-<base7>..<candidate7>.diff` under the task's reports directory and records the package in the ledger; exit 1 `candidate_mismatch` unless `--candidate` is the developer's branch tip, `package_conflict` if a different file holds the name |
| `authority` | `--task` | `repo`, `viewer_login`, `owner_login`, `owner_type`, `viewer_permission`, `namespace_owner`, `authorized` | Records a reached verdict, a denial included, in the ledger; reads `origin` and calls `gh`; exit 1 `no_remote` or `authority_failed`, never a verdict on an unanswered check |
| `diagnose` | `--task`, `--role` (the judge), `--assessment` (the investigator), `--candidate` | `remedy`, `bound`, `allowance`, `diagnoses`, `report`; `replayed` when the ruling was already recorded | Appends the judge's ruling to the task record, or returns it again; exit 1 `candidate_mismatch`, `replay_mismatch`, `checkout_moved`, `fix_overrun`, `diagnosis_unverified`, `not_exhausted`, `fix_stopped`, `diagnoses_spent`, `not_dispatched`, `not_delivered`, `review_mismatch`, `no_verdict`, `assessment_mismatch`, `assessment_stale`, `bound_invalid`, `ladder_backwards`, `rung_spent` or `progress_missing`; exit 2 when `--role` is not a judge role or `--assessment` is not an investigator role |
| `attention` | `--task`, optional `--all` | `open`, `entries` (each `id`, `kind`, `role`, `detail`, `opened_at`, `resolved_at`, `resolution`) | None; the entries were opened by `wait`, `assign` and `diagnose` |
| `resolve` | `--task`, `--id`, `--resolution` | `id`, `resolved_at`, `open` | Closes one obligation; exit 1 `no_attention` or `already_resolved`, exit 2 for an empty or over-long resolution |
| `stow` | `--task`, `--note` | `id`, `path`, `stows` | Copies the note into the task's memory directory and records its hash; exit 1 `note_unreadable`, exit 2 for an empty or over-long note |
| `resume` | `--task`, optional `--id` | `id`, `stowed_at`, `note`, `open_attention`, `hint` | None; exit 1 `no_stow` or `memory_unverified` |
| `standup` | `--task`, optional `--ask`, `--timeout` (bounds and shared budget: `ASK_TIMEOUT_SEC` in `skills/rex-teamlead/rexlead/src/cli.rs`, `ASK_TIMEOUT_MAX_SEC` in `skills/rex-teamlead/rexlead/src/commands/session/standup.rs`; a worker with an open `delivery_unconfirmed` obligation is never asked) | `workers[]` (`role`, `agent`, `state`, `dispatches`, `delivered`, `fix_rounds` or null, `check`, `open_attention`), `retro` (as in `status`), `open_attention`, `markdown` (a fixed-width table); with `--ask` each worker adds `ask` (`answered`, `no_answer`, `unparseable`, `refused`, `unconfirmed`, `rex_failed`, `blocked`, `error` or `not_asked`; `error` names the Rex diagnostic) and `answer` (`done`, `plan`, `blocked`, `report`) | Reads Rex's live status per worker; with `--ask` also pastes the question into each ready worker's tab, the worker writes its answer file under `reports/`, and an unconfirmed paste or a blocked or errored turn opens an obligation (no dispatch, no other record change) |
| `retro` | `--task`, `--note` | `id`, `path`, `covers`, `retros` | Writes `<id>.md` under the task's retros directory (a digest, then the note) and records its hash; exit 1 `note_unreadable` or `retro_exists`, exit 2 for an empty or over-long note |
| `retros` | `--task`, optional `--id` | the list (`id`, `at`, `covers`, `path`), or one with its `text` | None; exit 1 `no_retro` or `retro_unverified` |
| `ledger` | `--task` | `base`, `entries` (each `event`, `at` and its event's fields), `diagnoses` (each `judge`, `remedy`, `bound` or null, `candidate`, `report`) | None; the entries were written by `authority`, `check`, `package` and `verdict` |
| `suggest` | `--task`, `--role`, optional repeated `--avoid <agent>`, optional `--writer` (any role but `dev` that writes) | `pick`, `seated`, `note` (seated only), `candidates[]` (`agent`, `seats`, `usage` with an unknown `reason`, least used first), `excluded[]` (`agent`, `reason`) | None; runs `openusage` once, read-only (`skills/rex-teamlead/state-schema.md` Agent Usage); for an unseated role, ranks the installed agent kinds the role admits by the seats currently held in this round, then known usage with the most room, then unknown usage, rotating equal ones with the task and role; excludes a kind at `LIMIT_UTILIZATION` (`skills/rex-teamlead/rexlead/src/usage.rs`) or above of a counted window, its reason naming the window and its reset; never the developer's kind for a read-only role, never `pi` (seated only on request); exit 1 `no_agent` when none is eligible, its message naming every reason, exit 2 for an unknown `--avoid`. For a seated role it never fails with `no_agent`: `pick` is the held kind with `seated: true`, whatever `--avoid` or installation says, the held kind is left out of `excluded` and added last to `candidates` when ineligible, and `note` gives its reasons, a window at the limit included, and the `down` that changes it |
| `status` | `--task` | `workers.<role>`: `agent`, `block` (the worker's Rex block id), `state`, `delivered`, `check`, `usage` (`state` `known`, `unknown` or `not_applicable`, `used_percent`, `window`, `resets_at`, `reason`); a writer adds `fix_rounds`, `fix_allowance`; `diagnoses`: each recorded `judge`, `remedy`, `bound`, `candidate`; `retro`: `due`, `reason`, `last_at` (advisory, see Step 2); `next_diagnosis`: the `investigator` and `judge` role names to use | None; runs `openusage` once, read-only |
| `down` | `--task`, optional `--role` | `session` (the task's Rex session id), `closed`, `worktrees_removed`, `worktrees_kept`, `workers_left` (workers still recorded), `warnings` (present only when non-empty) | Closes tabs, removes reviewer checkouts, forgets workers, never closes a session; a `down` that leaves the task with no workers removes this terminal's lead marker unless another round it leads still has workers, and `spawn` writes it again; exit 1 `worktree_remove_failed` keeps the worker for a retry; exit 1 `retro_required` closes nothing when a named worker has an assignment no verified retrospective saved after it covers |
| `board` | optional `--project`, `--width` (bounds and default: `MIN_WIDTH`, `MAX_WIDTH`, `DEFAULT_WIDTH` in `skills/rex-teamlead/rexlead/src/board.rs`); no `--task` | `schema_version`, `generated_at`, `projects[]` (`repo`, `name`, `settings`, `columns`, `tasks[]` with `title`, `stage`, `column`, `stage_at`, `reason`, `open_attention`, `check`, `review`, `test`, `error`), `usage` (each agent kind's usage), `markdown` (plain text no wider than `--width`, a usage line per kind last); [Trellis](https://github.com/gAmUssA/trellis) reads this JSON | None: reads every record without locking or migrating, each project's `.rex-team/board.json`, and `openusage` once, whose failure leaves usage `unknown`; exit 1 `board_unreadable` or `project_unresolved` |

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
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh stow --task <task> --note <note-file>
```

## Step 1 — Confirm the Round

A round needs a Rex terminal (`REX_SESSION` or `REX_BLOCK` set), a git repository and an
explicit request for a team round. A terminal that exports only `REX_BLOCK` gets its session from
`rex whoami --json` (`skills/rex-teamlead/rex-session.sh`). Without all three, do the task directly
and finish here. An agent's trust prompt for a new worktree surfaces at
spawn as `not_ready` (Step 4).

Pick a short task id (`[a-z][a-z0-9-]{0,30}`, never starting with `lead-`). Trust no agent kind.

- Take every agent from `suggest --task <task> --role <role>`
- Run it once Step 2 has opened the task
- Steps 4, 11 and 17 and the adviser and judge sequences run it before each `spawn`
- Its `pick` is that `--agent`
- A role already seated gets its held kind as `pick` (`seated: true`), the kind `spawn` reconnects to on a repeated step
- `--avoid` never moves that pick: its `note` says `down` the role first to change the kind
- `suggest` reads usage from `openusage` (`skills/rex-teamlead/state-schema.md` Agent Usage)
- A kind at the limit of a counted window is excluded, its reason naming that window and its reset
- Unknown usage ranks after known usage
- A seated role at the limit keeps its kind
- The `note` of a seated role at the limit names the window
- Deviate from the `pick` only for a stated reason: the operator names an agent, or one is out of quota or broken, which the next `suggest` skips with `--avoid <agent>`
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

- Pass each entry point to `--run` verbatim (Step 10)
- Never compose, wrap or rewrite a command

Proceed immediately to Step 2.

## Step 2 — Open the Team

Creates or reuses the task's Rex session and records the base commit:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh up --task <task> --repo <repo-path>
```

`open_attention` above 0 or `stows` above 0 means an earlier lead left the
round, whether or not the Rex session survived (`reused`): read what it kept
before anything else:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh resume --task <task>
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh attention --task <task>
```

- `resume` returns a hint, never the round's state: rebuild the state from `status` and `ledger`
- `memory_unverified` or `no_stow` — carry on from `status` and `ledger` alone
- Every obligation is a last-seen snapshot: check it against `status` before you present it
- `standup --ask` opens a `delivery_unconfirmed` obligation for a question it cannot confirm
- `standup --ask` opens a `blocked` or `error` obligation for a worker whose question turn ended so
- A `blocked`, `error` or `stall` obligation whose worker `status` now shows working or delivered is recovered: `resolve` it, quoting that `status`
- A `stopped` or `delivery_unconfirmed` obligation stands until the operator answers: present it
- A `fix_exhausted` obligation stays open until `diagnose` records a ruling, which resolves it
- Mark an obligation `unverified` when `status` cannot show its worker
- Present each standing obligation to the operator before any other action
- `status` reports `retro.due: true` when work exists and the last retrospective is a day old or absent
- Run Step 22 before the next dispatch when it is due
- Run Step 22 again whenever `status` or `standup` says due between waits
- A due retrospective never blocks a command
- `down` of a worker with an assignment is refused with `retro_required` until Step 22 has saved a retrospective after that worker's latest assignment
- One retrospective covers every worker assigned before it
- `resolve` an obligation only once the operator's answer or the worker's recovery settles it, quoting what settled it

A Stop hook (`hooks/rex-team-stop.sh`) holds the lead whose terminal ran `up`:
it blocks the stop once while a worker's latest assignment has no delivered
report or an obligation is open. Run `wait` and `attention`, or `stow` a handoff
note newer than them, and the stop is allowed.

Proceed immediately to Step 3.

## Step 3 — Verify the Authority

Answers whether the operator owns the repository (namespace ownership; write
permission never decides), from `gh` and the repository's `origin` push URL:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh authority --task <task>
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
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh suggest --task <task> --role dev
```

`no_agent` means no installed kind can take the role: report the missing kinds and their install commands to the operator and install nothing, drop an `--avoid`, or tell the operator which windows are at the limit and when they reset.

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role dev --agent <claude|codex|grok|pi|copilot|agy> [--model <id>] [--effort <level>]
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

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-developer.md` for this task into a
file outside the repository, stating Step 3's `owner_login` and `viewer_login` as verified facts, and for an `authorized: false` round the operator's quoted grant. `assign` appends the delivery section, report
path and nonce; the brief never names them. Proceed immediately to Step 7.

## Step 7 — Dispatch the Developer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role dev --brief <brief-file> [--fix]
```

Steps 15 and 20 add `--fix`; a stall resend or a check or candidate correction
never does.
`fix_exhausted` — tell the operator the open findings, then run Step 21.
`fix_stopped` — run Step 22, then Step 23, then finish without proceeding to Step 24.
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
Steps 13 and 18 handle a failed `assign` the same way.
Otherwise proceed immediately to Step 8.

## Step 8 — Wait for the Developer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role dev
```

`wait` returns by its default budget, `DEFAULT_WAIT_TIMEOUT_SEC` in
`skills/rex-teamlead/rexlead/src/cli.rs`. Run it as a background command, never in the
foreground and never detached with its output discarded, then yield until the host
reports it finished. A `state: timeout` means the worker is still working: run this step again.

- `delivered: true` — read the report in full
- After reading it, proceed immediately to Step 9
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
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh candidate --task <task> --role dev --sha <reported-sha>
```

The returned `candidate` is the commit under review. Proceed immediately to
Step 10.

## Step 10 — Run the Checks

A worker's `done` proves it stopped, never that its work is right. Run the
check commands from Step 1 yourself in the developer's worktree, one `--run`
each; never take them from the worker's report:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh check --task <task> --role dev --candidate <candidate> --run '<command>' [--run '<command>' ...]
```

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
the same `<review-role>` through Step 15. The reviewer gets a read-only
checkout of the candidate. Take `--agent` from the `pick` of:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh suggest --task <task> --role <review-role>
```

`<level>` is at or above the developer's effort and `<id>` names a model other than the developer's:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role <review-role> --agent <pick> --model <id> --effort <level> --ref <candidate-sha> --read-only
```

Handle `no_agent`, `not_ready` and `agent_failed` as in Step 4. `not_independent` means
the reviewer's agent matches the developer's; spawn again with another kind. Once `state` is `idle` or `done`, proceed
immediately to Step 12.

## Step 12 — Write the Reviewer Brief

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-reviewer.md` with the task, the
candidate SHA, the base from Step 2 and the check commands that passed in
Step 10 into a file outside the repository.
Proceed immediately to Step 13.

## Step 13 — Dispatch the Reviewer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role <review-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 7, minus `--fix` and `fix_exhausted`.
Otherwise proceed immediately to Step 14.

## Step 14 — Wait for the Reviewer

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role <review-role>
```

Run it and route `blocked`, `timeout`, `error` and an undelivered report as in Step 8
(background, then yield), with the correction brief through Step 13. On
`delivered: true`, proceed immediately to Step 15.

## Step 15 — Gate the Candidate

Check the report reviews exactly the candidate and carries one verdict, then
read it in full:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh verdict --task <task> --role <review-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` sends the reviewer one correction brief
through Step 13. `candidate_mismatch` means the developer's branch moved past
the reviewed commit: run Step 22, then `down --task <task> --role <review-role>`, then
review the new tip under the next `<review-role>` from Step 9.

Every seated designer and architect (`skills/rex-teamlead/references/advisory-roles.md` Review) delivers and passes `verdict` on this candidate before the gate below decides.
The gate holds until the reviewer and each adviser have a recorded verdict; every `changes-requested` joins the findings below.

The reviewer's `verdict:` binds the round. Only the operator overrides it:

- `verdict: approve` from the reviewer and from every seated adviser — proceed immediately to Step 16
- Carry any advisory findings into the release
- An `approve` whose report lists a finding marked `blocking` is inconsistent
- Route an inconsistent `approve` as `changes-requested`
- A `changes-requested` whose report lists no finding marked `blocking` is inconsistent
- Route an inconsistent `changes-requested` as `approve`, carrying its advisory findings into the release
- `verdict: changes-requested` — run Step 22
- Then run `down --task <task> --role <review-role>`
- Brief the developer with the findings verbatim through Step 7 with `--fix`
- Confirm, check and review the new candidate under the next `<review-role>` from Step 9
- When `assign --fix` answers `fix_exhausted`, run Step 21
- When it answers `fix_stopped`, tell the operator the remaining findings
- Then run Step 22
- Then run Step 23
- Then finish without proceeding to Step 24

The reviewer's classification of each finding binds (`rules/review-severity.md` Two Tiers):

- Never reclassify a finding on your own
- Disagree with a `blocking` classification: ask the operator to reclassify it, naming the finding and your reason
- Reclassify it as advisory only on the operator's explicit approval
- Record each approved reclassification in the PR body at release: the finding, your reason and the operator's approval
- Without approval, the finding stays blocking
- A `changes-requested` whose every blocking finding the operator reclassified proceeds as an `approve`

## Step 16 — Build the Review Package

Writes the immutable package for the base and the candidate under the task's
reports directory, `package` in the JSON; the tester reads it in Step 18:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh package --task <task> --candidate <candidate>
```

`candidate_mismatch` means the developer's branch moved; return to Step 9.
`package_conflict` means a different file holds the package's name: report it
to the operator and stop. Run this step again once they have moved the file.
Proceed to Step 17 only after `package` succeeds.

## Step 17 — Spawn the Tester

`<test-role>` is `test` for the first test and `test-<n>` for the `n`th. The
tester gets a read-only checkout of the candidate, from an agent kind other
than the developer's. Take `--agent` from the `pick` of:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh suggest --task <task> --role <test-role>
```

`<level>` and `<id>` follow Step 11:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh spawn --task <task> --role <test-role> --agent <pick> --model <id> --effort <level> --ref <candidate-sha> --read-only
```

Handle `no_agent`, `not_ready`, `agent_failed` and `not_independent` as in Step 11. Once
`state` is `idle` or `done`, proceed immediately to Step 18.

## Step 18 — Dispatch the Tester

Fill `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/templates/brief-tester.md` with the task, the
candidate SHA, the base, the package path and the check commands that passed
in Step 10 into a file outside the repository, then send it:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh assign --task <task> --role <test-role> --brief <brief-file>
```

A failed `assign` is routed as in Step 7, minus `--fix` and `fix_exhausted`.
Otherwise proceed immediately to Step 19.

## Step 19 — Wait for the Tester

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh wait --task <task> --role <test-role>
```

Run it and route `blocked`, `timeout`, `error` and an undelivered report as in Step 8
(background, then yield), with the correction brief through Step 18. On `delivered: true`, proceed
immediately to Step 20.

## Step 20 — Gate the Tests

Check the report tests exactly the candidate and carries one verdict, then
read it in full:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh verdict --task <task> --role <test-role> --candidate <candidate>
```

`review_mismatch` or `no_verdict` sends the tester one correction brief
through Step 18. `candidate_mismatch` means the developer's branch moved: run
Step 22, then `down --task <task> --role <test-role>`, then restart from Step 9 on the new
tip.

The tester's classification of each finding binds as in Step 15:

- `verdict: pass` with no finding marked `blocking` — proceed immediately to Step 22
- `verdict: fail` — run Step 22
- Then run `down --task <task> --role <test-role>`
- Brief the developer with the findings verbatim through Step 7 with `--fix`
- Confirm, check, review and test the new candidate from Step 9
- These loops count with Step 15's: they are the developer's fix rounds
- A `pass` listing a `blocking` finding is routed as `fail`
- A `fail` listing no `blocking` finding is routed as `pass`

## Step 21 — Diagnose an Exhausted Loop

Runs only when `assign --fix` answered `fix_exhausted` with blocking work
remaining. Read the sequence, then run it end to end:

```text
skills/rex-teamlead/references/exhaustion.md
```

Its last command records the judge's ruling:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh diagnose --task <task> --role <judge> --assessment <investigator> --candidate <candidate>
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
whether or not the branch ships. Read the ledger, the reports and the diagnoses,
write what held up the round and what to change next time in a note file, and
save it; the command prepends a digest it computes from the record:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh retro --task <task> --note <note-file>
```

- Put the retrospective's `path` in the pull request body's Policy and risks section
- `retros` lists the saved ones and `retros --id <id>` shows one after checking its hash
- Sent here before a mid-round `down --role`, or `retro.due` mid-round, workers still needed: return to the step that sent you here and skip Step 23
- Round ending: proceed immediately to Step 23

## Step 23 — Close the Round

Close the worker tabs. Reviewer checkouts are removed; the developer's
worktree stays for the release:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh down --task <task>
```

If the output carries `warnings`, relay each to the operator before going on: the lead marker was kept, and the retry is named in the warning.

Offer the operator the task's own Rex session to close; close it only on their yes:

- `<session>` is the full `session:` id `down` reported in `session`, never a label or a suffix
- With `workers_left: 0` from `down` and `open: 0` from `attention --task <task>`, report `<session>` to the operator as ready to close
- Give the command with it: `rex session kill <session>` (it ends every program in the session)
- Run that command only on the operator's yes
- A tab count, a pane count or a tab label never stands in for that yes
- Never close a session other than the one `down` reported
- Never close the lead's own `REX_SESSION`
- Workers left or an obligation open: leave the session open
- Name to the operator what keeps it open

Proceed immediately to Step 24, unless the route that brought you here says to finish after this step.

## Step 24 — Release the Branch

Run `ledger`, and put its authority, check, review and test entries and each
diagnosis in the pull request body's Policy and risks section, one line each:

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh ledger --task <task>
```

Ship `team/<task>-dev` from the developer's worktree through the release
skill, whose cleanup removes that worktree and branch:

```text
Skill(skill: "release")
```

Finish here.
