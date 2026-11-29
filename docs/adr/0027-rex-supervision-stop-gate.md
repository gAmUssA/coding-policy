# Rex Supervision Stop Gate

## Status

superseded by 0029

## Date

2026-11-29

## Context

ADR 0019 slice 8. The Herdr lead cannot finish while enrolled assignments run: a native `Stop` hook gates the exact bound lead, and a saved pause or handoff releases it. ADR 0016 recorded the Rex lead as having no such backstop, so a lead could end its turn with a worker still working or an obligation unanswered.

Options considered:

- **Port Herdr's supervision enrollment and bindings.** Versioned bindings with migrations that grew review round after review round, built on pane identity.
- **Bind the round to the lead's own terminal and read the task records.** `team up` already runs in the lead's terminal and the record already holds every dispatch, report path and obligation.
- **No gate; rely on the skill's instruction to wait.** A lead that forgets finishes anyway.

## Decision

- The task record is `schema_version` 7 with `lead_session`, the `REX_SESSION` of the terminal where `up` last ran (null outside Rex). A replaced lead binds the round by running `up` in its own terminal.
- `hooks/rex-team-stop.sh` runs `rexlead.supervision_hook` as a Claude Code and Codex `Stop` hook. It gates only a terminal whose `REX_SESSION` equals a record's `lead_session`; every other session passes untouched.
- It blocks once per handoff chain (`stop_hook_active` allows) while a bound task has a worker whose latest dispatch has no delivered report, or an open obligation. A stowed note newer than every one of them releases it.
- It reads task records only: it writes, migrates and creates nothing, accepts only `schema_version` 7, and counts a stowed note only while its file still hashes to the recorded `sha256`. A record it cannot read, and any failure inside the gate, holds a lead in a Rex terminal once with a structured block that names the problem, and never holds a terminal outside Rex; the next stop in the chain is allowed, so the gate cannot wedge a handoff. A stowed note must be strictly newer than what it covers. A missing `python3` cannot say whether the terminal is bound, so the wrapper warns and allows.
- Both Rex and Herdr wrappers run Python with `-P`, so the project directory the agent runs hooks in never reaches `sys.path`.

## Consequences

- Easier: a lead cannot end a round with a running worker or an unanswered obligation by accident, and a handoff note is the sanctioned way out.
- Harder: the gate reads each record's last-seen state without asking Rex, so it never sees a live recovery; so a worker that stalled and was re-checked live still blocks until its dispatch is delivered or a newer note is stowed; the match of `REX_SESSION` to the Rex terminal is unverified against a live Rex in this slice.
- Later work must honor: any new field the gate reads is a schema change and a hook-test change together.
