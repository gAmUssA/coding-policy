# Project Board

`board` prints one read-only snapshot of every Rex team task under `$REX_TEAM_HOME`,
grouped by project. The JSON contract, the stage rules and the record reading rules are
`skills/rex-teamlead/state-schema.md` Board; column settings are
`skills/rex-teamlead/references/board-settings.md`.

```bash
bash .tessl/plugins/gamussa/coding-policy/skills/rex-teamlead/rex-team.sh board [--project <path>] [--width <cells>]
```

- `--project` takes any path inside a checkout, a linked worktree included, and keeps that project plus the unresolved project; a file stands for the directory that holds it; exit 1 `project_unresolved` when it names no checkout
- `--width` is the cell width of `markdown`, 40 to 500, default 80; exit 2 outside it
- Exit 0 for a collected board, degraded rows and invalid settings included; exit 1 `board_unreadable` when `$REX_TEAM_HOME` exists but cannot be listed

A stage is the last activity the record shows, never live state: `board` does not ask Rex,
read reports or claim an agent is running. `gate` means the recorded check, review and test
all passed on the writer's candidate; it is not a release decision.

The usage section is the one live reading: one line per agent kind from a single bounded,
read-only `openusage` run (`skills/rex-teamlead/state-schema.md` Agent Usage). A missing or
failing `openusage` shows every kind as `unknown`, with its fixed reason in parentheses, and
never fails the board. The section
comes last: on a board taller than the pane, read it in the pager.

## Terminal View

Run the board live in a Rex tab with `watch`, an optional prerequisite of the view only, and
`skills/rex-teamlead/board-view.sh`, which needs `jq` and, to page, `less` (verified with
procps-ng `watch` 4.0.7 and `jq` 1.7.1; install them yourself, nothing installs them). Its header
carries the contract: arguments, width bounds and exit codes. The board itself needs Git 2.36 or
later, the first with `git worktree list -z`; an older Git leaves every task in the unresolved
project. `VIEW` is the installed `board-view.sh`'s absolute path and `PROJECT` the main checkout:

```bash
rex run -s "$PROJECT_SESSION" --shell=none --env REX_TEAM_HOME --focus=false --json --label "board · <project>" -- \
  watch --exec --no-color --errexit bash "$VIEW" live "$PROJECT"
```

- `watch` exports the pane's `COLUMNS` to the command on every run, a resize included; `live` takes its width from it and holds it within the bounds of `--width`, so a narrower pane wraps and a wider one leaves space instead of failing
- `--env REX_TEAM_HOME` copies your team home into the tab, which otherwise starts from Rex's environment and reads the default `~/.rex-team`; unset in your shell, it stays unset there
- `watch` reruns every two seconds and every run rereads the records and settings, and runs `openusage` once; the header carries the snapshot time
- `--shell=none` may leave `openusage` off the tab's `PATH`: add `--env REX_TEAM_OPENUSAGE_BIN` with its absolute path set in your shell, or usage shows `unknown`
- `--errexit` stops on a failed run, so a broken board never keeps showing an old snapshot
- Ctrl-C stops the view and touches no worker
- `watch` shows only what fits the pane and cannot scroll: rows past the bottom are clipped, though the pinned needs-human line stays near the top. Read the whole snapshot once in a pager:

```bash
bash "$VIEW" page "$PROJECT" "${COLUMNS:-80}"
```

- Your shell expands `${COLUMNS:-80}` and passes it as the width: an interactive shell does not export `COLUMNS` to the commands it runs
- A failed board opens no pager: its error stays on stderr and the command exits non-zero
- The pager writes nothing: `less` runs in its secure mode with no history file, no input preprocessor and no lesskey file, so your own `less` key bindings do not apply there
- A column combining several stages names each row's recorded stage (`stage:check`)
- `--shell=none` starts `watch` without a login shell's environment: when `watch`, `jq` or `uv` is not on Rex's own `PATH`, drop `--shell=none` so the tab's login shell finds them
- Open the tab in the operator's project session, not a `team-<task>` session; `board` itself never opens, labels or closes a tab
