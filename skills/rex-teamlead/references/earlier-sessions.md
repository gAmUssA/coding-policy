# Earlier team sessions

Used by `skills/rex-teamlead/SKILL.md` Step 2. Selection is
`skills/rex-teamlead/earlier-sessions.sh`, read-only; its header carries the contract.

```bash
bash "${REX_TEAMLEAD_DIR:?}/earlier-sessions.sh" --repo <repo-path> --task <task> --session <session from up>
```

## Report

- `sessions` empty and `incomplete` empty: say nothing.
- `sessions` not empty: report one line per entry: `task`, the full `session`, `state`. Add: `Close one only if you want to, by its id. Closing ends every program in it.`
- `incomplete` not empty: add one line, `Earlier-session check incomplete:` with its reasons.
- The script exits non-zero: add one line, `Earlier-session check did not run:` with its error message.
- Ask nothing else and do not wait for an answer. Return to the skill.

## Close one

- This offer and the Step 23 offer are separate. A yes to one never authorizes the other.
- Act only on the operator's explicit yes for a particular reported session id. Silence, a general "clean up" and a yes for another id close nothing.
- Recheck that id: run the command above with `--id <session>` added.
- Go on only if `sessions` holds that id. Otherwise leave it open and tell the operator it no longer qualifies or could not be checked.
- Warn that `rex session kill` ends every program in the session, including background jobs the check cannot see.
- Then run `rex session kill <session>` with that full id, once, for that id alone.
- Never close the lead's own session or the current task's session this way.
