#!/usr/bin/env python3
"""Check the checkout's file lists and references in installed guidance.

Two lists in this repo enumerate files by hand, and both go stale silently.
`.claude/CLAUDE.md` @-imports the rules an agent working in this checkout
reads: a rule declared in `.native-plugin/plugin.json` but missing there ships
to consumers while staying invisible to maintainers (#368).
`pyrightconfig.json` enumerates the files the diagnostics gate type-checks: a
Python file missing there is checked by nothing, and CI still reports zero
findings (`rules/language-diagnostics.md` Gate It Deterministically).

Neither drift breaks a build, so nothing surfaced either one. This suite is
that check.
"""

import json
import re
import subprocess
import sys
import tempfile
import unittest
from collections import Counter
from collections.abc import Iterable
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
MANIFEST = ROOT / ".native-plugin" / "plugin.json"
INDEX = ROOT / ".claude" / "CLAUDE.md"
PYRIGHT = ROOT / "pyrightconfig.json"

#: An `@`-import line in the index, relative to `.claude/`.
IMPORT = re.compile(r"^@\.\./(rules/[^\s]+\.md)\s*$", re.MULTILINE)


def declared_rules() -> list[str]:
    """Rule paths the plugin manifest publishes, repo-relative."""
    rules = json.loads(MANIFEST.read_text())["rules"]
    if isinstance(rules, str):
        base = ROOT / rules
        return sorted(str(p.relative_to(ROOT)) for p in base.glob("*.md"))
    return sorted(rules)


def indexed_rules() -> list[str]:
    """Rule paths the source instruction index imports, repo-relative."""
    return sorted(IMPORT.findall(INDEX.read_text()))


def duplicates(paths: Iterable[str]) -> list[str]:
    """Paths listed more than once — a set difference would hide them."""
    return sorted(path for path, count in Counter(paths).items() if count > 1)


class SourceIndex(unittest.TestCase):
    def test_index_matches_manifest(self):
        declared, indexed = declared_rules(), indexed_rules()
        self.assertEqual(duplicates(declared), [], "rule declared twice in .native-plugin/plugin.json")
        self.assertEqual(duplicates(indexed), [], "rule imported twice by .claude/CLAUDE.md")
        self.assertEqual(
            declared, indexed,
            ".native-plugin/plugin.json and .claude/CLAUDE.md do not name the same rule files",
        )

    def test_every_indexed_rule_exists(self):
        missing = [r for r in indexed_rules() if not (ROOT / r).is_file()]
        self.assertEqual(missing, [], "index imports a rule file that does not exist")

    def test_index_covers_every_rule_file(self):
        on_disk = sorted(str(p.relative_to(ROOT)) for p in (ROOT / "rules").glob("*.md"))
        self.assertEqual(
            sorted(set(on_disk) - set(indexed_rules())), [],
            "rules/*.md file missing from .claude/CLAUDE.md",
        )


class InstalledGuidance(unittest.TestCase):
    """The consumer's docs/adr directory belongs to the consumer."""

    @staticmethod
    def local_adr(line: str) -> bool:
        prose = re.sub(r"https?://[^\s)`>]+", "", line)
        return re.search(r"docs/adr/\d{4}", prose) is not None

    def test_citations(self) -> None:
        self.assertTrue(self.local_adr("# See docs/adr/0067-example.md"))
        self.assertTrue(self.local_adr("[decision](../docs/adr/0067-example.md)"))
        self.assertFalse(self.local_adr("[decision](https://example.org/docs/adr/0067-example.md)"))
        self.assertFalse(self.local_adr("Create decisions in `docs/adr/`."))

    def test_no_local_adr_citations(self) -> None:
        listing = subprocess.run(
            # Hook tests check the checkout's own ADRs directly.
            ["git", "ls-files", "-z", "--", "rules", "skills", "hooks", ":(exclude)hooks/tests"],
            cwd=ROOT, capture_output=True, text=True, check=True,
        )
        paths = listing.stdout.rstrip("\0").split("\0")
        self.assertIn("skills/release/SKILL.md", paths)
        self.assertIn("hooks/rex-team-stop.sh", paths)
        failures: list[str] = []
        for path in paths:
            for number, line in enumerate((ROOT / path).read_text(errors="replace").splitlines(), 1):
                # Onboarding legitimately writes a project's own ADR in shell code.
                if path in ("skills/onboard-repo/setup.sh", "skills/onboard-repo/tests/test_setup.sh"):
                    if not line.lstrip().startswith("#"):
                        line = line.replace("docs/adr/0001-project-build.md", "")
                if self.local_adr(line):
                    failures.append(f"{path}:{number}")
        self.assertEqual(failures, [], "Link to the upstream ADR or state the rule in place")


