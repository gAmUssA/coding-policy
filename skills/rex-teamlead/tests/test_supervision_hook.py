"""Tests for the Rex lead's Stop gate (rexlead/supervision_hook.py).

Task records are built here programmatically in a temporary REX_TEAM_HOME; no
Rex, no agent and no clock are involved (rules/testing-standards.md).
"""

import hashlib
import io
import json
import os as _os
import re
import shlex
import shutil
import subprocess
import sys as _sys
import tempfile
import unittest
from pathlib import Path
from typing import Any, Optional

_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
if _ROOT not in _sys.path:
    _sys.path.insert(0, _ROOT)

from rexlead import supervision_hook  # noqa: E402 — the path insert above must precede the package import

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

    def mark(self, session=LEAD):
        """What `team up` leaves in a lead's terminal: the marker the failure paths require."""
        (self.home / "leads").mkdir(exist_ok=True)
        (self.home / "leads" / supervision_hook._bare(session)).write_text("schema_version: 1\n")

    def write(self, rec):
        (self.home / (rec["task"] + ".json")).write_text(json.dumps(rec))

    def delivered(self, nonce="n1"):
        path = self.reports / ("done-" + nonce + ".md")
        path.write_text("task-nonce: {}\n\nbody\n".format(nonce))
        return path

    def note(self, name="note.md", text="handoff\n"):
        """A stowed-note record whose file exists and hashes to its `sha256`; `at` is set by the caller."""
        path = self.reports / name
        path.write_text(text)
        return {"id": "s1", "path": str(path), "sha256": hashlib.sha256(text.encode()).hexdigest()}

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
        stow = {**self.note(), "at": LATE}
        self.write(record(dispatches=[dispatch(self.undelivered(), sent=EARLY)], attention=[obligation(EARLY)], stows=[stow]))
        self.assertEqual(self.run_gate()[:2], (0, {}))

    def test_a_stowed_note_that_changed_or_vanished_releases_nothing(self):
        stow = {**self.note(), "at": LATE}
        self.write(record(dispatches=[dispatch(self.undelivered(), sent=EARLY)], stows=[stow]))
        Path(stow["path"]).write_text("edited\n")
        self.assertEqual(self.run_gate()[1]["decision"], "block")
        Path(stow["path"]).unlink()
        self.assertEqual(self.run_gate()[1]["decision"], "block")

    def test_every_version_from_the_first_the_gate_reads_up_to_the_current_one_is_gated(self):
        for version in range(supervision_hook.FIRST_VERSION, supervision_hook.SCHEMA_VERSION + 1):
            rec = record(dispatches=[dispatch(self.undelivered())])
            rec["schema_version"] = version
            self.write(rec)
            self.assertEqual(self.run_gate()[1]["decision"], "block", version)

    def test_a_record_of_another_version_is_no_usable_state(self):
        for version in (3, 6, supervision_hook.SCHEMA_VERSION + 1):
            rec = record(dispatches=[dispatch(self.undelivered())])
            rec["schema_version"] = version
            self.write(rec)
            code, out, err = self.run_gate()
            self.assertEqual((code, out), (0, {}), version)
            self.assertEqual("newer plugin" in err, version == supervision_hook.SCHEMA_VERSION + 1, version)

    def test_a_stowed_note_older_than_an_open_assignment_does_not_release(self):
        stow = {**self.note(), "at": EARLY}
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

    def test_an_unreadable_record_holds_a_lead_in_rex_once_and_names_it(self):
        self.mark()
        (self.home / "broken.json").write_text("{not json")
        self.write(record(dispatches=[dispatch(self.delivered())]))
        code, out, _ = self.run_gate()
        self.assertEqual((code, out["decision"]), (0, "block"))
        self.assertIn("could not read broken", out["reason"])
        self.assertEqual(self.run_gate(stdin=json.dumps({"stop_hook_active": True}))[:2], (0, {}))

    def test_an_unreadable_record_never_holds_a_terminal_outside_rex(self):
        (self.home / "broken.json").write_text("{not json")
        self.assertEqual(self.run_gate(session=None)[:2], (0, {}))

    def test_a_report_path_that_is_a_directory_holds_only_that_task_and_the_rest_still_gate(self):
        self.mark()
        folder = self.reports / "adir"
        folder.mkdir()
        self.write(record("t1", dispatches=[dispatch(folder)]))
        self.write(record("t2", dispatches=[dispatch(self.undelivered())]))
        reason = self.run_gate()[1]["reason"]
        self.assertTrue("task t2: no delivered report from dev" in reason and "could not read t1" in reason, reason)

    def test_a_dispatch_of_the_wrong_shape_is_unreadable_not_a_crash(self):
        self.mark()
        self.write(record(dispatches=["not a dispatch"]))
        out = self.run_gate()[1]
        self.assertIn("could not read t1", out["reason"])

    def run_with_env(self, env, stdin="{}"):
        out, err = io.StringIO(), io.StringIO()
        code = supervision_hook.main(io.StringIO(stdin), out, err, env)
        return code, (json.loads(out.getvalue()) if out.getvalue() else {}), err.getvalue()

    def test_a_failure_inside_the_gate_holds_a_marked_lead_once_and_nobody_else(self):
        # A record nested a hundred thousand levels deep raises an error no per-record handler names (RecursionError here):
        # a real input that reaches the catch-all, with no replaced collaborator.
        self.mark()
        (self.home / "deep.json").write_text("[" * 100000)
        env = {"REX_TEAM_HOME": str(self.home), "REX_SESSION": LEAD}
        held = self.run_with_env(env)
        named = re.search(r"could not evaluate \((\w+)\)", held[1]["reason"])
        # The exception class differs between Python versions; the hold names whichever one it was, in the reason and on stderr.
        self.assertEqual((held[0], held[1]["decision"], named is not None, named is not None and named.group(1) in held[2]), (0, "block", True, True))
        self.assertEqual(self.run_with_env(env, stdin=json.dumps({"stop_hook_active": True}))[:2], (0, {}))
        self.assertEqual(self.run_with_env({"REX_TEAM_HOME": str(self.home)})[:2], (0, {}))
        self.assertEqual(self.run_with_env({**env, "REX_TEAM_ROLE": "dev"})[:2], (0, {}))

    def test_a_rex_terminal_no_up_marked_is_never_held_by_an_unreadable_record_or_a_failure(self):
        (self.home / "broken.json").write_text("{not json")
        self.write(record(dispatches=[dispatch(self.delivered())]))
        self.assertEqual(self.run_gate()[:2], (0, {}))
        (self.home / "deep.json").write_text("[" * 100000)
        self.assertEqual(self.run_with_env({"REX_TEAM_HOME": str(self.home), "REX_SESSION": LEAD})[:2], (0, {}))

    def test_a_marker_that_is_empty_of_another_version_or_not_text_marks_nothing(self):
        (self.home / "broken.json").write_text("{not json")
        marker = self.home / "leads" / supervision_hook._bare(LEAD)
        (self.home / "leads").mkdir()
        for content in (b"", b"schema_version: 2\n", b"schema_version: 1", b"\xff\xfe", b"leader\n"):
            marker.write_bytes(content)
            self.assertEqual(self.run_gate()[:2], (0, {}), content)
        marker.write_text("schema_version: 1\n")
        self.assertEqual(self.run_gate()[1]["decision"], "block")

    def test_a_marker_for_another_terminal_marks_nothing_and_an_odd_session_id_has_no_marker(self):
        self.mark("session:somebody-else")
        (self.home / "broken.json").write_text("{not json")
        self.assertEqual(self.run_gate()[:2], (0, {}))
        for odd in ("session:../etc", "session:a b", "session:"):
            self.assertFalse(supervision_hook.marked_lead({"REX_SESSION": odd, "REX_TEAM_HOME": str(self.home)}), odd)

    def test_a_rex_worker_is_never_held_by_an_unreadable_record_or_an_open_round(self):
        self.mark()
        (self.home / "broken.json").write_text("{not json")
        self.write(record(dispatches=[dispatch(self.undelivered())]))
        worker_env = {"REX_TEAM_HOME": str(self.home), "REX_SESSION": LEAD, "REX_TEAM_ROLE": "dev", "REX_TEAM_TASK": "t1"}
        self.assertEqual(self.run_with_env(worker_env)[:2], (0, {}))
        (self.home / "deep.json").write_text("[" * 100000)
        self.assertEqual(self.run_with_env(worker_env)[:2], (0, {}))

    def test_a_stowed_note_with_the_same_instant_as_the_blocker_does_not_release(self):
        stow = {**self.note(), "at": EARLY}
        self.write(record(dispatches=[dispatch(self.undelivered(), sent=EARLY)], stows=[stow]))
        self.assertEqual(self.run_gate()[1]["decision"], "block")

    def test_garbage_stdin_or_an_empty_home_allow_the_stop(self):
        self.assertEqual(self.run_gate(stdin="not json")[:2], (0, {}))
        empty = Path(self.tmp.name) / "none"
        out, err = io.StringIO(), io.StringIO()
        self.assertEqual(supervision_hook.main(io.StringIO("{}"), out, err, {"REX_SESSION": LEAD, "REX_TEAM_HOME": str(empty)}), 0)
        self.assertEqual(out.getvalue(), "")

    def test_the_gate_never_writes_to_the_records(self):
        rec = record(dispatches=[dispatch(self.undelivered())])
        self.write(rec)
        before = (self.home / "t1.json").read_text()
        self.run_gate()
        self.assertEqual((self.home / "t1.json").read_text(), before)
        self.assertEqual(sorted(p.name for p in self.home.iterdir()), ["t1.json"])


