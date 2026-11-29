"""Tests for the Rex lead's Stop gate (rexlead/supervision_hook.py).

Task records are built here programmatically in a temporary REX_TEAM_HOME; no
Rex, no agent and no clock are involved (rules/testing-standards.md).
"""

import io
import json
import os as _os
import sys as _sys
import tempfile
import unittest
from pathlib import Path
from typing import Any, Optional

_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
if _ROOT not in _sys.path:
    _sys.path.insert(0, _ROOT)

from rexlead import supervision_hook  # noqa: E402

LEAD = "session:01a1b968-0000-7000-8000-000000000001"
EARLY, LATE = "2026-11-07T12:00:00+00:00", "2026-11-07T13:00:00+00:00"


def record(task="t1", lead: Optional[str] = LEAD, dispatches=None, attention=None, stows=None):
    worker = {"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c", "dispatches": dispatches or []}
    return {"schema_version": 7, "task": task, "repo": "/r", "base": "b", "session": "session:team", "workers": {"dev": worker},
            "diagnoses": [], "ledger": [], "attention": attention or [], "stows": stows or [], "lead_session": lead}


def dispatch(report, nonce="n1", sent=EARLY):
    return {"nonce": nonce, "report": str(report), "sent_at": sent}


def obligation(at=EARLY):
    return {"id": "a1", "kind": "stall", "role": "dev", "detail": "d", "opened_at": at, "resolved_at": None, "resolution": None}


class Gate(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name) / "home"
        self.home.mkdir()
        self.reports = Path(self.tmp.name)

    def write(self, rec):
        (self.home / (rec["task"] + ".json")).write_text(json.dumps(rec))

    def delivered(self, nonce="n1"):
        path = self.reports / ("done-" + nonce + ".md")
        path.write_text("task-nonce: {}\n\nbody\n".format(nonce))
        return path

    def undelivered(self):
        return self.reports / "missing.md"

    def run_gate(self, session: Optional[str] = LEAD, stdin: str = "{}") -> "tuple[int, dict[str, Any], str]":
        env = {"REX_TEAM_HOME": str(self.home)}
        if session is not None:
            env["REX_SESSION"] = session
        out, err = io.StringIO(), io.StringIO()
        code = supervision_hook.main(io.StringIO(stdin), out, err, env)
        return code, (json.loads(out.getvalue()) if out.getvalue() else {}), err.getvalue()

    def test_a_worker_with_no_delivered_report_blocks_the_bound_lead(self):
        self.write(record(dispatches=[dispatch(self.undelivered())]))
        code, out, _ = self.run_gate()
        self.assertEqual((code, out["decision"]), (0, "block"))
        self.assertIn("task t1: no delivered report from dev", out["reason"])

    def test_a_delivered_report_and_nothing_open_lets_the_lead_stop(self):
        self.write(record(dispatches=[dispatch(self.delivered())]))
        self.assertEqual(self.run_gate()[:2], (0, {}))

    def test_an_open_obligation_blocks_and_names_the_command_that_lists_it(self):
        self.write(record(dispatches=[dispatch(self.delivered())], attention=[obligation()]))
        out = self.run_gate()[1]
        self.assertIn("1 open obligation(s) in `team attention --task t1`", out["reason"])

    def test_a_resolved_obligation_does_not_block(self):
        done = {**obligation(), "resolved_at": LATE, "resolution": "recovered"}
        self.write(record(dispatches=[dispatch(self.delivered())], attention=[done]))
        self.assertEqual(self.run_gate()[:2], (0, {}))

    def test_a_stowed_note_newer_than_everything_open_releases_the_lead(self):
        stow = {"id": "s1", "path": "/n.md", "sha256": "0" * 64, "at": LATE}
        self.write(record(dispatches=[dispatch(self.undelivered(), sent=EARLY)], attention=[obligation(EARLY)], stows=[stow]))
        self.assertEqual(self.run_gate()[:2], (0, {}))

    def test_a_stowed_note_older_than_an_open_assignment_does_not_release(self):
        stow = {"id": "s1", "path": "/n.md", "sha256": "0" * 64, "at": EARLY}
        self.write(record(dispatches=[dispatch(self.undelivered(), sent=LATE)], stows=[stow]))
        self.assertEqual(self.run_gate()[1]["decision"], "block")

    def test_a_session_that_is_not_the_bound_lead_is_never_gated(self):
        self.write(record(dispatches=[dispatch(self.undelivered())]))
        self.assertEqual(self.run_gate(session="session:someone-else")[:2], (0, {}))
        self.assertEqual(self.run_gate(session=None)[:2], (0, {}))

    def test_the_binding_ignores_the_session_prefix(self):
        self.write(record(lead=LEAD.replace("session:", ""), dispatches=[dispatch(self.undelivered())]))
        self.assertEqual(self.run_gate()[1]["decision"], "block")

    def test_an_unbound_record_is_never_gated(self):
        self.write(record(lead=None, dispatches=[dispatch(self.undelivered())]))
        self.assertEqual(self.run_gate()[:2], (0, {}))

    def test_the_gate_blocks_once_per_handoff_chain(self):
        self.write(record(dispatches=[dispatch(self.undelivered())]))
        self.assertEqual(self.run_gate(stdin=json.dumps({"stop_hook_active": True}))[:2], (0, {}))

    def test_two_bound_tasks_are_both_named(self):
        self.write(record("t1", dispatches=[dispatch(self.undelivered())]))
        self.write(record("t2", dispatches=[dispatch(self.undelivered())]))
        reason = self.run_gate()[1]["reason"]
        self.assertTrue("task t1" in reason and "task t2" in reason)

    def test_an_unreadable_record_warns_and_the_rest_still_gate(self):
        (self.home / "broken.json").write_text("{not json")
        self.write(record(dispatches=[dispatch(self.undelivered())]))
        code, out, err = self.run_gate()
        self.assertEqual((code, out["decision"], "broken.json" in err), (0, "block", True))

    def test_garbage_stdin_or_an_empty_home_allow_the_stop(self):
        self.assertEqual(self.run_gate(stdin="not json")[:2], (0, {}))
        empty = Path(self.tmp.name) / "none"
        out, err = io.StringIO(), io.StringIO()
        self.assertEqual(supervision_hook.main(io.StringIO("{}"), out, err, {"REX_SESSION": LEAD, "REX_TEAM_HOME": str(empty)}), 0)
        self.assertEqual(out.getvalue(), "")

    def test_the_gate_never_writes_to_the_records(self):
        rec = record(dispatches=[dispatch(self.undelivered())])
        rec["schema_version"] = 3
        self.write(rec)
        before = (self.home / "t1.json").read_text()
        self.run_gate()
        self.assertEqual((self.home / "t1.json").read_text(), before)
        self.assertEqual(sorted(p.name for p in self.home.iterdir()), ["t1.json"])


if __name__ == "__main__":
    unittest.main()
