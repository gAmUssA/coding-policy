"""Tests for the read-only `board` command (rexlead/board.py through rexlead/team.py `main`).

Records, settings files and git repositories are real files in temporary
directories; `git` runs for real. The clock is injected. Nothing starts Rex.
"""

import os as _os
import sys as _sys

_ROOT = _os.path.dirname(_os.path.dirname(_os.path.abspath(__file__)))
if _ROOT not in _sys.path:
    _sys.path.insert(0, _ROOT)

import datetime as dt
import fcntl
import io
import json
import os
import pty
import re
import select
import shutil
import stat
import struct
import subprocess
import tempfile
import termios
import unicodedata
import unittest
from pathlib import Path
from unittest import mock

from rexlead import board as boardmod
from rexlead import team as teammod

NOW = dt.datetime(2026, 12, 7, 14, 32, 5, tzinfo=dt.timezone.utc)
VIEW = Path(_ROOT) / "board-view.sh"


def documented_line(pattern, what):
    """The command references/board.md documents, matched by `pattern`, to run as written with `VIEW`, `PROJECT` and `COLUMNS` set."""
    found = re.search(pattern, (Path(_ROOT) / "references" / "board.md").read_text(), re.M)
    if found is None:
        raise AssertionError("references/board.md no longer documents the {}".format(what))
    return found.group(1)


#: What `watch --exec --no-color --errexit` runs on every refresh in the live tab.
WATCHED = documented_line(r'^\s*watch --exec --no-color --errexit (bash "\$VIEW" live "\$PROJECT")$', 'watched command `bash "$VIEW" live "$PROJECT"`')
PAGER_LINE = documented_line(r'^(bash "\$VIEW" page "\$PROJECT" "\$\{COLUMNS:-80\}")$', 'pager line `bash "$VIEW" page ...`')
#: Seconds one pty read may wait before the pager counts as hung; a guard, never an assertion.
PTY_READ_GUARD_SEC = 30


