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
  exit  : always 0. Anything it cannot read allows the stop and warns on
          stderr: a supervision nudge never wedges a handoff.
  reads : task records only; nothing is written, migrated or created.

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

from .team import Team, parse_time

#: The only record version this gate reads; an older record has no `lead_session`, a newer one is the owner's to read.
SUPPORTED_VERSION = 7


def _bare(session):
    return session[len("session:"):] if isinstance(session, str) and session.startswith("session:") else session


def _verified(stow):
    """Whether a stowed note is still the bytes that were stowed: a missing or changed note releases nothing."""
    try:
        return hashlib.sha256(Path(stow["path"]).read_bytes()).hexdigest() == stow["sha256"]
    except (OSError, KeyError, TypeError):
        return False


def evaluate(env, stderr):
    """The reason a bound lead may not stop yet, or None."""
    lead = _bare(env.get("REX_SESSION"))
    if not lead:
        return None
    home = Path(env.get("REX_TEAM_HOME") or Path.home() / ".rex-team")
    reasons = []
    for path in sorted(home.glob("*.json")):
        try:
            record = json.loads(path.read_text())
        except (OSError, json.JSONDecodeError):
            print("rex-team-stop: {} is unreadable — run `team status` on that task".format(path.name), file=stderr)
            continue
        if not isinstance(record, dict) or record.get("schema_version") != SUPPORTED_VERSION:
            # A non-owner reader treats any other version as no usable prior state and never migrates it.
            if isinstance(record, dict) and isinstance(record.get("schema_version"), int) and record["schema_version"] > SUPPORTED_VERSION:
                print("rex-team-stop: {} was written by a newer plugin — update coding-policy to gate it".format(path.name), file=stderr)
            continue
        if _bare(record.get("lead_session")) != lead:
            continue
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
            continue
        stowed = max(filter(None, (parse_time(s.get("at")) for s in record.get("stows") or [] if isinstance(s, dict) and _verified(s))), default=None)
        if stowed is not None and newest is not None and stowed >= newest:
            continue
        reasons.append("task {}: {}".format(task, "; ".join(
            ([ "no delivered report from " + ", ".join(sorted(pending))] if pending else [])
            + (["{} open obligation(s) in `team attention --task {}`".format(len(open_items), task)] if open_items else []))))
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
    # unparseable result; this catch prints one warning to stderr and allows
    # the stop, because a hook that cannot tell whether this terminal is bound
    # cannot justify holding it, and a propagating exception would break the
    # Stop contract for every handoff.
    except Exception as exc:  # noqa: BLE001 — outer-boundary-process-contract
        print("rex-team-stop: could not evaluate ({}) — the stop is allowed".format(type(exc).__name__), file=stderr)
        return 0
    if reason:
        stdout.write(json.dumps({"decision": "block", "reason": reason}) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
