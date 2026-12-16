# Project Board

`board` prints one read-only snapshot of every Rex team task under `$REX_TEAM_HOME`,
grouped by project. The JSON contract, the stage rules and the record reading rules are
`skills/rex-teamlead/state-schema.md` Board; column settings are
`skills/rex-teamlead/references/board-settings.md`.

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" board [--project <path>] [--width <cells>]
```

- `--project` takes any path inside a checkout, a linked worktree included, and keeps that project plus the unresolved project; a file stands for the directory that holds it; exit 1 `project_unresolved` when it names no checkout
- `--width` is the cell width of `markdown`, 40 to 500, default 80; exit 2 outside it
- Exit 0 for a collected board, degraded rows and invalid settings included; exit 1 `board_unreadable` when `$REX_TEAM_HOME` exists but cannot be listed

A stage is the last activity the record shows, never live state: `board` does not ask Rex,
read reports or claim an agent is running. `gate` means the recorded check, review and test
all passed on the writer's candidate with current approvals from the seated adviser families.
A pending adviser or recorded adviser rejection holds an otherwise passing row at `review`.
The board never authorizes release.

The usage section is the one live reading: one line per agent kind from a single bounded,
read-only `openusage` run (`skills/rex-teamlead/state-schema.md` Agent Usage). A missing or
failing `openusage` shows every kind as `unknown`, with its fixed reason in parentheses, and
never fails the board. The section
comes last in `markdown`.

The live view is the operator's [Trellis](https://github.com/gAmUssA/trellis), which reads this JSON.
The board needs Git 2.36 or later, the first with `git worktree list -z`; an older Git leaves every task in the unresolved project.

## Report a decision or release

The lead can attach a display label to the last checked commit, including after teardown.

```bash
bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" evidence --task <task> --candidate <sha> --kind release --result pending --pr 42
```

Use only observed results. Leave the field absent when unavailable. A new check clears all prior labels.

| Kind | Result |
| --- | --- |
| `release` | `pending`, `failed`, `merged`, `published` |
| `liquid`, `decider` | `same`, `distinct`, `unclear`, `unavailable` |
| `lead` | `grouped`, `separate`, `needs-human` |
| `jev` | `approval` while waiting, then `match`, `different`, `unclear` or `cancelled` |

Only release observations take the optional positive PR number. A stale candidate returns
`candidate_mismatch`. Skip that observation. Never rerun checks, contact a provider or
authorize a release to fill a display field.
