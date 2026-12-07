# Project Board

`board` prints one read-only snapshot of every Rex team task under `$REX_TEAM_HOME`,
grouped by project. The JSON contract, the stage rules and the record reading rules are
`skills/rex-teamlead/state-schema.md` Board; column settings are
`skills/rex-teamlead/references/board-settings.md`.

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh board [--project <path>] [--width <cells>]
```

- `--project` takes any path inside a checkout, a linked worktree included, and keeps that project plus the unresolved project; exit 1 `project_unresolved` when it names no checkout
- `--width` is the cell width of `markdown`, 40 to 500, default 80; exit 2 outside it
- Exit 0 for a collected board, degraded rows and invalid settings included; exit 1 `board_unreadable` when `$REX_TEAM_HOME` exists but cannot be listed

A stage is the last activity the record shows, never live state: `board` does not ask Rex,
read reports or claim an agent is running. `gate` means the recorded check, review and test
all passed on the writer's candidate; it is not a release decision.

## Terminal View

Run the board live in a Rex tab with `watch` and `jq`, both optional prerequisites of the
view only (verified with procps-ng `watch` 4.0.7 and `jq` 1.7.1; install them
yourself, nothing installs them). The board itself needs Git 2.36 or later, the first
with `git worktree list -z`; an older Git leaves every task in the unresolved project. `TEAM` is the installed launcher's absolute path and `PROJECT` the main
checkout:

```bash
rex run -s "$PROJECT_SESSION" --shell=none --focus=false --json --label "board · <project>" -- \
  watch --exec --no-color --errexit bash -o pipefail -c \
  'w=${COLUMNS:-80}; if [ "$w" -lt 40 ]; then w=40; fi; bash "$1" board --project "$2" --width "$w" | jq -er .markdown' \
  board "$TEAM" "$PROJECT"
```

- `watch` exports the pane's `COLUMNS` to the command on every run, a resize included; the script floors it at 40, so a narrower pane wraps instead of failing
- `TEAM` and `PROJECT` travel as arguments `$1` and `$2`, never inside the script text
- `watch` reruns every two seconds and every run rereads the records and settings; the header carries the snapshot time
- `--errexit` stops on a failed run, so a broken board never keeps showing an old snapshot
- Ctrl-C stops the view and touches no worker
- `--shell=none` starts `watch` without a login shell's environment: when `watch`, `jq` or `uv` is not on Rex's own `PATH`, give their absolute paths or drop `--shell=none`
- Open the tab in the operator's project session, not a `team-<task>` session; `board` itself never opens, labels or closes a tab
