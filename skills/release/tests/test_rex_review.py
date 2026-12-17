"""Exercise watcher, real Git evidence and worker without a model or a network."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

WATCH = Path(__file__).resolve().parents[1] / "watch-pr-reviews.sh"


class RexReview(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.cwd = Path(tmp.name).resolve()
        self.watcher = WATCH
        self.slug = ["owner", "app"]
        self.env = dict(os.environ, PATH=f"{self.cwd}:{os.environ['PATH']}",
                        WATCH_PR_REVIEWS_POLL_CMD=str(self.cwd / "poll"), GH_TOKEN="fixture")
        self.git("init", "-q")
        self.git("remote", "add", "origin", "https://github.com/owner/app.git")
        self.commit("first")
        base = self.git("rev-parse", "HEAD")
        self.commit("review me")
        self.head = self.git("rev-parse", "HEAD")
        self.snapshot = dict(head_sha=self.head, base_sha=base, ci=dict(status="success"),
                             review_decision=None, unowed_lane_blocks=[], other_reviews=[],
                             lanes={"codex-policy": dict(expected=False, gating=True, state="none")},
                             enrollment={"rex-policy": dict(enrolled=True, eligible=True)},
                             merge_state=dict(status="CLEAN", mergeable="MERGEABLE"))
        self.script("poll", 'if test -e polled; then cat second; else touch polled; cat first; fi')
        self.script("rex", """echo launched >>calls
while test "$#" -gt 0; do
  case "$1" in
    --cwd) cp "$2/packet" evidence; cd "$2"; shift ;;
    --) shift; exec "$@" ;;
  esac
  shift
done
exit 1""")
        self.answer("PASS")

    def script(self, name: str, body: str) -> None:
        path = self.cwd / name
        path.write_text("#!/bin/bash\nset -e\n" + body + "\n")
        path.chmod(0o700)

    def git(self, *args: str) -> str:
        return subprocess.check_output(["git", "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false",
                                        "-c", "user.name=Tester", "-c", "user.email=t@example.org", *args],
                                       cwd=self.cwd, text=True).strip()

    def commit(self, content: str) -> None:
        (self.cwd / "change").write_text(content + "\n")
        self.git("add", "change")
        self.git("commit", "-qm", "test")

    def answer(self, verdict: str, agent: str = "claude", summary: str = "Checked rules") -> None:
        response = json.dumps(dict(head=self.head, verdict=verdict, summary=summary))
        check = 'grep -q "review me"' if agent == "claude" else (
            '[[ " $* " == *" --sandbox enabled "* && " $* " == *" --tools Read "* ]]\n'
            'grep -q "review me" part-*.txt')
        self.script(agent, f"""test -z "$GH_TOKEN"