REPO = Path(_ROOT).parent.parent


class Registered(unittest.TestCase):
    """The hook as each published manifest runs it: a copied tree whose path holds a space, the script at mode 0644."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.plugin = root / "installed plugin"
        shutil.copytree(Path(_ROOT) / "rexlead", self.plugin / "skills/rex-teamlead/rexlead", ignore=shutil.ignore_patterns("__pycache__"))
        (self.plugin / "hooks").mkdir()
        script = self.plugin / "hooks/rex-team-stop.sh"
        shutil.copyfile(REPO / "hooks/rex-team-stop.sh", script)
        script.chmod(0o644)
        self.home = root / "home"
        self.home.mkdir()
        self.reports = root
        self.project = root / "project"
        self.project.mkdir()

    def write(self, delivered):
        report = self.reports / "r.md"
        if delivered:
            report.write_text("task-nonce: n1\n")
        worker = {"agent": "claude", "window": "w", "block": "b", "worktree": "/w", "commit": "c",
                  "dispatches": [{"nonce": "n1", "report": str(report), "sent_at": EARLY}]}
        rec = {"schema_version": 7, "task": "t1", "repo": "/r", "base": "b", "session": "session:team", "workers": {"dev": worker},
               "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": LEAD}
        (self.home / "t1.json").write_text(json.dumps(rec))

    def registrations(self):
        manifest = json.loads((REPO / ".tessl-plugin/plugin.json").read_text())
        found = []
        for agent in ("claude-code", "codex"):
            entries = [item for group in manifest["nativeHooks"][agent]["Stop"] for item in group["hooks"] if "rex-team-stop.sh" in json.dumps(item)]
            self.assertEqual(len(entries), 1, agent)
            found.append((agent, entries[0], "${TESSL_PLUGIN_DIR}"))
        portable = json.loads((REPO / "hooks/hooks.json").read_text())
        entries = [item for group in portable["hooks"]["Stop"] for item in group["hooks"] if "rex-team-stop.sh" in json.dumps(item)]
        self.assertEqual(len(entries), 1)
        found.append(("hooks.json", entries[0], "${PLUGIN_ROOT}"))
        return found

    def run_registration(self, entry, variable, stdin="{}", cwd=None):
        expand = lambda value: value.replace(variable, str(self.plugin))
        argv = shlex.split(expand(entry["command"])) + [expand(arg) for arg in entry.get("args", [])]
        env = {**_os.environ, "REX_SESSION": LEAD, "REX_TEAM_HOME": str(self.home)}
        return subprocess.run(argv, input=stdin, env=env, cwd=cwd or self.project, capture_output=True, text=True, check=False)

    def test_every_registration_blocks_a_bound_lead_with_an_open_worker(self):
        self.write(delivered=False)
        for agent, entry, variable in self.registrations():
            with self.subTest(agent=agent):
                result = self.run_registration(entry, variable)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(json.loads(result.stdout)["decision"], "block")

    def test_every_registration_lets_a_lead_with_nothing_open_stop(self):
        self.write(delivered=True)
        for agent, entry, variable in self.registrations():
            with self.subTest(agent=agent):
                result = self.run_registration(entry, variable)
                self.assertEqual((result.returncode, result.stdout), (0, ""), result.stderr)

    def test_a_file_in_the_project_directory_named_like_an_imported_module_never_runs(self):
        self.write(delivered=False)
        (self.project / "json.py").write_text("import sys\nsys.stdout.write('shadowed')\n")
        (self.project / "rexlead").mkdir()
        (self.project / "rexlead" / "__init__.py").write_text("raise SystemExit('project code ran')\n")
        for agent, entry, variable in self.registrations():
            with self.subTest(agent=agent):
                result = self.run_registration(entry, variable)
                self.assertEqual(json.loads(result.stdout)["decision"], "block", result.stderr)
                self.assertNotIn("shadowed", result.stdout + result.stderr)

    def test_the_hook_leaves_no_bytecode_cache_in_the_installed_tree(self):
        self.write(delivered=False)
        _agent, entry, variable = self.registrations()[0]
        env_before = _os.environ.pop("PYTHONDONTWRITEBYTECODE", None)
        try:
            result = self.run_registration(entry, variable)
        finally:
            if env_before is not None:
                _os.environ["PYTHONDONTWRITEBYTECODE"] = env_before
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual([str(p.relative_to(self.plugin)) for p in self.plugin.rglob("__pycache__")], [])


if __name__ == "__main__":
    unittest.main()