def drive_pager(argv, env, cwd, keys, ready):
    """Run `argv` on a 24x80 pty, type `keys` once `ready` shows, and return `(exit code, everything shown)`."""
    pid, fd = pty.fork()
    if pid == 0:
        try:
            fcntl.ioctl(0, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
            os.chdir(cwd)
            os.execvpe(argv[0], argv, env)
        finally:
            os._exit(127)
    shown = b""

    def pump(until):
        nonlocal shown
        while until is None or until not in shown:
            if not select.select([fd], [], [], PTY_READ_GUARD_SEC)[0]:
                return
            try:
                chunk = os.read(fd, 65536)
            except OSError:  # EIO once the child has exited on Linux
                return
            if not chunk:
                return
            shown += chunk

    try:
        pump(ready)
        if ready in shown:
            os.write(fd, keys)
        pump(None)
    finally:
        os.close(fd)
    _, status = os.waitpid(pid, 0)
    return os.waitstatus_to_exitcode(status), shown.decode(errors="replace")


CONTROL = ("\x1b", "\x07", "\x9b", "‮", " ", "\x00")


def at(minute):
    return "2026-12-07T12:{:02d}:00+00:00".format(minute)


def dispatch(minute):
    return {"nonce": "n{}".format(minute), "report": "/tmp/r{}.md".format(minute), "sent_at": at(minute)}


def worker(dispatches=(), branch=None, check=None):
    w = {"agent": "claude", "window": "window:1", "block": "block:1", "worktree": "/tmp/w", "commit": "abc",
         "dispatches": [dispatch(m) for m in dispatches], "allow_all": True}
    if branch:
        w["branch"] = branch
    if check:
        w["check"] = check
    return w


def record(task, repo, version=12, workers=None, attention=None, ledger=None):
    r = {"schema_version": version, "task": task, "repo": repo, "base": "abc", "session": "session:s-" + task,
         "workers": workers or {}, "retros": [], "lead_session": None, "attention": attention or [], "stows": [],
         "ledger": ledger or [], "diagnoses": []}
    if version < 9:
        for w in r["workers"].values():
            w.pop("allow_all", None)
    if version < 8:
        del r["retros"]
    if version < 7:
        del r["lead_session"]
    return r


def obligation(ident, minute, resolved=False):
    return {"id": ident, "kind": "stall", "role": "dev", "detail": "d", "opened_at": at(minute),
            "resolved_at": at(minute + 1) if resolved else None, "resolution": "done" if resolved else None}


def verdict(role, candidate, value, minute):
    return {"event": "verdict", "at": at(minute), "role": role, "candidate": candidate, "verdict": value, "report": "/tmp/x.md"}


def git(*args, cwd=None):
    subprocess.run(["git", *args], cwd=cwd, check=True, capture_output=True)


def make_repo(path):
    path.mkdir(parents=True)
    git("init", "-q", "-b", "main", str(path))
    git("-c", "user.name=t", "-c", "user.email=t@example.com", "commit", "-q", "--allow-empty", "-m", "init", cwd=path)
    return str(path.resolve())


def snapshot(root):
    """Every entry under `root` with its type, size and modification time."""
    out = {}
    for dirpath, dirnames, filenames in os.walk(root):
        for name in dirnames + filenames:
            path = os.path.join(dirpath, name)
            info = os.lstat(path)
            out[path] = (stat.S_IFMT(info.st_mode), info.st_size, info.st_mtime_ns)
    return out


def width_of(line):
    return sum(0 if unicodedata.combining(c) else 2 if unicodedata.east_asian_width(c) in ("W", "F") else 1 for c in line)


class BoardCase(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp()).resolve()
        self.home = self.tmp / "home"
        self.home.mkdir()
        self.main_repo = make_repo(self.tmp / "proj")

    def tearDown(self):
        for dirpath, _, _ in os.walk(self.tmp):
            os.chmod(dirpath, 0o755)
        shutil.rmtree(self.tmp)

    def put(self, rec, name=None):
        (self.home / ((name or rec["task"]) + ".json")).write_text(json.dumps(rec))

    def run_board(self, *args, home=None, now=NOW):
        out, err = io.StringIO(), io.StringIO()
        code = teammod.main(["board", *args], stdout=out, stderr=err, env={"REX_TEAM_HOME": str(home or self.home)}, now=lambda: now)
        return code, out.getvalue(), err.getvalue()

    def board(self, *args):
        code, out, err = self.run_board(*args)
        self.assertEqual((code, err), (0, ""), err)
        self.assertEqual(out.count("\n"), 1)
        return json.loads(out)

    def tasks(self, result):
        return {row["task"]: row for project in result["projects"] for row in project["tasks"]}


class Grouping(BoardCase):
    def test_linked_worktrees_group_under_their_main_checkout(self):
        linked = self.tmp / "wt" / "proj-dev"
        git("worktree", "add", "-q", "-b", "team/a-dev", str(linked), cwd=self.main_repo)
        self.put(record("a", str(linked)))
        self.put(record("b", self.main_repo))
        result = self.board()
        self.assertEqual([p["repo"] for p in result["projects"]], [self.main_repo])
        self.assertEqual([t["task"] for t in result["projects"][0]["tasks"]], ["a", "b"])
        self.assertEqual(result["projects"][0]["name"], "proj")

    def test_same_name_clones_stay_separate_and_sort_by_path(self):
        other = make_repo(self.tmp / "zz" / "proj")
        self.put(record("a", other))
        self.put(record("b", self.main_repo))
        result = self.board()
        self.assertEqual([p["repo"] for p in result["projects"]], sorted([self.main_repo, other]))
        self.assertEqual([p["name"] for p in result["projects"]], ["proj", "proj"])

    def test_a_removed_repository_goes_to_the_unresolved_project_last(self):
        self.put(record("a", str(self.tmp / "gone")))
        self.put(record("b", self.main_repo))
        result = self.board()
        self.assertEqual([p["repo"] for p in result["projects"]], [self.main_repo, None])
        unresolved = result["projects"][1]
        self.assertEqual((unresolved["name"], unresolved["settings"]["status"]), ("Unknown project", "unavailable"))
        self.assertEqual(unresolved["tasks"][0]["stage"], "unknown")

    def test_a_repo_the_os_cannot_take_is_unresolved_and_spares_the_rest(self):
        self.put(record("nul", "/x\u0000y"))
        self.put(record("surrogate", "/x\ud800"))
        self.put(record("good", self.main_repo))
        result = self.board()
        self.assertEqual([p["repo"] for p in result["projects"]], [self.main_repo, None])
        self.assertEqual(sorted(t["task"] for t in result["projects"][1]["tasks"]), ["nul", "surrogate"])
        code, out, err = self.run_board("--project", "/x\u0000y")
        self.assertEqual((code, out, json.loads(err)["error"]["code"]), (1, "", "project_unresolved"))

    def test_git_repository_variables_in_the_environment_never_redirect_grouping(self):
        other = make_repo(self.tmp / "other")
        linked = self.tmp / "wt" / "proj-dev"
        git("worktree", "add", "-q", "-b", "team/a-dev", str(linked), cwd=self.main_repo)
        self.put(record("a", self.main_repo))
        self.put(record("b", str(linked)))
        leaked = {"GIT_DIR": os.path.join(other, ".git"), "GIT_COMMON_DIR": os.path.join(other, ".git"),
                  "GIT_WORK_TREE": other, "GIT_INDEX_FILE": os.path.join(other, ".git", "index")}
        for name, value in leaked.items():
            with self.subTest(name), mock.patch.dict(os.environ, {name: value}):
                self.assertEqual([p["repo"] for p in self.board()["projects"]], [self.main_repo])
        with mock.patch.dict(os.environ, leaked):
            self.assertEqual([p["repo"] for p in self.board()["projects"]], [self.main_repo])

    def test_a_bare_repository_is_unresolved(self):
        bare = self.tmp / "bare.git"
        git("init", "-q", "--bare", str(bare))
        self.put(record("a", str(bare)))
        self.assertEqual(self.board()["projects"][0]["repo"], None)


class Records(BoardCase):
    def test_only_the_current_version_reads(self):
        self.put(record("current", self.main_repo, workers={"dev": worker([1], branch="team/x-dev")}))
        self.assertEqual(teammod.SCHEMA_VERSION, 12)
        rows = self.tasks(self.board())
        self.assertIsNone(rows["current"]["error"])
        self.assertEqual((rows["current"]["stage"], rows["current"]["record_schema_version"]), ("develop", 12))

    def test_every_older_version_is_unknown_until_its_owner_migrates_it(self):
        for version in range(1, 12):
            self.put(record("v{}".format(version), self.main_repo, version=version, workers={"dev": worker([1], branch="team/x-dev")}))
        rows = self.tasks(self.board())
        self.assertEqual(len(rows), 11)
        for task, row in rows.items():
            self.assertEqual((row["stage"], row["error"]["code"]), ("unknown", "state_older"), task)
            self.assertEqual(row["record_schema_version"], int(task[1:]))
            self.assertIsNone(row["session"], task)
            self.assertIn("older than the current 12 — run `team status --task {}` once so its owner migrates it".format(task),
                          row["error"]["message"])

    def test_an_older_record_reads_once_its_owner_has_migrated_it(self):
        self.put(record("v11", self.main_repo, version=11, workers={"dev": worker([1], branch="team/x-dev")}))
        self.assertEqual(self.tasks(self.board())["v11"]["error"]["code"], "state_older")
        teammod.Store(self.home).load("v11")
        row = self.tasks(self.board())["v11"]
        self.assertIsNone(row["error"])
        self.assertEqual((row["stage"], row["record_schema_version"]), ("develop", 12))

    def test_a_version_no_writer_produced_is_corrupt_not_older(self):
        for version in (0, -1):
            self.put(dict(record("v", self.main_repo), schema_version=version), name="bad{}".format(-version))
        rows = self.tasks(self.board())
        self.assertEqual({task: row["error"]["code"] for task, row in rows.items()}, {"bad0": "state_corrupt", "bad1": "state_corrupt"})

    def test_bad_records_become_unknown_beside_valid_ones(self):
        self.put(record("good", self.main_repo, workers={"dev": worker([1], branch="b")}))
        self.put(record("older", self.main_repo, version=5))
        self.put(record("newer", self.main_repo, version=13))
        self.put(record("mismatch", self.main_repo), name="named")
        (self.home / "broken.json").write_text("{not json")
        (self.home / "array.json").write_text("[]")
        (self.home / "binary.json").write_bytes(b"\xff\xfe")
        self.put(dict(record("shape", self.main_repo), workers={"dev": {"agent": "claude"}}))
        rows = self.tasks(self.board())
        self.assertEqual(rows["good"]["stage"], "develop")
        codes = {task: (row["error"] or {}).get("code") for task, row in rows.items()}
        self.assertEqual(codes, {"good": None, "older": "state_older", "newer": "state_newer", "named": "state_corrupt",
                                 "broken": "state_corrupt", "array": "state_corrupt", "binary": "state_corrupt", "shape": "state_corrupt"})
        for task in codes:
            if task != "good":
                self.assertEqual(rows[task]["stage"], "unknown")
                self.assertIsNone(rows[task]["session"])
                self.assertIsNone(rows[task]["open_attention"])
        self.assertEqual(rows["newer"]["record_schema_version"], 13)
        self.assertIn("update coding-policy", rows["newer"]["error"]["message"])
        # A bad record with a readable repo still groups by it.
        self.assertEqual(len(self.board()["projects"]), 2)

    def test_a_record_with_a_duplicate_key_is_unknown(self):
        text = json.dumps(record("dup", self.main_repo))
        (self.home / "dup.json").write_text(text[:-1] + ', "schema_version": 12}')
        self.put(record("good", self.main_repo))
        rows = self.tasks(self.board())
        self.assertEqual((rows["dup"]["stage"], rows["dup"]["error"]["code"]), ("unknown", "state_corrupt"))
        self.assertIn("duplicate key", rows["dup"]["error"]["message"])
        self.assertIsNone(rows["good"]["error"])

    def test_duplicate_detection_compares_each_key_a_bounded_number_of_times(self):
        # Counts key equality tests: a single pass makes about one per key, a quadratic scan about KEYS squared.
        KEYS, MAX_COMPARISONS = 2_000, 2_000
        comparisons = [0]

        class Key(str):
            # A fixed hash per distinct name, so the count does not depend on per-process string hash seeds.
            def __hash__(self):
                return int(self[1:])

            def __eq__(self, other):
                comparisons[0] += 1
                return str.__eq__(self, other)

        pairs = [(Key("k{}".format(i)), i) for i in range(KEYS)] + [(Key("k{}".format(KEYS - 2)), "again")]
        with self.assertRaisesRegex(ValueError, "duplicate key 'k{}'".format(KEYS - 2)):
            boardmod._no_duplicates(pairs)
        self.assertLessEqual(comparisons[0], MAX_COMPARISONS)
        comparisons[0] = 0
        unique = boardmod._no_duplicates(pairs[:-1])
        self.assertLessEqual(comparisons[0], MAX_COMPARISONS)
        self.assertEqual(sorted((str(key), value) for key, value in unique.items()), sorted(("k{}".format(i), i) for i in range(KEYS)))

    def test_unsafe_files_are_never_followed_or_read(self):
        target = self.tmp / "elsewhere.json"
        target.write_text(json.dumps(record("link", self.main_repo)))
        (self.home / "link.json").symlink_to(target)
        os.mkfifo(self.home / "fifo.json")
        (self.home / "dir.json").mkdir()
        self.put(record("big", self.main_repo))
        with mock.patch.object(boardmod, "RECORD_MAX_BYTES", 100):
            rows = self.tasks(self.board())
        self.assertEqual({t: r["error"]["code"] for t, r in rows.items()},
                         {"link": "symlink", "fifo": "not_regular", "dir": "not_regular", "big": "too_large"})

    def test_a_file_name_that_is_not_a_task_id_is_unknown(self):
        (self.home / "Bad Name.json").write_text("{}")
        row = self.tasks(self.board())["Bad Name"]
        self.assertEqual(row["error"]["code"], "name_invalid")

    def test_nothing_is_written_created_or_migrated(self):
        self.put(record("old", self.main_repo, version=6, workers={"dev": worker([1], branch="b")}))
        self.put(record("cur", self.main_repo))
        before = snapshot(self.home)
        os.chmod(self.home, 0o555)
        self.board()
        self.assertEqual(snapshot(self.home), before)
        self.assertEqual(json.loads((self.home / "old.json").read_text())["schema_version"], 6)

    def test_a_missing_home_is_an_empty_board_and_stays_missing(self):
        missing = self.tmp / "nothing"
        code, out, err = self.run_board(home=missing)
        self.assertEqual((code, err), (0, ""))
        result = json.loads(out)
        self.assertEqual(result["projects"], [])
        self.assertIn("No Rex team task records found.", result["markdown"])
        self.assertFalse(missing.exists())

    def test_an_unlistable_home_fails_the_board(self):
        home = self.tmp / "afile"
        home.write_text("x")
        code, out, err = self.run_board(home=home)
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(json.loads(err)["error"]["code"], "board_unreadable")


class Stages(BoardCase):
    def stage(self, **kwargs):
        self.put(record("t", self.main_repo, **kwargs))
        row = self.tasks(self.board())["t"]
        return row["stage"], row["stage_at"], row["reason"]

    def test_closed_round_with_ledger_is_unknown(self):
        stage, stage_at, reason = self.stage(ledger=[verdict("review", "c1", "approve", 5)], attention=[obligation("a1", 2, resolved=True)])
        self.assertEqual((stage, stage_at), ("unknown", None))
        self.assertIn("no workers", reason)

    def test_open_attention_outranks_every_other_stage(self):
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")},
                        attention=[obligation("a1", 3), obligation("a2", 7), obligation("a3", 9, resolved=True)]))
        row = self.tasks(self.board())["t"]
        self.assertEqual((row["stage"], row["stage_at"], row["open_attention"]), ("needs-human", "2026-12-07T12:07:00+00:00", 2))

    def test_resolved_attention_is_not_needs_human(self):
        self.assertEqual(self.stage(workers={"dev": worker([1], branch="b")}, attention=[obligation("a1", 3, resolved=True)])[0], "develop")

    def test_fix_loop_follows_the_newest_recorded_activity(self):
        check = {"candidate": "c1", "verdict": "fail", "checked_at": at(5)}
        self.assertEqual(self.stage(workers={"dev": worker([1], branch="b")})[:2], ("develop", "2026-12-07T12:01:00+00:00"))
        self.assertEqual(self.stage(workers={"dev": worker([1], branch="b", check=check)})[0], "check")
        # A fix assignment after the check displaces it.
        self.assertEqual(self.stage(workers={"dev": worker([1, 8], branch="b", check=check)})[0], "develop")
        passed = dict(check, verdict="pass")
        self.assertEqual(self.stage(workers={"dev": worker([1], branch="b", check=passed), "review": worker([6])})[0], "review")
        self.assertEqual(self.stage(workers={"dev": worker([1], branch="b", check=passed), "review": worker([6]), "test-2": worker([7])})[0], "test")

    def test_adviser_assignments_and_ties_are_unknown(self):
        stage, _, reason = self.stage(workers={"architect": worker([4])})
        self.assertEqual(stage, "unknown")
        self.assertIn("mode is not recorded", reason)
        self.assertEqual(self.stage(workers={"dev": worker([4], branch="b"), "review": worker([4])})[0], "unknown")
        self.assertEqual(self.stage(workers={"dev": worker([], branch="b")})[0], "unknown")

    def gated(self, ledger, dev_dispatches=(1,)):
        check = {"candidate": "c1", "verdict": "pass", "checked_at": at(5)}
        workers = {"dev": worker(dev_dispatches, branch="b", check=check), "review": worker([6]), "test": worker([8])}
        self.put(record("t", self.main_repo, workers=workers, ledger=ledger))
        return self.tasks(self.board())["t"]

    def test_gate_needs_a_passing_check_an_approval_and_passing_tests_on_the_candidate(self):
        row = self.gated([verdict("review", "c1", "approve", 7), verdict("test", "c1", "pass", 9)])
        self.assertEqual((row["stage"], row["stage_at"]), ("gate", "2026-12-07T12:09:00+00:00"))
        self.assertEqual((row["check"], row["check_candidate"], row["review"], row["test"]), ("pass", "c1", "approve", "pass"))

    def test_a_verdict_older_than_the_writers_latest_assignment_does_not_gate(self):
        # Approved at :03, assigned at :04, checked at :05, tested at :09: the approval predates the attempt.
        row = self.gated([verdict("review", "c1", "approve", 3), verdict("test", "c1", "pass", 9)], dev_dispatches=(4,))
        self.assertEqual(row["stage"], "test")
        row = self.gated([verdict("review", "c1", "approve", 7), verdict("test", "c1", "pass", 2)], dev_dispatches=(3,))
        self.assertEqual(row["stage"], "test")

    def test_a_later_non_passing_verdict_removes_the_gate(self):
        row = self.gated([verdict("review", "c1", "approve", 7), verdict("test", "c1", "pass", 9), verdict("review-2", "c1", "changes-requested", 10)])
        self.assertEqual((row["stage"], row["review"]), ("test", "changes-requested"))

    def test_a_newer_writer_assignment_removes_the_gate(self):
        row = self.gated([verdict("review", "c1", "approve", 7), verdict("test", "c1", "pass", 9)], dev_dispatches=(1, 11))
        self.assertEqual(row["stage"], "develop")

    def test_verdicts_on_another_candidate_or_from_advisers_do_not_gate(self):
        row = self.gated([verdict("review", "c0", "approve", 7), verdict("test", "c1", "pass", 9)])
        self.assertEqual((row["stage"], row["review"]), ("test", None))
        row = self.gated([verdict("architect", "c1", "approve", 7), verdict("test", "c1", "pass", 9)])
        self.assertEqual(row["stage"], "test")


