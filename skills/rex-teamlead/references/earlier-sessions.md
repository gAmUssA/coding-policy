# Earlier team sessions

Used by `skills/rex-teamlead/SKILL.md` Step 2. Selection is
`skills/rex-teamlead/earlier-sessions.sh`, read-only; its header carries the contract.

```bash
bash "${REX_TEAMLEAD_DIR:?}/earlier-sessions.sh" --repo <repo-path> --task <task> --session <session from up>
```

## Report

- `sessions` empty and `incomplete` empty: say nothing.
- `sessions` not empty: report one line per entry: `task`, the full `session`, `state`. Add: `An idle or empty session may belong to another lead between assignments. Confirm the round is finished and name the full ID to close it. Closing ends every program in it.`
- `incomplete` not empty: add one line, `Earlier-session check incomplete:` with its reasons.
- The script exits non-zero: add one line, `Earlier-session check did not run:` with its error message.
- Ask nothing else and do not wait for an answer. Return to the skill.

## Close one

- This offer and the Step 23 offer are separate. A yes to one never authorizes the other.
- Require the operator to confirm both that the round has finished and that they want to close that specific reported id. A live lead terminal can outlast a round. Neither its presence nor an idle shell proves completion. Silence, a general "clean up" and a yes for another id close nothing.
- Recheck that id: run the command above with `--id <session>` added.
- Go on only if `sessions` still holds the same task and id. Otherwise leave it open and tell the operator it no longer qualifies or could not be checked.
- Warn that `rex session kill` ends every program in the session, including background jobs the check cannot see.
- Then run `rex session kill <session>` with that full id, once, for that id alone.
- Never close the lead's own session or the current task's session this way.
