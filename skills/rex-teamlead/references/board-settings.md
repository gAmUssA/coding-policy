# Board Settings

Owner: `skills/rex-teamlead/rexlead/src/board.rs`, the only reader. The file is
operator-owned configuration under `rules/stateful-artifacts.md`'s operator-authored
carve-out: no component writes, generates, repairs or migrates it, and the operator
authors every change.

## Location

`<main checkout>/.rex-team/board.json`, read from the working copy of the main checkout
of the project's records, never from a linked worktree: a worker can edit its own copy,
not the operator's. The board does not read it from `HEAD` and does not require it to be
committed or clean. A symlinked `.rex-team` directory or `board.json`, a non-regular file,
or a file over `SETTINGS_MAX_BYTES` (64 KiB) is refused.

The file is display-only. It names the board's columns; it cannot define checks, commands,
stages, transitions, release evidence or backlog, and the board never executes or follows
anything in it.

## Schema, version 1

```json
{"schema_version": 1, "stages": [
  {"id": "develop", "label": "Develop", "includes": ["develop"]},
  {"id": "check", "label": "Check", "includes": ["check"]},
  {"id": "review", "label": "Review", "includes": ["review"]},
  {"id": "test", "label": "Test", "includes": ["test"]},
  {"id": "gate", "label": "Gate", "includes": ["gate"]},
  {"id": "needs-human", "label": "Needs human", "includes": ["needs-human"]}
]}
```

This is also the default the board uses when the file is missing.

| Field | Type | Since | Rule |
| --- | --- | --- | --- |
| `schema_version` | integer | 1 | `1`; a boolean is refused |
| `stages` | array | 1 | 1 to 6 column objects, shown in this order |
| `stages[].id` | string | 1 | `[a-z][a-z0-9-]{0,30}`, unique, never `unknown` |
| `stages[].label` | string | 1 | 1 to 80 characters, no leading or trailing space, no control, format, line or paragraph separator characters |
| `stages[].includes` | array | 1 | Non-empty, distinct, from `develop`, `check`, `review`, `test`, `gate`, `needs-human` |

Every field is required and no other key is accepted, at either level, and a key may not
repeat. Across all columns each of the six stages appears exactly once, so a project can
rename, reorder and combine columns without hiding a task. The board appends the system
column `unknown`, which the file can neither hide nor absorb.

## Reading Rules

- Missing file or `.rex-team` directory: the defaults, `settings.status: "default"`
- Valid file: its columns, `settings.status: "loaded"`
- Anything else: the defaults, `settings.status: "invalid"`, and `settings.error` naming the problem; the board still exits 0 and the `markdown` header shows the error
- A project with no main checkout has no file to read: `settings.status: "unavailable"`
- A `schema_version` above 1 is refused as newer, with the instruction to update coding-policy or set it to 1
- Version 1 introduces every field, so no field is gated on a later version; a later version keeps reading every version documented here, upgrades older files in memory only, and refuses a field used below the version that introduced it with a message naming the version to set