test ! -e .git
{check}
echo '{response}'""")

    def watch(self, agent: str = "claude", rc: int = 0, **second: object) -> str:
        for name, data in [("first", self.snapshot), ("second", dict(self.snapshot, **second))]:
            (self.cwd / name).write_text(json.dumps(data))
        opts = ["--rex-review", agent] if agent else []
        proc = subprocess.run(["bash", str(self.watcher), *opts, *self.slug, "1"], env=self.env,
                              cwd=self.cwd, text=True, capture_output=True, timeout=20)
        self.diagnostic = proc.stderr
        self.assertEqual(rc, proc.returncode, proc.stderr)
        if rc:
            self.assertEqual("", proc.stdout)
            return ""
        self.result = json.loads(proc.stdout)
        return self.result["watch"]["result"]

    def test_review_once_and_refresh(self) -> None:
        self.assertEqual("ready", self.watch())
        self.assertEqual("launched\n", (self.cwd / "calls").read_text())

    def test_grok_block(self) -> None:
        self.answer("BLOCK", "grok")
        self.assertEqual("changes_requested", self.watch("grok"))

    def test_without_choice(self) -> None:
        self.assertEqual("local_review_required", self.watch(""))
        self.assertFalse((self.cwd / "calls").exists())

    def test_failed_cli(self) -> None:
        self.script("claude", "exit 1")
        self.watch(rc=2)

    def test_invalid_answer(self) -> None:
        self.answer("OK")
        self.watch(rc=2)

    def test_stale_review(self) -> None:
        self.watch(rc=2, head_sha="1" * 40)

    def test_red_after_review(self) -> None:
        self.assertEqual("ci_failure", self.watch(ci=dict(status="failure")))

    def test_foreign_pr(self) -> None:
        self.snapshot["enrollment"] = {"rex-policy": dict(enrolled=True, eligible=False)}
        self.watch(rc=2)
        self.assertFalse((self.cwd / "calls").exists())

    def test_unenrolled(self) -> None:
        self.snapshot["enrollment"] = {"rex-policy": dict(enrolled=False, eligible=True)}
        self.assertEqual("ready", self.watch())
        self.assertFalse((self.cwd / "calls").exists())

    def test_ambiguous_answer(self) -> None:
        self.script("claude", """echo '{"head":"%s","verdict":"BLOCK","verdict":"PASS","summary":"ok"}'""" % self.head)
        self.watch(rc=2)

    def test_long_block_keeps_findings(self) -> None:
        self.answer("BLOCK", summary="first finding " + "x" * 5000)
        self.assertEqual("changes_requested", self.watch())
        summary = self.result["local_review"]["summary"]
        self.assertTrue(summary.startswith("first finding"))
        self.assertIn("truncated", summary)

    def test_long_pass_is_incomplete(self) -> None:
        self.answer("PASS", summary="x" * 5000)
        self.watch(rc=2)

    def test_packet_limit_before_dispatch(self) -> None:
        self.commit("x" * 430_000)
        self.snapshot["head_sha"] = self.git("rev-parse", "HEAD")
        self.watch(rc=2)
        self.assertFalse((self.cwd / "calls").exists())

    def test_policy_repo_reads_committed_rules(self) -> None:
        self.slug = ["gamussa", "coding-policy"]
        self.git("remote", "set-url", "origin", "https://github.com/gamussa/coding-policy.git")
        (self.cwd / "rules").mkdir()
        rule = self.cwd / "rules/example.md"
        rule.write_text("committed rule")
        ref = self.cwd / "skills" / "release" / "references" / "rex-review.md"
        ref.parent.mkdir(parents=True)
        ref.write_text("binding local review detail")
        self.git("add", "rules/example.md", str(ref))
        self.commit("review me again")
        rule.write_text("uncommitted policy")
        self.head = self.git("rev-parse", "HEAD")
        self.snapshot["head_sha"] = self.head
        self.answer("PASS")
        self.assertEqual("ready", self.watch())
        self.assertIn("binding local review detail", (self.cwd / "evidence").read_text())
        self.assertIn("committed rule", (self.cwd / "evidence").read_text())
        self.assertNotIn("uncommitted policy", (self.cwd / "evidence").read_text())

    def install_fixture(self) -> None:
        prefix = "acr__gamussa__coding-policy__"
        root = self.cwd / "installed" / "skills"
        installed = root / (prefix + "release")
        for name in ("onboard-repo", "rex-teamlead", "release"):
            refs = root / (prefix + name) / "references/rules"
            refs.mkdir(parents=True)
            (refs / "rule.md").write_text("installed reference " + name)
        for name in ("watch-pr-reviews.sh", "origin-repo.sh", "rex-review.py",
                     "references/ci-safety-details.md", "references/rex-review.md"):
            (installed / name).write_bytes((WATCH.parent / name).read_bytes())
        self.watcher = installed / WATCH.name

    def test_untracked_installed_rule_block(self) -> None:
        self.install_fixture()
        (self.cwd / "AGENTS.md").write_text(
            "private preamble\n<!-- acr:begin id=abc source=github:gamussa/coding-policy adapter=codex -->\n"
            "## ACR package: github:gamussa/coding-policy\ninstalled rules\n<!-- acr:end id=abc -->\nprivate footer")
        self.assertEqual("ready", self.watch())
        evidence = (self.cwd / "evidence").read_text()
        self.assertIn("installed rules", evidence)
        self.assertNotIn("private preamble", evidence)
        self.assertNotIn("private footer", evidence)

    def test_installed_policy_wins_over_head_heading(self) -> None:
        self.install_fixture()
        source = self.cwd / "AGENTS.md"
        source.write_text("## ACR package: github:gamussa/coding-policy\nproject text")
        self.git("add", "AGENTS.md")
        self.commit("review me again")
        self.head = self.git("rev-parse", "HEAD")
        self.snapshot["head_sha"] = self.head
        self.answer("PASS")
        source.write_text("<!-- acr:begin id=abc source=github:gamussa/coding-policy adapter=codex -->\n"
                          "## ACR package: github:gamussa/coding-policy\ntrusted rules\n<!-- acr:end id=abc -->")
        self.assertEqual("ready", self.watch())
        self.assertIn("trusted rules", (self.cwd / "evidence").read_text())

    def test_legacy_text_explains_failure_before_dispatch(self) -> None:
        (self.cwd / "legacy").write_bytes(b"caf\xe9\n")
        self.git("add", "legacy")
        self.commit("new text")
        self.snapshot["head_sha"] = self.git("rev-parse", "HEAD")
        self.watch(rc=2)
        self.assertIn("Non-UTF-8 text in git diff", self.diagnostic)
        self.assertFalse((self.cwd / "calls").exists())

    def test_raw_path_in_tree_does_not_break_review(self) -> None:
        blob = self.git("rev-parse", "HEAD:change")
        self.git("update-index", "--add", "--cacheinfo", "100644", blob, os.fsdecode(b"legacy-\xff"))
        self.commit("review me again")
        self.head = self.git("rev-parse", "HEAD")
        self.snapshot["head_sha"] = self.head
        self.answer("PASS")
        self.assertEqual("ready", self.watch())
        self.assertIn(r"legacy-\377", (self.cwd / "evidence").read_text())

    def test_missing_policy_block(self) -> None:
        self.install_fixture()
        self.watch(rc=2)
        self.assertFalse((self.cwd / "calls").exists())

    def test_installed_references(self) -> None:
        self.install_fixture()
        (self.cwd / "AGENTS.md").write_text("## ACR package: github:gamussa/coding-policy")
        self.git("add", "AGENTS.md")
        self.commit("review me again")
        self.head = self.git("rev-parse", "HEAD")
        self.snapshot["head_sha"] = self.head
        self.answer("PASS")
        self.assertEqual("ready", self.watch())
        self.assertIn("installed reference rex-teamlead", (self.cwd / "evidence").read_text())

    def test_wrong_checkout(self) -> None:
        self.commit("unrelated")
        self.watch(rc=2)
        self.assertFalse((self.cwd / "calls").exists())


if __name__ == "__main__":
    unittest.main()