class DiagnosticsScope(unittest.TestCase):
    """pyrightconfig.json's include list, files or directories, covers every tracked module."""

    def tracked_python(self) -> list[str]:
        listing = subprocess.run(["git", "ls-files", "-z", "*.py"], cwd=ROOT,
                                 capture_output=True, text=True, check=True)
        return sorted(filter(None, listing.stdout.split("\0")))

    def included(self) -> list[str]:
        return sorted(json.loads(PYRIGHT.read_text())["include"])

    def test_no_path_is_included_twice(self):
        self.assertEqual(duplicates(self.included()), [], "pyrightconfig.json includes a path twice")

    def covered(self, path: str) -> bool:
        """Is `path` named by the include list, or under an included directory?"""
        for entry in self.included():
            if path == entry or path.startswith(entry.rstrip("/") + "/"):
                return True
        return False

    def test_every_tracked_module_is_type_checked(self):
        uncovered = sorted(p for p in self.tracked_python() if not self.covered(p))
        self.assertEqual(
            uncovered, [],
            "tracked .py file outside pyrightconfig.json's include list — the "
            "diagnostics gate does not see it",
        )

    def test_every_included_path_exists(self):
        missing = [path for path in self.included() if not (ROOT / path).exists()]
        self.assertEqual(missing, [], "pyrightconfig.json includes a path that does not exist")

    def test_pyright_reports_an_error_in_each_tracked_module(self) -> None:
        # A configured directory can still be invisible to the installed Pyright.
        paths = self.tracked_python()
        self.assertTrue(paths)
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            (root / PYRIGHT.name).write_bytes(PYRIGHT.read_bytes())
            for path in paths:
                target = root / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text('probe: int = "wrong type"\n')
            result = subprocess.run(["pyright", "--outputjson"], cwd=root,
                                    capture_output=True, text=True, check=False)
            self.assertEqual(result.returncode, 1, result.stderr or result.stdout)
            errors = json.loads(result.stdout)["generalDiagnostics"]
            caught = {str(Path(d["file"]).relative_to(root)) for d in errors
                      if d.get("rule") == "reportAssignmentType" and d["severity"] == "error"}
            self.assertEqual(set(paths), caught, "Pyright missed planted assignment errors")


class GeneratedLockFileTest(unittest.TestCase):
    """rules/file-hygiene.md: a committed generated lock file is marked in .gitattributes."""

    def test_every_cargo_lock_is_marked_generated(self) -> None:
        listing = subprocess.run(["git", "ls-files", "--", "*Cargo.lock"], cwd=ROOT, capture_output=True, text=True, check=True)
        locks = listing.stdout.split()
        self.assertNotEqual(locks, [], "no Cargo.lock is tracked; this guard would check nothing")
        for lock in locks:
            attrs = subprocess.run(["git", "check-attr", "linguist-generated", "merge", "--", lock],
                                   cwd=ROOT, capture_output=True, text=True, check=True).stdout
            self.assertEqual(attrs, "{0}: linguist-generated: true\n{0}: merge: ours\n".format(lock),
                             "add `{} linguist-generated=true merge=ours` to .gitattributes".format(lock))


if __name__ == "__main__":
    sys.exit(0 if unittest.main(exit=False).result.wasSuccessful() else 1)
