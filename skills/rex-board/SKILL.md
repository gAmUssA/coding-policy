---
name: rex-board
description: >
  Show the Rex project board: a read-only snapshot of every Rex team task,
  grouped by project, each at its last recorded stage. Actions: print the board
  once, open it live in a Rex tab, or page the whole snapshot. Use when the
  operator asks to show the Rex project board, the board of every team task, or
  the project status of Rex rounds. Running or dispatching a team round uses
  rex-teamlead instead.
---

# Rex Board Skill

This skill is an action router — pick the step that matches the user's intent and execute only that step. Do not run other steps; do not parallelize.

Every step finishes the skill; none chains to another.

- The board's stages show recorded activity, never live state: say so to the operator with every board you show
- Its usage lines are the one live reading, from `openusage`
- A usage line reading `unknown` means no fresh reading, never free quota
- A usage line reading `unknown (not_found)` means `openusage` is missing or cannot start: tell the operator, never install it
- A closed round shows as `unknown`, and `gate` is recorded evidence, not a release decision
- This skill only reads: never run `up`, `spawn`, `assign`, `down` or any other command that writes a record, a worktree or a file
- Options, exit codes, the JSON contract's location and the terminal view commands are in the reference below

```text
skills/rex-teamlead/references/board.md
```

## Step 1 — Print the Board

The default action for any request to show the board.

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh board [--project <path>] [--width <cells>]
```

- Pass `--project` with the current checkout when the operator asks for this project only
- stdout is one JSON object: relay each `warnings` string first when present, then the `markdown` field without commentary, then one line stating the stages are last recorded activity, not live state, and the usage lines are live
- Exit 1 writes `{"error":{"code","message"}}` to stderr: relay the `message`, which names the fix
- Exit 2 is a usage error: correct the arguments from the reference and run it again

Finish here.

## Step 2 — Open the Live View

For a request to watch the board or keep it open in a tab.

- Run the `watch` command of the reference's Terminal View section
- `VIEW` is the absolute path of `.tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/board-view.sh`
- `PROJECT` is the main checkout
- The tab opens in the operator's project session, never a `team-<task>` session, and writes no record or file
- Tell the operator the tab's label `board · <project>`, that Ctrl-C stops it, and that its stages show recorded activity, not live state
- A missing `watch`, `jq` or `uv` is reported with its install command, never installed (`rules/environment-changes.md`)

Finish here.

## Step 3 — Page the Whole Snapshot

For a board taller than the pane, or a request to scroll it.

- Give the operator the `page` command of the reference's Terminal View section to run in their own terminal, with `VIEW` and `PROJECT` as in Step 2
- `less` needs an interactive terminal: never run the pager from the agent's shell
- The pager writes nothing
- Its stages show recorded activity, not live state

Finish here.