class Settings(BoardCase):
    def settings(self, content, where=None):
        directory = Path(where or self.main_repo) / ".rex-team"
        directory.mkdir(exist_ok=True)
        (directory / "board.json").write_text(content if isinstance(content, str) else json.dumps(content))

    def project(self):
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}))
        return self.board()["projects"][0]

    VALID = {"schema_version": 1, "stages": [
        {"id": "build", "label": "Build", "includes": ["develop", "check"]},
        {"id": "verify", "label": "Verify", "includes": ["review", "test", "gate"]},
        {"id": "human", "label": "人", "includes": ["needs-human"]}]}

    def test_defaults_without_a_file(self):
        project = self.project()
        self.assertEqual(project["settings"], {"path": str(Path(self.main_repo) / ".rex-team" / "board.json"), "status": "default", "schema_version": None, "error": None})
        self.assertEqual([c["id"] for c in project["columns"]], ["develop", "check", "review", "test", "gate", "needs-human", "unknown"])

    def test_a_valid_file_renames_and_combines_columns(self):
        self.settings(self.VALID)
        project = self.project()
        self.assertEqual((project["settings"]["status"], project["settings"]["schema_version"]), ("loaded", 1))
        self.assertEqual([c["id"] for c in project["columns"]], ["build", "verify", "human", "unknown"])
        self.assertEqual(project["tasks"][0]["column"], "build")

    def test_the_main_checkout_copy_wins_over_a_worker_copy(self):
        linked = self.tmp / "wt" / "proj-dev"
        git("worktree", "add", "-q", "-b", "team/t-dev", str(linked), cwd=self.main_repo)
        self.settings(self.VALID)
        self.settings({"schema_version": 1, "stages": [{"id": "all", "label": "All", "includes": list(boardmod.STAGES)}]}, where=linked)
        self.put(record("t", str(linked), workers={"dev": worker([1], branch="b")}))
        project = self.board()["projects"][0]
        self.assertEqual([c["id"] for c in project["columns"]], ["build", "verify", "human", "unknown"])

    def test_invalid_files_fall_back_to_defaults_with_a_diagnostic(self):
        stage = {"id": "a", "label": "A", "includes": list(boardmod.STAGES)}
        cases = {
            "not json": "{",
            "duplicate key": '{"schema_version": 1, "schema_version": 1, "stages": []}',
            "boolean version": {"schema_version": True, "stages": [stage]},
            "newer version": {"schema_version": 2, "stages": [stage]},
            "extra field": {"schema_version": 1, "stages": [stage], "checks": []},
            "unknown stage": {"schema_version": 1, "stages": [dict(stage, includes=list(boardmod.STAGES) + ["done"])]},
            "missing stage": {"schema_version": 1, "stages": [dict(stage, includes=["develop"])]},
            "stage twice": {"schema_version": 1, "stages": [stage, dict(stage, id="b", includes=["develop"])]},
            "unknown id": {"schema_version": 1, "stages": [dict(stage, id="unknown")]},
            "control label": {"schema_version": 1, "stages": [dict(stage, label="A\x1b[2J")]},
            "bidi label": {"schema_version": 1, "stages": [dict(stage, label="A‮B")]},
            "seven columns": {"schema_version": 1, "stages": [dict(stage, id="c{}".format(i), includes=[s]) for i, s in enumerate(boardmod.STAGES + ("gate",))]},
        }
        for name, content in cases.items():
            with self.subTest(name):
                self.settings(content)
                project = self.project()
                self.assertEqual(project["settings"]["status"], "invalid")
                self.assertIsNotNone(project["settings"]["error"])
                self.assertEqual([c["id"] for c in project["columns"]], ["develop", "check", "review", "test", "gate", "needs-human", "unknown"])
                self.assertIn("SETTINGS INVALID", self.board()["markdown"])
        self.settings(cases["newer version"])
        self.assertIn("update coding-policy", self.project()["settings"]["error"]["message"])

    def test_a_symlinked_settings_file_or_directory_is_refused(self):
        real = self.tmp / "real.json"
        real.write_text(json.dumps(self.VALID))
        (Path(self.main_repo) / ".rex-team").mkdir()
        (Path(self.main_repo) / ".rex-team" / "board.json").symlink_to(real)
        self.assertEqual(self.project()["settings"]["error"]["code"], "symlink")
        shutil.rmtree(Path(self.main_repo) / ".rex-team")
        (Path(self.main_repo) / ".rex-team").symlink_to(self.tmp)
        (self.tmp / "board.json").write_text(json.dumps(self.VALID))
        self.assertEqual(self.project()["settings"]["error"]["code"], "symlink")


