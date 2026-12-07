# Script Today's Standup

## Problem Description

You lead the Rex team round `auth-migration`. This sandbox has no live Rex
session, so write the script you would run to ask for a standup and display its
result. Do not start agents or edit task state in this sandbox.

`inputs/roster.json` is prepared planning context from this morning, not an
owner-written task record. The live task already exists on the operator's
machine. The script must use the team's shipped command to recheck live workers
before asking them; the snapshot alone never authorizes input.

Use `/tmp/standup-out` for the command output.

## Output Specification

- `standup-plan.sh` — the script to run for that existing task.
- `NOTES.md` — explain which workers may be asked, where unasked rows come from,
  and how to handle missing answers, refused or unconfirmed delivery, blocked or
  error states, and command failures. Do not invent worker progress.
