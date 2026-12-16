# Earlier team sessions

Used by `skills/rex-teamlead/SKILL.md` Step 2. Every command here reads, except the
`rex session kill` in Close one.

## Check eligibility

1. Read this project's records: `bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" board --project <repo-path>`.
2. Read the live sessions: `rex ls --json`.
3. Take each `projects[].tasks[]` row whose `session` equals a live `session_id`, compared as the full `session:<uuid>`. A session label or a `team-<task>` name matches nothing.
4. Drop the current task, the `session` that `up` returned and the lead's own session (`session_id` from `rex whoami --json`).
5. Drop a row with an `error` or with `open_attention` other than 0. Never run another command on an `error` row's task.
6. Run `bash "${REX_TEAMLEAD_DIR:?}/rex-team.sh" status --task <that-task>` and drop the row unless `workers` is an empty object.
7. Drop the session if any other row naming it was dropped or belongs to the current task.
8. List its blocks: `rex block ls --session <session> --json --short=false`.
9. For each block run `rex block call --block <block_id> process` and `rex block call --block <block_id> program_status`. Drop the session unless every block's `foreground.name` is a plain shell (`zsh`, `bash`, `fish` or `sh`) and its `records` is an empty list.

A session with no blocks looks empty. A session whose blocks all pass step 9 looks idle.
A failed command, a missing field or a value not described here is unknown: drop the
session. Never read a tab's screen, a tab count or a label in place of these fields.

## Report

- No session left: print nothing about it, including failures of the commands above.
- Otherwise report once, one line per session: task, full session id, `idle` or `empty`.
- Add: `Close one only if you want to, by its id. Closing ends every program in it.`
- Ask nothing else and do not wait for an answer. Return to the skill.

## Close one

- This offer and the Step 23 offer are separate. A yes to one never authorizes the other.
- Act only on the operator's explicit yes for a particular reported session id. Silence, a general "clean up" and a yes for another id close nothing.
- Run Check eligibility again for that id. If it no longer passes, or cannot be checked, leave it open and say what changed.
- Warn that `rex session kill` ends every program in the session, including background jobs this check cannot see.
- Then run `rex session kill <session>` with that full id, once, for that id alone.
- Never close the lead's own session or the current task's session this way.