class Rendering(BoardCase):
    def fill(self):
        self.put(record("needs", self.main_repo, workers={"dev": worker([1], branch="b")}, attention=[obligation("a1", 3)]))
        self.put(record("building", self.main_repo, workers={"dev": worker([2], branch="b")}))
        self.put(record("closed", self.main_repo))

    def test_no_line_exceeds_the_width(self):
        self.fill()
        deep = self.tmp / ("long-" * 20) / "クラウド-proj"
        deep.parent.mkdir(parents=True)
        self.put(record("wide", make_repo(deep)))
        (Path(self.main_repo) / ".rex-team").mkdir()
        (Path(self.main_repo) / ".rex-team" / "board.json").write_text(json.dumps(Settings.VALID | {"stages": [
            {"id": "build", "label": "構築とチェックとレビュー" * 3, "includes": ["develop", "check", "review"]},
            {"id": "rest", "label": "Rest", "includes": ["test", "gate", "needs-human"]}]}))
        for width in (40, 44, 100):
            with self.subTest(width):
                text = self.board("--width", str(width))["markdown"]
                self.assertLessEqual(max(width_of(line) for line in text.splitlines()), width)

    def test_layout_pins_needs_human_and_collapses_empty_stages(self):
        self.fill()
        lines = self.board("--width", "44")["markdown"].splitlines()
        self.assertTrue(lines[0].startswith("BOARD proj") and lines[0].endswith("2026-12-07 14:32:05Z"))
        pinned = lines.index("! 1 need(s) a human: needs")
        self.assertLess(pinned, lines.index("=" * 44))
        self.assertIn("Empty: Check, Review, Test, Gate", lines)
        self.assertIn("UNKNOWN (1)", lines)
        self.assertIn("[?] closed", lines)

    def test_a_row_in_a_combined_column_names_its_stage(self):
        (Path(self.main_repo) / ".rex-team").mkdir()
        (Path(self.main_repo) / ".rex-team" / "board.json").write_text(json.dumps(Settings.VALID))
        check = {"candidate": "c1", "verdict": "pass", "checked_at": at(5)}
        self.put(record("checking", self.main_repo, workers={"dev": worker([1], branch="b", check=check)}))
        self.put(record("fixing", self.main_repo, workers={"dev": worker([1, 8], branch="b", check=check)}))
        lines = self.board("--width", "44")["markdown"].splitlines()
        self.assertEqual(lines[lines.index("BUILD (2)") + 2].split()[0], "stage:check")
        self.assertEqual(lines[lines.index("BUILD (2)") + 4].split()[0], "stage:develop")
        # A single-stage column already names the stage.
        (Path(self.main_repo) / ".rex-team" / "board.json").unlink()
        self.assertNotIn("stage:", self.board("--width", "44")["markdown"])

    def test_width_bounds_are_usage_errors(self):
        for width in ("39", "501"):
            code, out, err = self.run_board("--width", width)
            self.assertEqual((code, out, json.loads(err)["error"]["code"]), (2, "", "usage_error"))

    def test_terminal_control_in_any_dynamic_value_is_shown_escaped(self):
        hostile = self.tmp / "evil\x1b]0;pwn\x07‮"
        self.put(record("t", make_repo(hostile), workers={"dev": worker([1], branch="b")}))
        (self.home / "x\x1b[2J\x9b.json").write_text("{}")
        text = self.board("--width", "100")["markdown"]
        for char in CONTROL:
            self.assertNotIn(char, text)
        self.assertIn("evil\\x1b]0;pwn\\x07\\u202e", text)
        self.assertIn("x\\x1b[2J\\x9b", text)

    def test_the_escape_guard_passes_plain_text_unchanged(self):
        self.assertEqual(boardmod.visible("plain board · 人 é"), "plain board · 人 é")
        self.assertEqual(boardmod.visible("a\\b\x1b "), "a\\\\b\\x1b\\u2028")

    def test_a_refresh_reflects_the_records_as_they_are_now(self):
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}))
        self.assertEqual(self.tasks(self.board())["t"]["stage"], "develop")
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}, attention=[obligation("a1", 4)]))
        self.assertEqual(self.tasks(self.board())["t"]["stage"], "needs-human")


