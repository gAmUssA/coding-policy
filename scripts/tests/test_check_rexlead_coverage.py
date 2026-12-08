#!/usr/bin/env python3
"""Outcome tests for scripts/check-rexlead-coverage.py, run as a process."""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent.parent
SCRIPT = ROOT / "scripts" / "check-rexlead-coverage.py"

SUITE_A = '''import unittest


class Base(unittest.TestCase):
    def test_one(self):
        pass

    def helper(self):
        pass


class Child(Base):
    def test_two(self):
        pass


class NotATest:
    def test_ignored(self):
        pass
'''

SUITE_B = '''import unittest


class Other(unittest.TestCase):
    async def test_three(self):
        pass
'''

CLEAN = """# a comment

test_a.py::Base::test_one\trust\tcli::one
test_a.py::Child::test_one\tpending\t-
test_a.py::Child::test_two\tdropped\tthe Python-only entry point
test_b.py::Other::test_three\tpending\t-
"""


class CoverageCheckTest(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.tests = self.root / "tests"
        self.tests.mkdir()
        (self.tests / "test_a.py").write_text(SUITE_A)
        (self.tests / "test_b.py").write_text(SUITE_B)
        (self.tests / "helper.py").write_text("def test_not_collected():\n    pass\n")

    def run_check(self, coverage: str, *extra: str) -> tuple[int, dict[str, Any], str]:
        path = self.root / "coverage.tsv"
        path.write_text(coverage)
        done = subprocess.run([sys.executable, str(SCRIPT), "--tests-dir", str(self.tests), "--coverage", str(path), *extra],
                              capture_output=True, text=True, check=False)
        return done.returncode, (json.loads(done.stdout) if done.stdout else {}), done.stderr

    def listing(self, *names: str) -> str:
        path = self.root / "rust-tests.txt"
        path.write_text("".join("{}: test\n".format(name) for name in names) + "\n3 tests, 0 benchmarks\n")
        return str(path)

    def test_a_complete_list_passes_with_its_counts(self) -> None:
        code, out, err = self.run_check(CLEAN)
        self.assertEqual((code, err), (0, ""))
        self.assertEqual(out, {"python_tests": 4, "rust": 1, "pending": 2, "dropped": 1, "rust_tests_checked": False,
                               "missing": [], "stale": [], "duplicate": [], "invalid": []})

    def test_a_python_test_without_an_entry_is_missing(self) -> None:
        code, out, err = self.run_check(CLEAN.replace("test_b.py::Other::test_three\tpending\t-\n", ""))
        self.assertEqual((code, out["missing"]), (1, ["test_b.py::Other::test_three"]))
        self.assertIn("test_b.py::Other::test_three has no entry", err)

    def test_an_entry_for_a_removed_test_is_stale(self) -> None:
        code, out, _ = self.run_check(CLEAN + "test_a.py::Base::test_gone\tpending\t-\n")
        self.assertEqual((code, out["stale"], out["pending"]), (1, ["test_a.py::Base::test_gone"], 2))

    def test_an_entry_listed_twice_is_a_duplicate(self) -> None:
        code, out, _ = self.run_check(CLEAN + "test_b.py::Other::test_three\tpending\t-\n")
        self.assertEqual((code, out["duplicate"]), (1, ["test_b.py::Other::test_three"]))

    def test_malformed_entries_are_invalid(self) -> None:
        bad = ("test_x\tpending\n"
               "test_a.py::Base::test_one\tported\tx\n"
               "test_a.py::Base::test_one\tpending\tsomething\n"
               "test_a.py::Base::test_one\tdropped\t-\n"
               "test_a.py::Base::test_one\trust\t\n")
        code, out, _ = self.run_check(bad)
        self.assertEqual(code, 1)
        self.assertEqual([line.split(":")[0] for line in out["invalid"]], ["line 1", "line 2", "line 3", "line 4", "line 5"])

    def test_a_rust_entry_must_name_a_listed_rust_test(self) -> None:
        code, out, _ = self.run_check(CLEAN, "--rust-tests", self.listing("cli::other"))
        self.assertEqual((code, out["stale"], out["rust_tests_checked"]), (1, ["test_a.py::Base::test_one"], True))
        code, out, _ = self.run_check(CLEAN, "--rust-tests", self.listing("cli::one", "cli::other"))
        self.assertEqual((code, out["stale"], out["rust"]), (0, [], 1))

    def test_unreadable_inputs_are_setup_errors(self) -> None:
        empty = self.root / "empty"
        empty.mkdir()
        done = subprocess.run([sys.executable, str(SCRIPT), "--tests-dir", str(empty)], capture_output=True, text=True, check=False)
        self.assertEqual((done.returncode, done.stdout), (2, ""))
        self.assertIn("no test_*.py under", done.stderr)
        code, out, err = self.run_check(CLEAN, "--rust-tests", self.listing())
        self.assertEqual((code, out), (2, {}))
        self.assertIn("names no test", err)

    def test_aliased_and_imported_test_case_classes_count(self) -> None:
        (self.tests / "base.py").write_text("import unittest\n\n\nclass Shared(unittest.TestCase):\n    def test_shared(self):\n        pass\n")
        (self.tests / "test_c.py").write_text("import unittest as ut\n\nfrom base import Shared\n\n\n"
                                              "class Aliased(ut.TestCase):\n    def test_alias(self):\n        pass\n\n\n"
                                              "class Imported(Shared):\n    pass\n")
        # unittest also runs Shared in test_c, under the id of the module defining it.
        code, out, _ = self.run_check(CLEAN)
        added = ["base.py::Shared::test_shared", "test_c.py::Aliased::test_alias", "test_c.py::Imported::test_shared"]
        self.assertEqual((code, out["python_tests"], sorted(out["missing"])), (1, 7, added))
        complete = CLEAN + "".join("{}\tpending\t-\n".format(test) for test in added)
        self.assertEqual(self.run_check(complete)[0], 0)

    def test_a_suite_that_does_not_import_is_a_setup_error(self) -> None:
        (self.tests / "test_c.py").write_text("import no_such_module_for_this_check\n")
        code, out, err = self.run_check(CLEAN)
        self.assertEqual((code, out), (2, {}))
        self.assertIn("test_c", err)

    def test_suites_holding_no_test_are_a_setup_error(self) -> None:
        for name in ("test_a.py", "test_b.py"):
            (self.tests / name).write_text("import unittest\n")
        code, out, err = self.run_check("")
        self.assertEqual((code, out), (2, {}))
        self.assertIn("no test", err)

    def test_the_repository_list_covers_the_rex_teamlead_suites(self) -> None:
        done = subprocess.run([sys.executable, str(SCRIPT)], capture_output=True, text=True, check=False)
        self.assertEqual((done.returncode, done.stderr), (0, ""))
        self.assertGreater(json.loads(done.stdout)["python_tests"], 0)


if __name__ == "__main__":
    unittest.main()
