"""The live Rex team roster for hooks/rex-team-status.sh.

Contract:
  env   : `REX_TEAM_HOME` (default `~/.rex-team`), `REX_BLOCK` (the caller's own
          pane, never listed), `SESSION_START_CHILD_DEADLINE_SEC` (the budget all
          `rex` calls share). `REX_TEAM_REX_BIN` overrides the `rex` binary.
  reads : task records only, as a non-owner: nothing is written, migrated or
          locked, and a record of any other version is skipped with a warning
          (skills/rex-teamlead/state-schema.md Session-Start Reader).
  stdout: one `{"additionalContext": "Session-start status — rex team: ..."}`
          object listing each live worker as `<task>/<role> (<agent>) <state>`,
          or nothing. A worker is named only once Rex lists its tab; those in a
          session Rex cannot list are counted as unknown. A state Rex cannot
          vouch for, including one older than the latest assignment, is `unknown`.
  exit  : 0.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from datetime import datetime
from pathlib import Path
from typing import cast

#: The one record version read; an older record is its owner's to migrate.
SCHEMA_VERSION = 12
STATES = ("idle", "working", "blocked", "done", "error")
NAME = re.compile(r"[a-z][a-z0-9-]{0,40}")
MARKER = "Session-start status — rex team: "
DEFAULT_BUDGET_SEC = 45.0
#: Held back from the deadline so the status is printed before the hook is stopped.
MARGIN_SEC = 5.0
TERMINAL = "com.superlogical.terminal"


def warn(message: str) -> None:
    print("rex-team-status: " + message, file=sys.stderr)


def recorded(home: Path) -> list[tuple[str, str, str, str, str, str | None]]:
    """`(session, task, role, agent, block, sent_at)` of every recorded worker."""
    rows: list[tuple[str, str, str, str, str, str | None]] = []
    for path in sorted(home.glob("*.json")):
        try:
            record = json.loads(path.read_text(encoding="utf-8"))
            version = record["schema_version"]
            if version != SCHEMA_VERSION:
                if type(version) is int and version < SCHEMA_VERSION:
                    warn(f"{path.name} is an older record — run `team status --task {path.stem}` to migrate it")
                else:
                    warn(f"{path.name} has an unknown schema_version — update coding-policy to list it")
                continue
            for role, worker in sorted(record["workers"].items()):
                dispatches = worker["dispatches"]
                sent = str(dispatches[-1]["sent_at"]) if dispatches else None
                names = (path.stem, str(role), str(worker["agent"]))
                if not all(NAME.fullmatch(n) for n in names):
                    warn(f"{path.name} names a task, role or agent outside [a-z0-9-] — skipped")
                    continue
                rows.append((str(record["session"]), *names, str(worker["block"]), sent))
        except (OSError, ValueError, KeyError, TypeError, AttributeError) as exc:
            warn(f"could not read {path.name} ({type(exc).__name__}) — run `team status --task {path.stem}`")
    return rows


class Rex:
    def __init__(self, binary: str, budget: float) -> None:
        self.binary = binary
        self.deadline = time.monotonic() + budget

    def json(self, args: list[str]) -> object:
        """The call's parsed output, or None when Rex gave no usable answer in time."""
        left = self.deadline - time.monotonic()
        if left <= 0:
            return None
        try:
            done = subprocess.run([self.binary, *args], capture_output=True, text=True, timeout=left, check=False)
            return json.loads(done.stdout) if done.returncode == 0 else None
        except (OSError, ValueError, subprocess.TimeoutExpired):
            return None


def listed(value: object, key: str, field: str) -> set[str] | None:
    try:
        items = cast("list[dict[str, object]]", cast("dict[str, object]", value)[key])
        return {str(item[field]) for item in items}
    except (KeyError, TypeError):
        return None


def state_of(value: object, sent_at: str | None) -> str:
    """The root program status, `unknown` unless it is current for the latest assignment."""
    try:
        records = cast("list[dict[str, object]]", cast("dict[str, object]", value)["records"])
        root = next(r for r in records if not r.get("id"))
        state = str(root["state"])
        if state not in STATES:
            return "unknown"
        if sent_at is not None and datetime.fromisoformat(str(root["updated_at"])) < datetime.fromisoformat(sent_at):
            return "unknown"
        return state
    except (KeyError, TypeError, ValueError, AttributeError, StopIteration):
        return "unknown"


def lua(session: str, script: str) -> list[str]:
    return ["do", "-s", session, "-e", script]


def roster(rows: list[tuple[str, str, str, str, str, str | None]], rex: Rex, own_block: str) -> str | None:
    sessions = listed(rex.json(["ls", "--json"]), "sessions", "session_id")
    if sessions is None:
        return f"state unknown, `rex ls` gave no answer ({len(rows)} recorded workers)"
    blocks: dict[str, set[str] | None] = {}
    live: list[str] = []
    unverified = 0
    for session, task, role, agent, block, sent_at in rows:
        if session not in sessions or block == own_block:
            continue
        if session not in blocks:
            blocks[session] = listed(rex.json(lua(session, "return rex.session.list_blocks{}")), "blocks", "block_id")
        present = blocks[session]
        if present is None:
            unverified += 1  # a record alone never names a live worker
            continue
        if block not in present:
            continue
        state = "unknown"
        if re.fullmatch(r"[A-Za-z0-9:-]+", block):
            script = f"return rex.block.call('{TERMINAL}', 'program_status', {{block_id = '{block}'}})"
            state = state_of(rex.json(lua(session, script)), sent_at)
        live.append(f"{task}/{role} ({agent}) {state}")
    if unverified:
        live.append(f"{unverified} recorded worker(s) unknown, Rex did not list their tabs")
    return ", ".join(live) or None


def main() -> int:
    env = os.environ
    rows = recorded(Path(env.get("REX_TEAM_HOME") or Path.home() / ".rex-team"))
    if not rows:
        return 0
    try:
        budget = float(env.get("SESSION_START_CHILD_DEADLINE_SEC") or DEFAULT_BUDGET_SEC)
    except ValueError:
        budget = DEFAULT_BUDGET_SEC
    rex = Rex(env.get("REX_TEAM_REX_BIN") or "rex", max(budget - MARGIN_SEC, 1.0))
    line = roster(rows, rex, env.get("REX_BLOCK") or "")
    if line:
        print(json.dumps({"additionalContext": MARKER + line}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
