"""Stop gate for a Rex team lead: no handoff while a worker's assignment is open.

A Claude Code and Codex `Stop` hook (hooks/rex-team-stop.sh). The gate binds to
the lead by its own terminal: a task record whose `lead_session` equals this
process's `REX_SESSION`, which `team up` writes. Any other session, and any
session with no such record, is allowed through untouched.

Contract:
  stdin : the agent's Stop JSON. Only `stop_hook_active` is read.
  env   : `REX_SESSION` (the lead's terminal), `REX_TEAM_HOME` (default
          `~/.rex-team`).
  stdout: on a block, one JSON object `{"decision":"block","reason":"<text>"}`;
          otherwise nothing.
  exit  : always 0. A record it cannot read, or a failure inside the gate,
          holds a lead that `team up` marked (`leads/<session id>`, version 1)
          once with a structured block that names the problem; any other
          terminal, and a Rex worker (`REX_TEAM_ROLE` set), is never held.
          The next stop in the chain is allowed, so the gate cannot wedge a
          handoff.
  reads : task records and `leads/` markers only; nothing is written,
          migrated or created.

Blocks, once per handoff chain (`stop_hook_active` allows immediately), while a
bound task has a worker whose latest assignment has no delivered report, or an
open obligation. A stowed note newer than every one of them releases it: the
handoff covers the round.
"""

import json
import os
import sys
from pathlib import Path

import hashlib

from .team import LEAD_MARKER, LEAD_MARKER_VERSION, SCHEMA_VERSION, Team, parse_time

#: The oldest record version this gate reads: an older record has no `lead_session`. Every later version
#: keeps the fields the gate reads; a version this plugin does not know is the owner's to read.
FIRST_VERSION = 7


def _bare(session):
    return session[len("session:"):] if isinstance(session, str) and session.startswith("session:") else session


def _verified(stow):
    """Whether a stowed note is still the bytes that were stowed: a missing or changed note releases nothing."""
    try:
        return hashlib.sha256(Path(stow["path"]).read_bytes()).hexdigest() == stow["sha256"]
    except (OSError, KeyError, TypeError):
        return False


def _task_reason(record, path, lead):
    """The reason one bound task holds the lead, or None; raises on a record it cannot read."""
    task = record.get("task", path.stem)
    pending, newest = [], None
    for role, worker in (record.get("workers") or {}).items():
        dispatches = worker.get("dispatches") if isinstance(worker, dict) else None
        if not dispatches:
            continue
        last = dispatches[-1]
        sent = parse_time(last.get("sent_at"))
        newest = max(filter(None, [newest, sent]), default=None)
        if not Team._delivery(last)[0]:
            pending.append(role)
    open_items = [e for e in record.get("attention") or [] if isinstance(e, dict) and e.get("resolved_at") is None]
    for entry in open_items:
        newest = max(filter(None, [newest, parse_time(entry.get("opened_at"))]), default=None)
    if not pending and not open_items:
        return None
    stowed = max(filter(None, (parse_time(s.get("at")) for s in record.get("stows") or [] if isinstance(s, dict) and _verified(s))), default=None)
    if stowed is not None and newest is not None and stowed > newest:
        return None
    return "task {}: {}".format(task, "; ".join(
        (["no delivered report from " + ", ".join(sorted(pending))] if pending else [])
        + (["{} open obligation(s) in `team attention --task {}`".format(len(open_items), task)] if open_items else [])))


#: What reading one record can raise: a path that is not a file, a field of the wrong shape, text that is not UTF-8.
UNREADABLE = (OSError, ValueError, KeyError, TypeError, AttributeError)


def marked_lead(env):
    """Whether this terminal is positively a lead: `team up` ran in it, which left `leads/<session id>`.

    `REX_SESSION` alone marks nothing (rules/agent-team-operation.md), and a worker (`REX_TEAM_ROLE`) never leads."""
    lead = _bare(env.get("REX_SESSION"))
    if not lead or env.get("REX_TEAM_ROLE") or not LEAD_MARKER.fullmatch(lead):
        return False
    home = Path(env.get("REX_TEAM_HOME") or Path.home() / ".rex-team")
    try:
        # A marker of another version is no usable state: it is never read as one and never migrated.
        return (home / "leads" / lead).read_text() == "schema_version: {}\n".format(LEAD_MARKER_VERSION)
    except (OSError, UnicodeDecodeError):
        return False


def evaluate(env, stderr):
    """The reason a lead in a Rex terminal may not stop yet, or None."""
    lead = _bare(env.get("REX_SESSION"))
    if not lead or env.get("REX_TEAM_ROLE"):
        # No Rex terminal, or a worker spawned by `team spawn`: never a lead.
        return None
    home = Path(env.get("REX_TEAM_HOME") or Path.home() / ".rex-team")
    reasons, unknown = [], []
    for path in sorted(home.glob("*.json")):
        try:
            record = json.loads(path.read_text())
            version = record.get("schema_version") if isinstance(record, dict) else None
            if type(version) is not int or not FIRST_VERSION <= version <= SCHEMA_VERSION:
                # A non-owner reader treats any other version as no usable prior state and never migrates it.
                if type(version) is int and version > SCHEMA_VERSION:
                    print("rex-team-stop: {} was written by a newer plugin — update coding-policy to gate it".format(path.name), file=stderr)
                continue
            if _bare(record.get("lead_session")) != lead:
                continue
            reason = _task_reason(record, path, lead)
        except UNREADABLE:
            # A record the gate cannot read might be this lead's: no verdict, so the stop is held once.
            unknown.append(path.stem)
            continue
        if reason:
            reasons.append(reason)
    if unknown and marked_lead(env):
        reasons.append("could not read {} — run `team status --task <task>` on each".format(", ".join(unknown)))
    if not reasons:
        return None
    return ("Rex team round still open — " + " | ".join(reasons)
            + ". Run `team wait` for each worker and `team attention`, or `team stow --task <task> --note <file>` a handoff note that covers them, then stop.")


def main(stdin=None, stdout=None, stderr=None, env=None):
    stdin = stdin if stdin is not None else sys.stdin
    stdout = stdout if stdout is not None else sys.stdout
    stderr = stderr if stderr is not None else sys.stderr
    env = os.environ if env is None else env
    try:
        try:
            payload = json.loads(stdin.read() or "{}")
        except json.JSONDecodeError:
            payload = {}
        if isinstance(payload, dict) and payload.get("stop_hook_active"):
            return 0
        reason = evaluate(env, stderr)
    # outer-boundary-process-contract: the agent's silent-failure shape is a
    # Stop hook that prints a traceback or exits non-zero, which it reads as an
    # unparseable result and allows the stop; this catch answers a Rex terminal
    # with one structured block naming the failure, and any other terminal with
    # nothing, because a propagating exception would break the Stop contract
    # for every handoff and the next stop in the chain is allowed anyway.
    except Exception as exc:  # noqa: BLE001 — outer-boundary-process-contract
        print("rex-team-stop: could not evaluate ({})".format(type(exc).__name__), file=stderr)
        if marked_lead(env):
            stdout.write(json.dumps({"decision": "block", "reason": "The Rex team Stop gate could not evaluate ({}) — run `team status --task <task>` for each task of this round, then stop; the next stop is allowed.".format(type(exc).__name__)}) + "\n")
        return 0
    if reason:
        stdout.write(json.dumps({"decision": "block", "reason": reason}) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
