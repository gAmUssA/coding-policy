#!/usr/bin/env python3
"""Check that the rexlead coverage list maps every Python test exactly once.

The Python suites under skills/rex-teamlead/tests/ are the behavior
specification of the Rust port (docs/adr/0047-rexlead-in-rust.md). The
coverage list names, for each Python test, the Rust test that covers it,
`pending`, or `dropped` with a reason. This check fails when the list misses
a Python test, names one that no longer exists, names one twice, or names a
Rust test the `cargo test` listing lacks.

Usage: check-rexlead-coverage.py [--tests-dir DIR] [--coverage FILE] [--rust-tests FILE]
  --tests-dir   the Python suites; default skills/rex-teamlead/tests
  --coverage    the list; default scripts/rexlead-coverage.tsv
  --rust-tests  the output of `cargo test --locked -- --list --format terse`;
                when given, every `rust` entry must name a listed test
List format: one `<file>::<Class>::<method><TAB><status><TAB><detail>` line
  per test; `#` lines and blank lines are ignored. status `rust` takes the
  Rust test name as the listing prints it, `pending` takes `-`, and `dropped`
  takes the reason.
stdout: one JSON object —
  {"python_tests": N, "rust": R, "pending": P, "dropped": D,
   "rust_tests_checked": bool, "missing": [id...], "stale": [id...],
   "duplicate": [id...], "invalid": ["line N: why"...]}
stderr: one actionable line per finding, or the setup error.
exit  : 0 the list is complete and current; 1 a finding; 2 setup error.
"""

import argparse
import ast
import json
import sys
from pathlib import Path
from typing import Literal, TypedDict

ROOT = Path(__file__).resolve().parent.parent
STATUSES = ("rust", "pending", "dropped")


class Report(TypedDict):
    python_tests: int
    rust: int
    pending: int
    dropped: int
    rust_tests_checked: bool
    missing: list[str]
    stale: list[str]
    duplicate: list[str]
    invalid: list[str]


#: Each finding list of a Report, with the fix it needs.
FINDINGS: tuple[tuple[Literal["missing", "stale", "duplicate", "invalid"], str], ...] = (
    ("missing", "has no entry — add `<id>\\tpending\\t-` or its Rust test"),
    ("stale", "names no current Python test, or a Rust test the `cargo test -- --list` output lacks — fix or remove the entry"),
    ("duplicate", "appears more than once — keep one entry"),
    ("invalid", "is malformed — see the list format in this script's header"),
)


class SetupError(Exception):
    """An input this check cannot read."""


def is_test_case(name: str, bases: dict[str, list[str]], seen: frozenset[str] = frozenset()) -> bool:
    """A class is a TestCase when its bases reach `unittest.TestCase` within the module."""
    if name in ("TestCase", "unittest.TestCase"):
        return True
    if name in seen or name not in bases:
        return False
    return any(is_test_case(base, bases, seen | {name}) for base in bases[name])


def class_tests(name: str, bases: dict[str, list[str]], own: dict[str, list[str]]) -> list[str]:
    """The test methods unittest runs on a class: its own, then those it inherits from module classes."""
    found: list[str] = []
    for base in bases.get(name, []):
        found.extend(m for m in class_tests(base, bases, own) if m not in found)
    found.extend(m for m in own.get(name, []) if m not in found)
    return found


def python_tests(tests_dir: Path) -> list[str]:
    """Every `<file>::<Class>::<method>` unittest would run from tests_dir/test_*.py."""
    files = sorted(tests_dir.glob("test_*.py"))
    if not files:
        raise SetupError("no test_*.py under {} — pass --tests-dir with the Python suites".format(tests_dir))
    ids: list[str] = []
    for path in files:
        try:
            tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
        except (OSError, UnicodeDecodeError, SyntaxError) as exc:
            raise SetupError("cannot parse {} ({}) — fix the file, then rerun".format(path, exc)) from None
        bases: dict[str, list[str]] = {}
        own: dict[str, list[str]] = {}
        for node in tree.body:
            if isinstance(node, ast.ClassDef):
                bases[node.name] = [ast.unparse(b) for b in node.bases]
                own[node.name] = [m.name for m in node.body
                                  if isinstance(m, (ast.FunctionDef, ast.AsyncFunctionDef)) and m.name.startswith("test")]
        for name in bases:
            if is_test_case(name, bases):
                ids.extend("{}::{}::{}".format(path.name, name, method) for method in class_tests(name, bases, own))
    return ids


def rust_listing(path: Path) -> set[str]:
    """Test names from `cargo test -- --list --format terse` output."""
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        raise SetupError("cannot read the Rust test listing {} ({}) — write it with `cargo test --locked -- --list --format terse`".format(path, exc)) from None
    names = {line[: -len(": test")] for line in lines if line.endswith(": test")}
    if not names:
        raise SetupError("the Rust test listing {} names no test — write it with `cargo test --locked -- --list --format terse`".format(path))
    return names


def check(tests_dir: Path, coverage: Path, rust_tests: Path | None) -> Report:
    expected = python_tests(tests_dir)
    known = set(expected)
    listed = rust_listing(rust_tests) if rust_tests is not None else None
    try:
        lines = coverage.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        raise SetupError("cannot read the coverage list {} ({}) — pass --coverage with the list".format(coverage, exc)) from None
    counts = dict.fromkeys(STATUSES, 0)
    seen: set[str] = set()
    stale: list[str] = []
    duplicate: list[str] = []
    invalid: list[str] = []
    for number, line in enumerate(lines, start=1):
        if not line.strip() or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) != 3:
            invalid.append("line {}: expected 3 tab-separated fields, got {}".format(number, len(fields)))
            continue
        test, status, detail = fields
        if status not in STATUSES:
            invalid.append("line {}: status {!r} is not one of {}".format(number, status, ", ".join(STATUSES)))
            continue
        if status == "pending" and detail != "-":
            invalid.append("line {}: a pending entry's detail is `-`".format(number))
            continue
        if status in ("rust", "dropped") and detail.strip() in ("", "-"):
            invalid.append("line {}: a {} entry names {}".format(number, status, "its Rust test" if status == "rust" else "the reason"))
            continue
        if test in seen:
            duplicate.append(test)
            continue
        seen.add(test)
        if test not in known or (status == "rust" and listed is not None and detail not in listed):
            stale.append(test)
            continue
        counts[status] += 1
    missing = [test for test in expected if test not in seen]
    return Report(python_tests=len(expected), rust=counts["rust"], pending=counts["pending"], dropped=counts["dropped"],
                  rust_tests_checked=listed is not None, missing=missing, stale=stale, duplicate=duplicate, invalid=invalid)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(prog="check-rexlead-coverage", description="Check that the rexlead coverage list maps every Python test exactly once.")
    parser.add_argument("--tests-dir", type=Path, default=ROOT / "skills" / "rex-teamlead" / "tests")
    parser.add_argument("--coverage", type=Path, default=ROOT / "scripts" / "rexlead-coverage.tsv")
    parser.add_argument("--rust-tests", type=Path)
    args = parser.parse_args(argv)
    try:
        result = check(args.tests_dir, args.coverage, args.rust_tests)
    except SetupError as exc:
        print("check-rexlead-coverage: {}".format(exc), file=sys.stderr)
        return 2
    print(json.dumps(result))
    failed = False
    for key, advice in FINDINGS:
        for item in result[key]:
            print("check-rexlead-coverage: {}: {} {}".format(args.coverage, item, advice), file=sys.stderr)
            failed = True
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
