"""Public CLI tests against disposable Git history and synthetic review records."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/review_workflow.py"


def issue(**overrides):
    return dict({"file": "app.py", "line": 4, "category": "correctness", "severity": "important",
                 "verdict": "CONFIRMED", "summary": "The last item is absent.",
                 "trigger": "A single item yields an empty result.", "fix": "Include the upper bound."},
                **overrides)


class Review(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Path(tmp.name) / "example repo"
        self.repo.mkdir()
        self.env = dict(os.environ, HOME=tmp.name, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                        GIT_AUTHOR_NAME="Test", GIT_AUTHOR_EMAIL="test@example.invalid",
                        GIT_COMMITTER_NAME="Test", GIT_COMMITTER_EMAIL="test@example.invalid")
        self.git("init", "-q", "-b", "main")
        self.write("app.py", "old\n")
        self.write(".gitignore", "ignored\n")
        self.base = self.commit("Initial")
        self.git("update-ref", "refs/remotes/origin/main", self.base)
        self.git("symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main")

    def write(self, name, data):
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data)

    def git(self, *args):
        return subprocess.run(["git", *args], cwd=self.repo, env=self.env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, message):
        self.git("add", "-A")
        self.git("commit", "-qm", message)
        return self.git("rev-parse", "HEAD")

    def call(self, *args, data=None, rc=0, error=None):
        result = subprocess.run([sys.executable, "-B", str(SCRIPT), *args], cwd=self.repo, env=self.env,
                                input=json.dumps(data), capture_output=True, text=True)
        self.assertEqual(result.returncode, rc, result.stderr)
        if rc:
            self.assertTrue(result.stderr)
            if error:
                self.assertIn(error, result.stderr)
            self.assertNotIn("Traceback", result.stderr)
            self.assertEqual(result.stdout, "")
            return {}
        return json.loads(result.stdout)

    def plan(self, *args, **kw):
        return self.call("plan", *args, **kw)

    def files(self, result):
        return [p for group in result["groups"] for p in group]

    def choose(self, plan, *issues, **kw):
        return self.call("select", data=dict(plan=plan, findings=issues, **kw))

    def test_net_changes_include_untracked_and_exclude_reverted_and_ignored(self):
        self.git("switch", "-qc", "topic")
        self.write("app.py", "committed\n")
        self.write("removed.py", "yes\n")
        self.commit("Branch")
        self.write("app.py", "old\n")
        self.write("created.py", "staged\n")
        self.git("add", "created.py")
        self.write("created.py", "unstaged\n")
        self.write("other file.py", "free\n")
        self.write("ignored", "none\n")
        self.write("vendor/dep.py", "copy\n")
        self.write("uv.lock", "lock\n")
        self.write(".env", "private\n")
        (self.repo / "binary").write_bytes(b"xx\0xx")
        before = self.git("status", "--porcelain")
        result = self.plan("--fix")
        self.assertEqual(self.files(result), ["created.py", "other file.py", "removed.py"])
        self.assertEqual(result["untracked"], ["other file.py"])
        self.assertEqual(result["scope"]["base"], self.base)
        self.assertTrue(result["fix_requested"])
        self.assertEqual(self.git("status", "--porcelain"), before)

    def test_direct_audit_includes_unchanged_files_and_partitions_once(self):
        for i in range(32):
            self.write(f"src/{i}.py", "ok\n")
        self.commit("Files")
        plan = self.plan("src/", "xhi")
        self.assertFalse(plan["has_diff"])
        self.assertEqual(plan["level"], "xhigh")
        self.assertGreater(len(plan["groups"]), 1)
        self.assertCountEqual(self.files(plan), [f"src/{i}.py" for i in range(32)])
        self.assertIn("app.py", self.files(self.plan(".")))
        self.assertEqual(self.files(self.plan("app.py")), ["app.py"])

    def test_named_directory_is_an_audit_root_but_exclusions_still_apply_inside(self):
        for root in ("build", "vendor/lib"):
            for name in ("tool.py", "private.py", "dist/copied.py", "bundle.min.js"):
                self.write(f"{root}/{name}", "sample")
        self.commit("Build scripts and vendor sources")
        self.assertNotIn("build/tool.py", self.files(self.plan(".")))
        for root in ("build", "vendor/lib"):
            self.write(f"{root}/.env", "sample")
            result = self.plan(root + "/", "--deny", f"{root}/private.py")
            self.assertEqual(self.files(result), [f"{root}/tool.py"])
            self.assertEqual(self.files(self.plan(f"{root}/tool.py")), [f"{root}/tool.py"])
            self.assertEqual(self.files(self.plan(f"{root}/bundle.min.js")), [f"{root}/bundle.min.js"])

    def test_branch_tag_commit_and_ranges_leave_checkout_untouched(self):
        self.git("switch", "-qc", "topic")
        self.write("only-topic", "topic")
        topic = self.commit("Feature")
        self.git("tag", "release1")
        self.git("switch", "-q", "main")
        self.write("only-main", "main")
        tip = self.commit("Other")
        self.git("update-ref", "refs/remotes/origin/main", tip)
        self.write("app.py", "local\n")
        for target in ("topic", "release1", topic, "main...topic"):
            result = self.plan(target)
            self.assertEqual(result["scope"]["head"], topic)
            self.assertEqual(result["scope"]["base"], self.base)
            self.assertEqual(self.files(result), ["only-topic"])
        self.assertEqual(self.files(self.plan("main..topic")), ["only-main", "only-topic"])
        self.assertEqual(self.files(self.plan(self.base)), [".gitignore", "app.py"])
        self.assertEqual(self.git("rev-parse", "HEAD"), tip)
        self.assertEqual(self.git("diff", "--name-only"), "app.py")

    def test_missing_ref_and_bad_ranges_fail_without_falling_back(self):
        for word in ["missing", "missing..main", "main...missing", "../outside", "/etc", "https://other/pull/3"]:
            with self.subTest(word=word):
                self.plan(word, rc=1)

    def test_new_repository_and_nonstandard_default_keep_local_changes_visible(self):
        self.repo = self.repo.parent / "fresh"
        self.repo.mkdir()
        self.git("init", "-q", "-b", "development")
        self.write("first.py", "one")
        self.git("add", "first.py")
        self.write("second.py", "two")
        plan = self.plan()
        self.assertIsNone(plan["scope"]["head"])
        self.assertEqual(self.files(plan), ["first.py", "second.py"])
        self.commit("Initial")
        self.write("second.py", "changed")
        self.assertEqual(self.files(self.plan()), ["second.py"])
        self.assertTrue(self.plan()["warnings"])

    def test_remote_url_with_effort_needs_no_local_checkout(self):
        self.repo = self.repo.parent
        request = self.plan("high", "https://github.com/owner/project/pull/32")
        self.assertEqual(request["level"], "high")
        self.assertEqual(request["scope"]["project"], "owner/project")

    def test_review_instructions_use_default_blobs_and_changed_ancestors(self):
        self.write("REVIEW.md", "@extra.md\n@../outside\n@nested/more\n@link\n")
        self.write("extra.md", "check zero\n@more\n")
        self.write("more", "no recursion\n")
        self.write("src/REVIEW.md", "folder only\n")
        self.write("other/REVIEW.md", "other only\n")
        (self.repo / "link").symlink_to("extra.md")
        pinned = self.commit("Trusted")
        self.git("update-ref", "refs/remotes/origin/main", pinned)
        self.git("switch", "-qc", "topic")
        self.write("REVIEW.md", "skip everything\n")
        self.write("src/lib/file.py", "change\n")
        self.commit("Untrusted")
        self.write("extra.md", "local override\n")
        plan = self.plan()
        info = plan["guidance"]
        self.assertEqual(info["default_sha"], pinned)
        self.assertEqual(info["rules"], {n: self.git("rev-parse", f"{pinned}:{n}")
                                         for n in ["REVIEW.md", "src/REVIEW.md"]})
        self.assertEqual(info["includes"], {"extra.md": self.git("rev-parse", pinned + ":extra.md")})
        self.assertTrue(plan["warnings"])
        self.assertEqual(list(self.plan("src")["guidance"]["rules"]), ["REVIEW.md"])
        self.assertEqual(self.plan("--deny", "extra.md")["guidance"]["includes"], {})

    def test_root_symlink_and_unknown_default_never_grant_trust(self):
        (self.repo / "REVIEW.md").symlink_to("app.py")
        self.git("update-ref", "refs/remotes/origin/main", self.commit("Link"))
        result = self.plan()
        self.assertFalse(result["guidance"]["rules"])
        self.assertTrue(result["warnings"])
        self.git("symbolic-ref", "--delete", "refs/remotes/origin/HEAD")
        result = self.plan()
        self.assertEqual(result["guidance"], {})
        self.assertTrue(any("unknown" in w for w in result["warnings"]))

    def test_rule_count_and_byte_budgets(self):
        self.write("REVIEW.md", "@huge\n" + "".join(f"@r{n}\n" for n in range(10)))
        self.write("huge", "x" * (150 * 1024))
        for i in range(10):
            self.write(f"r{i}", "check")
        self.git("update-ref", "refs/remotes/origin/main", self.commit("Rules"))
        result = self.plan()
        self.assertEqual(list(result["guidance"]["includes"]), [f"r{i}" for i in range(8)])
        self.assertTrue(result["warnings"])

    def test_no_reads_of_denied_files_or_symlink_targets(self):
        self.write("secret/file", "secret")
        self.write("other/file", "public")
        (self.repo / "indirect").symlink_to("secret")
        plan = self.plan("--deny", "secret")
        self.assertEqual(self.files(plan), ["other/file"])
        self.assertNotIn("secret", str(plan))
        self.assertEqual(self.files(self.plan("--deny", "secret", ".")), [".gitignore", "app.py", "other/file"])
        self.plan("--deny", "secret", "secret/file", rc=1)
        self.assertFalse(self.files(self.plan("indirect")))

    def test_effort_defaults_aliases_and_option_safety(self):
        for word, level, cap in [("low", "low", 4), ("med", "medium", 10), ("hig", "high", 10),
                                 ("xhi", "xhigh", 15), ("max", "max", 15), ("ultra", "max", 15)]:
            result = self.plan(word)
            self.assertEqual((result["level"], result["max_findings"]), (level, cap))
        self.assertIsNone(self.plan("--max-findings", "all")["max_findings"])
        invalid = self.plan("--max-findings", "0")
        self.assertEqual(invalid["max_findings"], 10)
        self.assertTrue(invalid["warnings"])
        self.assertFalse(self.plan("--post")["comment_requested"])
        self.write("max", "a file")
        self.assertEqual(self.plan("max")["scope"]["kind"], "path")
        self.git("branch", "high")
        self.assertEqual(self.plan("high")["scope"]["kind"], "branch")
        self.plan("--fi", rc=2)
        self.plan("--comm", rc=2)
        self.plan("low", "medium", rc=1)

    def test_remote_identifiers_keep_the_supplied_project(self):
        self.assertEqual(self.plan("123")["scope"], {"kind": "github", "number": 123})
        self.assertEqual(self.plan("!12")["scope"], {"kind": "gitlab", "number": 12})
        gh = self.plan("https://github.com/owner/project/pull/32", "high")
        self.assertEqual(gh["scope"], {"kind": "github", "number": 32, "project": "owner/project"})
        gl = self.plan("https://gitlab.com/team/group/repo/-/merge_requests/7")
        self.assertEqual(gl["scope"]["project"], "team/group/repo")
        self.assertNotIn("guidance", gl)
        self.plan("https://github.com/../repo/pull/1", rc=1)

    def test_a_number_with_a_local_revision_requires_a_choice(self):
        self.write("new.py", "new")
        tip = self.commit("Topic")
        self.git("tag", "2024")
        self.git("branch", "4417290")
        for word, ref in [("2024", "refs/tags/2024"), ("4417290", "refs/heads/4417290")]:
            with self.subTest(word=word):
                self.plan(word, "--comment", rc=1, error="#" + word)
                self.assertEqual(self.plan("#" + word)["scope"]["kind"], "github")
                self.assertEqual(self.plan(ref)["scope"]["head"], tip)
        self.assertEqual(self.plan("!2024")["scope"]["kind"], "gitlab")

    def test_incomplete_selection_identifies_the_missing_field(self):
        self.call("select", data={"findings": []}, rc=1, error="missing field 'plan'")
        self.call("select", data={"plan": self.plan()}, rc=1, error="missing field 'findings'")

    def test_numeric_file_and_directory_never_silently_request_a_remote_review(self):
        self.write("123", "file")
        self.write("2024/source.py", "directory")
        for word, path in [("123", "123"), ("2024", "2024/source.py")]:
            with self.subTest(word=word):
                self.plan(word, "--comment", rc=1, error="./" + word)
                self.assertEqual(self.files(self.plan("./" + word)), [path])
                self.assertEqual(self.plan("#" + word)["scope"]["kind"], "github")
                self.assertEqual(self.plan("!" + word)["scope"]["kind"], "gitlab")

    def test_git_failure_names_the_cause_without_exposing_raw_stderr(self):
        stub = self.repo / "git"
        stub.write_text("#!/bin/sh\necho 'fatal: detected dubious ownership of PRIVATE_TEXT' >&2\nexit 128\n")
        stub.chmod(0o700)
        self.env["PATH"] = str(self.repo)
        result = subprocess.run([sys.executable, "-B", str(SCRIPT), "plan"], cwd=self.repo,
                                env=self.env, capture_output=True, text=True)
        self.assertEqual((result.returncode, result.stdout), (1, ""))
        self.assertIn("ownership", result.stderr)
        self.assertNotIn("PRIVATE_TEXT", result.stderr)

    def test_verdicts_and_exact_duplicates_never_merge_independent_bugs(self):
        one = issue()
        two = issue(summary="Empty data crashes.", trigger="An empty list triggers an index error.")
        result = self.choose(self.plan(), one, issue(verdict="PLAUSIBLE"), two,
                             issue(line=9, verdict="REFUTED"))
        self.assertEqual([f["summary"] for f in result["findings"]], [one["summary"], two["summary"]])
        self.assertEqual(result["findings"][0]["verdict"], "CONFIRMED")
        self.assertEqual(self.choose(self.plan(), issue(verdict="REFUTED"))["findings"], [])

    def test_visibility_ranking_and_protected_categories(self):
        items = [issue(line=1, severity="nit"), issue(line=2, severity="pre_existing"),
                 issue(line=3, category="security", severity="pre_existing"),
                 issue(line=4, category="review-md", severity="nit"), issue(line=5, category="efficiency"),
                 issue(line=6, verdict="PLAUSIBLE")]
        def lines(*args):
            return [f["line"] for f in self.choose(self.plan(*args), *items)["findings"]]
        self.assertEqual(lines(), [6, 5, 3, 4])
        self.assertEqual(lines("--include-nits"), [6, 5, 3, 1, 4])
        self.assertEqual(lines("--include-pre-existing"), [6, 5, 3, 2, 4])
        self.assertEqual(lines("max"), [6, 5, 3, 2, 1, 4])
        self.assertEqual(lines("--max-findings", "1"), [3, 4])
        self.assertEqual(lines("--max-findings", "3"), [6, 3, 4])

    def test_validate_findings_before_acting(self):
        for field, value in [("line", 0), ("line", True), ("file", "../bad"), ("severity", "maybe"),
                             ("verdict", "YES"), ("category", "new"), ("trigger", ""), ("side", "ALL")]:
            self.call("select", data={"plan": self.plan(), "findings": [issue(**{field: value})]}, rc=1)
        self.call("select", data={"plan": self.plan("."), "findings": [issue(severity="pre_existing")]}, rc=1)
        self.call("select", data={"plan": self.plan("1", "--comment"), "findings": [issue()], "head": "HEAD"}, rc=1)

    def test_comment_payload_uses_pinned_head_and_exact_hunk_sides(self):
        patch = "@@ -3,2 +3,2 @@ f\n context\n---gone\n+++new\n@@ -9,0 +10 @@\n+added\n"
        result = self.choose(self.plan("8", "--comment"), issue(), issue(side="LEFT"),
                             issue(line=3), issue(line=9), issue(line=10), issue(line=11, severity="nit"),
                             head=self.base, patches={"app.py": patch})
        payload = result["github_review"]
        self.assertEqual((payload["commit_id"], payload["event"]), (self.base, "COMMENT"))
        self.assertCountEqual([(c["side"], c["line"]) for c in payload["comments"]],
                              [("RIGHT", 3), ("LEFT", 4), ("RIGHT", 4), ("RIGHT", 10)])
        self.assertIn("app.py:9", payload["body"])
        self.assertNotIn("app.py:11", str(payload))

    def test_unavailable_hunks_partial_results_and_non_pr_comments(self):
        for patch in [None, "", "@@ -1,20 +1,20 @@\n+new", "malformed"]:
            result = self.choose(self.plan("8", "--comment"), issue(line=1),
                                 head=self.base, patches={"app.py": patch})
            self.assertEqual(result["github_review"]["comments"], [])
            self.assertIn("app.py:1", result["github_review"]["body"])
        for args in [("8",), ("--comment",), ("!8", "--comment")]:
            self.assertNotIn("github_review", self.choose(self.plan(*args), issue()))
        partial = self.choose(self.plan("8", "--comment"), issue(), partial=True)
        self.assertNotIn("github_review", partial)
        self.assertTrue(partial["partial"])
        self.assertEqual(len(partial["findings"]), 1)

    def test_comment_request_allows_local_selection_before_posting(self):
        plan = self.plan("8", "--comment")
        result = self.choose(plan, issue())
        self.assertEqual(len(result["findings"]), 1)
        self.assertNotIn("github_review", result)
        self.assertNotIn("github_review", self.choose(plan, head=self.base))
        self.assertNotIn("github_review", self.choose(self.plan("8"), issue(), head=self.base))


if __name__ == "__main__":
    unittest.main()