class Filtering(BoardCase):
    def test_project_selects_by_main_checkout_and_keeps_the_unresolved_bucket(self):
        other = make_repo(self.tmp / "other")
        linked = self.tmp / "wt" / "proj-dev"
        git("worktree", "add", "-q", "-b", "team/a-dev", str(linked), cwd=self.main_repo)
        self.put(record("a", self.main_repo))
        self.put(record("b", other))
        (self.home / "broken.json").write_text("{")
        result = self.board("--project", str(linked))
        self.assertEqual([p["repo"] for p in result["projects"]], [self.main_repo, None])

    def test_an_empty_selected_project_is_still_shown(self):
        result = self.board("--project", self.main_repo)
        self.assertEqual([(p["repo"], p["tasks"]) for p in result["projects"]], [(self.main_repo, [])])
        self.assertIn("No task records for this project.", result["markdown"])

    def test_a_file_names_its_directory_project(self):
        inside = Path(self.main_repo) / "notes.txt"
        inside.write_text("x")
        self.assertEqual([p["repo"] for p in self.board("--project", str(inside))["projects"]], [self.main_repo])

    def test_an_unresolvable_project_fails(self):
        code, out, err = self.run_board("--project", str(self.tmp / "nowhere"))
        self.assertEqual((code, out), (1, ""))
        self.assertEqual(json.loads(err)["error"]["code"], "project_unresolved")


class Terminal(BoardCase):
    def view_env(self, columns, project=None):
        return {**os.environ, "REX_TEAM_HOME": str(self.home), "VIEW": str(VIEW), "PROJECT": project or self.main_repo, "COLUMNS": columns}

    def test_the_documented_watch_command_renders_markdown_at_the_pane_width(self):
        # `watch` exports COLUMNS to the command it runs; the line runs as written with COLUMNS in its environment.
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}))
        for columns, widest in (("30", 40), ("44", 44), ("900", 500)):
            done = subprocess.run(["bash", "-c", WATCHED], capture_output=True, text=True, env=self.view_env(columns), check=False)
            self.assertEqual((done.returncode, done.stderr), (0, ""), columns)
            lines = done.stdout.splitlines()
            self.assertTrue(lines[0].startswith("BOARD proj"), columns)
            self.assertIn("[*] t", lines[lines.index("DEVELOP (1)") + 1])
            self.assertEqual(max(map(len, lines)), widest, columns)

    def test_the_documented_pager_line_reads_the_whole_board_at_any_pane_width(self):
        # An interactive shell expands its own COLUMNS into the line; `bash -c` with COLUMNS set does the same.
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}))
        for columns, widest in (("30", 40), ("57", 57), ("900", 500)):
            done = subprocess.run(["bash", "-c", PAGER_LINE], capture_output=True, text=True, env=self.view_env(columns), check=False)
            self.assertEqual((done.returncode, done.stderr), (0, ""), columns)
            lines = done.stdout.splitlines()
            self.assertTrue(lines[0].startswith("BOARD proj"), columns)
            self.assertEqual(max(map(len, lines)), widest, columns)

    def test_the_pager_writes_nothing_whatever_the_callers_pager_settings(self):
        # A real less on a pty searches and quits. Case `history` points only LESSHISTFILE into the sandbox; case
        # `hostile` adds a lesskey `#env`, which outranks the environment, and an input preprocessor. Neither may
        # leave a file there.
        if shutil.which("less") is None:
            self.fail("less is not on PATH — install less to run the pager test")
        self.put(record("t", self.main_repo, workers={"dev": worker([1], branch="b")}))
        for case in ("history", "hostile"):
            sandbox = self.tmp / ("pager-" + case)
            sandbox.mkdir()
            env = dict(self.view_env("80"), TERM="xterm", LESSHISTFILE=str(sandbox / "hist"))
            env.pop("LESS", None)
            if case == "hostile":
                (sandbox / "lesskey").write_text("#env\nLESSHISTFILE={}\nLESSSECURE=0\n".format(sandbox / "keyhist"))
                (sandbox / "pre.sh").write_text("#!/bin/sh\ntouch {}\ncat\n".format(sandbox / "preprocessed"))
                (sandbox / "pre.sh").chmod(0o755)
                env.update(LESSKEYIN=str(sandbox / "lesskey"), LESSOPEN="|-{} %s".format(sandbox / "pre.sh"),
                           LESSSECURE_ALLOW="history,logfile,lessopen")
            before = snapshot(sandbox)
            code, shown = drive_pager(["bash", "-c", PAGER_LINE], env, sandbox, b"/DEVELOP\rq", b"BOARD proj")
            self.assertIn("BOARD proj", shown, case)
            self.assertEqual(code, 0, case)
            self.assertEqual((case, sorted(os.path.basename(path) for path in set(snapshot(sandbox)) - set(before))), (case, []))
            self.assertEqual(snapshot(sandbox), before, case)

    def test_a_failed_board_fails_both_documented_commands_with_nothing_shown(self):
        for line in (WATCHED, PAGER_LINE):
            done = subprocess.run(["bash", "-c", line], capture_output=True, text=True,
                                  env=self.view_env("80", project=str(self.tmp / "nowhere")), check=False)
            self.assertEqual(done.returncode, 1, line)
            self.assertEqual(done.stdout, "", line)
            self.assertEqual(json.loads(done.stderr)["error"]["code"], "project_unresolved", line)


if __name__ == "__main__":
    unittest.main()
