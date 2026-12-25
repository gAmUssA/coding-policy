#!/usr/bin/env python3
"""Run live_code.py against disposable local repositories, with no network."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest

SKILL = Path(__file__).resolve().parents[1]
HELPER = SKILL / "live_code.py"
EXAMPLE = SKILL / "examples" / "hello"
FAKE_VALUE = "fake-value-1234"
WAIT_SECONDS = 20


class LiveCode(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name).resolve()
        self.temp = self.root / "tmp"
        self.temp.mkdir()
        self.repo = self.root / "talk"
        self.repo.mkdir()
        self.mark = self.root / "mark"
        config = self.root / "gitconfig"
        config.write_text("[user]\nname = Demo\nemail = demo@example.invalid\n")
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(HOME=str(self.root), TMPDIR=str(self.temp), GIT_CONFIG_GLOBAL=str(config),
                        GIT_CONFIG_NOSYSTEM="1", LIVE_CODE_FAKE=FAKE_VALUE)
        self.git("init", "-q", "-b", "main")

    def git(self, *args: str, cwd: Path | None = None) -> str:
        return subprocess.run(["git", *args], cwd=cwd or self.repo, env=self.env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, **files: str) -> str:
        for name, text in files.items():
            (self.repo / name).write_text(text)
        self.git("add", "-A")
        self.git("commit", "-qm", "demo")
        return self.git("rev-parse", "HEAD")

    def manifest(self, *steps: dict[str, object], **fields: object) -> str:
        demo: dict[str, object] = dict(schema_version=1, reset="rm -f state", steps=list(steps))
        return json.dumps({**demo, **fields})

    def step(self, name: str, run: str, expect: str = "ok", **more: object) -> dict[str, object]:
        return dict(name=name, run=run, expect=expect, **more)

    def call(self, *args: object, code: int = 0) -> tuple[dict, str]:
        done = subprocess.run([sys.executable, str(HELPER), *map(str, args)], env=self.env,
                              capture_output=True, text=True, timeout=120)
        self.assertEqual(done.returncode, code, done.stdout + done.stderr)
        return json.loads(done.stdout or "{}"), done.stdout + done.stderr

    def refuse(self, reason: str, *args: object) -> str:
        """Expect exit 2 from the helper itself, for the stated reason."""
        report, text = self.call(*args, code=2)
        self.assertEqual(report.get("status"), "error", text)
        self.assertIn(reason, report["error"])
        return text

    def example(self) -> Path:
        demo = self.repo / "demos" / "hello"
        shutil.copytree(EXAMPLE, demo, ignore=shutil.ignore_patterns("work"))
        self.commit()
        return demo

    def confirmation(self, *args: object) -> str:
        return self.call(*args, code=3)[0]["confirm"]

    def leftovers(self) -> list[str]:
        return sorted(p.name for p in self.temp.iterdir())

    def snapshot(self) -> dict[str, object]:
        files = {str(p.relative_to(self.repo)): p.read_bytes()
                 for p in sorted(self.repo.rglob("*")) if p.is_file() and ".git" not in p.parts}
        refs = [r for r in self.git("for-each-ref").splitlines() if "refs/live-code/" not in r]
        index = hashlib.sha256((self.repo / ".git" / "index").read_bytes()).hexdigest()
        return dict(files=files, refs=refs, index=index, head=self.git("rev-parse", "HEAD"),
                    branch=self.git("symbolic-ref", "HEAD"), stash=self.git("stash", "list"),
                    config=(self.repo / ".git" / "config").read_text())


class Rehearse(LiveCode):
    def test_example_is_timed_and_verified_twice(self) -> None:
        report, _ = self.call("rehearse", self.example(), "--slot-minutes", 5, "--trust")
        self.assertEqual(report["status"], "passed")
        self.assertEqual([(s["number"], s["name"], s["status"]) for s in report["steps"]],
                         [(1, "hello", "passed"), (2, "names", "passed"), (3, "count", "passed")])
        self.assertEqual(report["reset"]["status"], "passed")
        self.assertEqual(report["replay_after_reset"]["status"], "passed")
        self.assertAlmostEqual(report["margin_seconds"], 300 - report["measured_seconds"], places=2)
        for record in (report["startup"], *report["steps"]):
            self.assertIsInstance(record["seconds"], float)
        self.assertAlmostEqual(report["measured_seconds"], sum(
            r["seconds"] for r in (report["startup"], *report["steps"])), places=2)
        self.assertIn(report["slowest"]["name"], ["setup", "hello", "names", "count"])
        self.assertEqual(self.leftovers(), [])

    def test_no_slot_means_no_margin(self) -> None:
        report, _ = self.call("rehearse", self.example(), "--trust")
        self.assertNotIn("margin_seconds", report)

    def test_without_trust_commands_are_shown_and_nothing_runs(self) -> None:
        run = f"echo ok; touch {self.mark}"
        self.commit(**{"demo.yaml": self.manifest(self.step("one", run))})
        report, text = self.call("rehearse", self.repo, code=3)
        self.assertEqual(report["status"], "preview")
        self.assertIn(run, [c["run"] for c in report["commands"]])
        self.assertIn("--trust", text)
        self.assertFalse(self.mark.exists())

    def test_confirmation_runs_only_what_was_previewed(self) -> None:
        demo = self.manifest(self.step("one", "echo ok"))
        changed = self.manifest(self.step("one", f"touch {self.mark}; echo ok"))
        self.commit(**{"demo.yaml": demo})
        draft = self.root / "draft.yaml"
        draft.write_text(demo)
        actions = [("rehearse", self.repo), ("checkpoint", self.repo, "one"),
                   ("rehearse", self.repo, "--manifest", draft)]
        confirmed = [(*action, "--confirm", self.confirmation(*action)) for action in actions]
        for call in confirmed:
            self.call(*call)
        saved = self.git("for-each-ref", "refs/live-code")

        draft.write_text(changed)
        self.refuse("Preview it again", *confirmed[2])
        self.commit(**{"demo.yaml": changed})
        for call in confirmed[:2]:
            self.refuse("Preview it again", *call)
        self.assertFalse(self.mark.exists())
        self.assertEqual(self.git("for-each-ref", "refs/live-code"), saved)
        self.assertEqual(self.leftovers(), [])

    def test_confirmation_covers_files_the_commands_use(self) -> None:
        self.commit(app="echo ok", **{"demo.yaml": self.manifest(self.step("one", "sh app"))})
        confirm = self.confirmation("rehearse", self.repo)
        self.commit(app=f"touch {self.mark}; echo ok")
        self.refuse("Preview it again", "rehearse", self.repo, "--confirm", confirm)
        self.assertFalse(self.mark.exists())

    def test_confirmation_belongs_to_one_action_and_step(self) -> None:
        demo = self.example()
        confirm = self.confirmation("checkpoint", demo, "hello")
        self.refuse("Preview it again", "checkpoint", demo, "names", "--confirm", confirm)
        self.refuse("Preview it again", "rehearse", demo, "--confirm", confirm)

    def test_slot_must_stay_finite_in_seconds(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(self.step("one", f"touch {self.mark}; echo ok"))})
        for slot in ("1e308", "inf", "nan", "0", "-1"):
            with self.subTest(slot):
                _, text = self.call("rehearse", self.repo, "--slot-minutes", slot, "--trust", code=2)
                self.assertIn("--slot-minutes: invalid", text)
                self.assertFalse(self.mark.exists())
        report, _ = self.call("rehearse", self.repo, "--slot-minutes", 5, "--trust")
        self.assertEqual(report["slot_seconds"], 300)

    def test_temporary_folder_inside_the_source_is_refused(self) -> None:
        demo = self.example()
        inside = self.repo / "tmp"
        inside.mkdir()
        self.env["TMPDIR"] = str(inside)
        for more in ([], ["--keep"]):
            self.refuse("outside the source", "rehearse", demo, *more, "--trust")
            self.assertEqual(list(inside.iterdir()), [])

    def test_failure_stops_resets_and_hides_output(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", "echo ok"),
            self.step("two", 'echo "$LIVE_CODE_FAKE"; echo "$LIVE_CODE_FAKE" >&2; exit 4'),
            self.step("three", f"touch {self.mark}"),
            env=["LIVE_CODE_FAKE"], reset=f"touch {self.root}/was-reset")})
        report, text = self.call("rehearse", self.repo, "--slot-minutes", 5, "--trust", code=1)
        self.assertEqual([s["status"] for s in report["steps"]], ["passed", "failed", "not-run"])
        self.assertIn("Step 2 (two) exited 4", report["error"])
        self.assertNotIn(FAKE_VALUE, text)
        for absent in ("margin_seconds", "measured_seconds"):
            self.assertNotIn(absent, report)
        self.assertNotIn("seconds", report["steps"][2])
        self.assertFalse(self.mark.exists())
        self.assertTrue((self.root / "was-reset").exists())
        self.assertEqual(self.leftovers(), [])

    def test_wrong_output_fails_without_echoing_it(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(self.step("one", f"echo {FAKE_VALUE[::-1]}"))})
        report, text = self.call("rehearse", self.repo, "--trust", code=1)
        self.assertEqual(report["steps"][0]["status"], "unexpected-output")
        self.assertNotIn(FAKE_VALUE[::-1], text)

    def test_large_output_is_searched_to_the_end(self) -> None:
        run = "i=0; while [ $i -lt 20000 ]; do echo 0123456789; i=$((i+1)); done; printf the-; echo end"
        self.commit(**{"demo.yaml": self.manifest(self.step("one", run, "the-end"))})
        report, text = self.call("rehearse", self.repo, "--trust")
        self.assertEqual(report["status"], "passed")
        self.assertLess(len(text), 4000)

    def test_noisy_setup_does_not_slow_the_run(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", "echo ok"), setup="head -c 100000000 /dev/zero", timeout_seconds=5)})
        self.call("rehearse", self.repo, "--trust")

    def assert_dead(self, pid_file: Path) -> None:
        pid = int(pid_file.read_text())
        give_up = time.monotonic() + WAIT_SECONDS
        while time.monotonic() < give_up:
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.05)
        self.fail("the background process is still running")

    def test_timeout_stops_background_processes(self) -> None:
        run = f"sleep 300 & echo $! > {self.mark}; wait"
        self.commit(**{"demo.yaml": self.manifest(self.step("one", run), timeout_seconds=1)})
        report, _ = self.call("rehearse", self.repo, "--trust", code=1)
        self.assertEqual(report["steps"][0]["status"], "timed-out")
        self.assert_dead(self.mark)

    def test_background_process_ends_with_its_step(self) -> None:
        run = f"sleep 300 & echo $! > {self.mark}; echo ok"
        self.commit(**{"demo.yaml": self.manifest(self.step("one", run))})
        self.call("rehearse", self.repo, "--trust")
        self.assert_dead(self.mark)

    def interrupt_when(self, ready: Path) -> None:
        """Rehearse, then send the helper SIGTERM once a demo command has created the file."""
        with subprocess.Popen([sys.executable, str(HELPER), "rehearse", str(self.repo), "--trust"],
                              env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            give_up = time.monotonic() + WAIT_SECONDS
            while not ready.exists() and time.monotonic() < give_up:
                time.sleep(0.05)
            proc.send_signal(signal.SIGTERM)
            proc.communicate(timeout=WAIT_SECONDS)
        self.assertEqual(proc.returncode, 130)

    def test_termination_cleans_up(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", f"echo $$ > {self.mark}.new; mv {self.mark}.new {self.mark}; sleep 300"),
            reset=f"touch {self.root}/was-reset")})
        self.interrupt_when(self.mark)
        self.assert_dead(self.mark)
        self.assertTrue((self.root / "was-reset").exists())
        self.assertEqual(self.leftovers(), [])

    def worker(self, on_term: str) -> str:
        """Start a background process that outlives its shell. The step goes on once it handles SIGTERM."""
        ready = self.root / "ready"
        return (f"rm -f {ready}; (trap '{on_term}' TERM; touch {ready}; "
                "i=0; while [ $i -lt 1500 ]; do sleep 0.02; i=$((i+1)); done) & "
                f"echo $! > {self.mark}; while [ ! -e {ready} ]; do sleep 0.01; done; echo ok")

    def test_background_cleanup_finishes_before_reset(self) -> None:
        cleaned = self.root / "cleaned"
        run = self.worker(f"sleep 0.1; touch {cleaned}; exit")
        reset = f"rm {cleaned} && touch {self.root}/was-reset"
        for label, more, code, status in (("shell gone", "", 0, "passed"), ("timeout", "; wait", 1, "timed-out")):
            with self.subTest(label):
                self.commit(**{"demo.yaml": self.manifest(
                    self.step("one", run + more), reset=reset, timeout_seconds=2)})
                report, text = self.call("rehearse", self.repo, "--trust", code=code)
                self.assertEqual(report["steps"][0]["status"], status)
                self.assertNotIn("by hand", text)
                (self.root / "was-reset").unlink()
                self.assert_dead(self.mark)

    def test_background_process_that_ignores_sigterm_is_killed(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(self.step("one", self.worker("")))})
        self.call("rehearse", self.repo, "--trust")
        self.assert_dead(self.mark)

    def test_interrupt_during_shutdown_still_kills_the_group(self) -> None:
        asked = self.root / "asked"
        self.commit(**{"demo.yaml": self.manifest(self.step("one", self.worker(f"touch {asked}")))})
        self.interrupt_when(asked)
        self.assert_dead(self.mark)
        self.assertEqual(self.leftovers(), [])

    def test_missing_needs_stop_the_run_without_values(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", f"touch {self.mark}; echo ok"), requires=["sh", "no-such-tool-here"],
            env=["LIVE_CODE_FAKE", "LIVE_CODE_ABSENT"])})
        report, text = self.call("rehearse", self.repo, "--trust", code=1)
        self.assertEqual({c["name"]: c["found"] for c in report["checks"]},
                         {"sh": True, "no-such-tool-here": False, "LIVE_CODE_FAKE": True, "LIVE_CODE_ABSENT": False})
        self.assertIn("no-such-tool-here", report["error"])
        self.assertNotIn(FAKE_VALUE, text)
        self.assertFalse(self.mark.exists())

    def test_reset_that_leaves_state_behind_fails(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", "echo x >> state; echo lines: $(grep -c . state)", "lines: 1"), reset="true")})
        report, _ = self.call("rehearse", self.repo, "--trust", code=1)
        self.assertEqual(report["steps"][0]["status"], "passed")
        self.assertEqual(report["replay_after_reset"]["status"], "failed")
        self.assertIn("after reset", report["error"])

    def test_readme_path_uses_a_manifest_outside_the_project(self) -> None:
        self.commit(README="Run: echo ok")
        self.refuse("--manifest FILE", "rehearse", self.repo, "--trust")
        draft = self.root / "draft.yaml"
        draft.write_text(self.manifest(self.step("one", "cat README", "echo ok")))
        report, _ = self.call("rehearse", self.repo, "--manifest", draft, "--trust")
        self.assertEqual(report["status"], "passed")

    def test_keep_leaves_the_workspace(self) -> None:
        report, _ = self.call("rehearse", self.example(), "--keep", "--trust")
        self.assertTrue((Path(report["demo_folder"]) / "demo.yaml").is_file())

    def test_repository_hooks_and_remotes_stay_out(self) -> None:
        hook = f"#!/bin/sh\ntouch {self.mark}\n"
        for folder in (self.repo / ".git" / "hooks", self.root / "template" / "hooks"):
            folder.mkdir(parents=True, exist_ok=True)
            (folder / "post-checkout").write_text(hook)
            (folder / "post-checkout").chmod(0o755)
        self.git("config", "--global", "init.templateDir", str(self.root / "template"))
        self.git("remote", "add", "origin", "https://example.invalid/demo.git")
        self.commit(**{"demo.yaml": self.manifest(self.step("one", "test -z \"$(git remote)\" && echo ok"))})
        self.call("rehearse", self.repo, "--trust")
        self.assertFalse(self.mark.exists())


    def test_commands_keep_the_presenters_path_and_their_own_repository(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(
            self.step("one", f"echo \"$PATH\" > {self.mark}; git rev-parse --show-toplevel >> {self.mark}; echo ok"))})
        path = self.env["PATH"] = os.pathsep.join(["/usr/local/bin", "/usr/bin", "/bin"])
        # What `uv run` does to its child, plus a Git override left by a calling hook.
        self.env.update(PATH=f"{Path(sys.executable).resolve().parent}{os.pathsep}{path}", UV="/uv",
                        GIT_DIR=str(self.repo / ".git"), GIT_WORK_TREE=str(self.repo))
        self.call("rehearse", self.repo, "--trust")
        seen, top = self.mark.read_text().splitlines()
        self.assertEqual(seen, path)
        self.assertTrue(Path(top).is_relative_to(self.temp))


class Checkpoints(LiveCode):
    def test_dirty_source_is_preserved_and_left_out(self) -> None:
        demo = self.example()
        (demo / "steps" / "2-names.sh").write_text("echo uncommitted\n")
        (demo / "steps" / "1-hello.sh").write_text("echo staged\n")
        self.git("add", "demos/hello/steps/1-hello.sh")
        (demo / "notes.txt").write_text("untracked\n")
        before = self.snapshot()

        report, _ = self.call("rehearse", demo, "--trust")
        self.assertEqual(report["uncommitted_files_left_out"], 3)
        self.assertEqual(self.call("checkpoint", demo, "names", "--trust")[0]["status"], "ready")
        self.assertEqual(self.call("checkpoint", demo, "3", "--trust")[0]["name"], "count")
        by_name, _ = self.call("rescue", demo, "names", "--trust")
        by_number, _ = self.call("rescue", demo, "3", "--trust")

        self.assertEqual(self.snapshot(), before)
        first, second = Path(by_name["demo_folder"]), Path(by_number["demo_folder"])
        self.assertEqual((first / "work/greet.sh").read_text(), (EXAMPLE / "steps/2-names.sh").read_text())
        self.assertFalse((first / "work/runs.txt").exists())
        self.assertEqual((second / "work/runs.txt").read_text(), "run\n")
        self.assertFalse((first / "notes.txt").exists())
        self.assertEqual(by_name["continue_with"], dict(number=3, name="count"))
        self.assertIsNone(by_number["continue_with"])
        for folder in (first, second):
            self.assertFalse(folder.is_relative_to(self.repo))
            self.assertEqual(self.git("remote", cwd=folder), "")
        self.assertEqual(self.leftovers(), [])

    def test_rescue_uses_the_verified_commit(self) -> None:
        good = self.commit(app="ok", **{"demo.yaml": self.manifest(self.step("one", "cat app"))})
        self.call("checkpoint", self.repo, "one", "--trust")
        self.commit(app="broken")
        report, _ = self.call("rescue", self.repo, 1, "--trust")
        self.assertEqual(report["commit"], good)
        self.assertEqual((Path(report["demo_folder"]) / "app").read_text(), "ok")

    def test_failed_checkpoint_is_not_saved(self) -> None:
        self.commit(**{"demo.yaml": self.manifest(self.step("one", "echo ok"), self.step("two", "false"))})
        self.call("checkpoint", self.repo, "two", "--trust", code=1)
        self.assertEqual(self.git("for-each-ref", "refs/live-code"), "")
        self.call("checkpoint", self.repo, "one", "--trust")
        self.refuse("Ready: 1 one.", "rescue", self.repo, "two", "--trust")

    def test_preview_saves_and_creates_nothing(self) -> None:
        demo = self.example()
        self.call("checkpoint", demo, "hello", code=3)
        self.assertEqual(self.git("for-each-ref", "refs/live-code"), "")
        self.call("checkpoint", demo, "hello", "--trust")
        report, _ = self.call("rescue", demo, "hello", code=3)
        self.assertEqual([c["when"] for c in report["commands"]], ["setup", "step 1 (hello)"])
        self.assertEqual([p.name for p in self.root.glob("talk-*")], [])

    def test_failed_rescue_is_concise_and_keeps_its_folder(self) -> None:
        self.mark.touch()
        self.commit(**{"demo.yaml": self.manifest(self.step("one", "echo ok"), setup=f"test -e {self.mark}")})
        self.call("checkpoint", self.repo, "one", "--trust")
        self.mark.unlink()
        report, _ = self.call("rescue", self.repo, "one", "--trust", code=1)
        self.assertEqual(report["status"], "failed")
        self.assertIn("Setup exited 1", report["error"])
        self.assertTrue(Path(report["demo_folder"]).is_dir())
        self.assertNotIn("continue_with", report)

    def test_rescue_never_reuses_a_folder(self) -> None:
        demo = self.example()
        self.call("checkpoint", demo, "hello", "--trust")
        folders = [self.call("rescue", demo, "hello", "--trust")[0]["workspace"] for _ in range(2)]
        self.assertEqual([Path(f).name for f in folders], ["talk-rescue-hello", "talk-rescue-hello-2"])
        chosen = self.root / "stage"
        self.call("rescue", demo, "hello", "--into", chosen, "--trust")
        keep = chosen / "keep"
        keep.touch()
        self.refuse("already exists", "rescue", demo, "hello", "--into", chosen, "--trust")
        self.assertTrue(keep.exists())
        self.refuse("outside the source", "rescue", demo, "hello", "--into", self.repo / "inside", "--trust")
        self.assertFalse((self.repo / "inside").exists())

    def test_steps_can_use_earlier_commits(self) -> None:
        one = self.commit(app="echo version one")
        two = self.commit(app="echo version two")
        self.commit(app="echo final", **{"demo.yaml": self.manifest(
            self.step("first", "sh app", "version one", commit=one),
            self.step("second", "sh app", "version two", commit=two))})
        self.call("rehearse", self.repo, "--trust")
        self.call("checkpoint", self.repo, "first", "--trust")
        self.call("checkpoint", self.repo, "second", "--trust")
        texts = [(Path(self.call("rescue", self.repo, n, "--trust")[0]["demo_folder"]) / "app").read_text()
                 for n in (1, 2)]
        self.assertEqual(texts, ["echo version one", "echo version two"])

    def test_unrelated_commit_is_refused(self) -> None:
        self.commit(app="x")
        self.git("checkout", "-q", "--orphan", "other")
        other = self.commit(app="y")
        self.git("checkout", "-q", "main")
        self.commit(**{"demo.yaml": self.manifest(self.step("one", f"touch {self.mark}; echo ok", commit=other))})
        self.refuse("from the history", "rehearse", self.repo, "--trust")
        self.assertFalse(self.mark.exists())

    def test_reordered_steps_replace_their_old_checkpoints(self) -> None:
        one, two = self.step("one", "echo ok"), self.step("two", "echo ok")
        old = self.commit(**{"demo.yaml": self.manifest(one, two)})
        self.call("checkpoint", self.repo, "one", "--trust")
        self.call("checkpoint", self.repo, "two", "--trust")
        self.commit(**{"demo.yaml": self.manifest(two, one)})
        report, _ = self.call("checkpoint", self.repo, "one", "--trust")
        self.assertEqual(sorted(r["name"] for r in report["replaced"]), ["one", "two"])
        self.assertEqual({r["commit"] for r in report["replaced"]}, {old})
        names = self.git("for-each-ref", "--format=%(refname:lstrip=3)", "refs/live-code").splitlines()
        self.assertEqual(names, ["2-one"])

    def test_demos_in_one_repository_stay_separate(self) -> None:
        for name in ("a", "b"):
            (self.repo / name).mkdir()
            (self.repo / name / "demo.yaml").write_text(self.manifest(self.step("one", "echo ok")))
        self.commit()
        self.call("checkpoint", self.repo / "a", "one", "--trust")
        self.refuse("Ready: none", "rescue", self.repo / "b", "one", "--trust")


class Manifest(LiveCode):
    def test_bad_manifests_are_refused_without_echoing_values(self) -> None:
        good = json.loads(self.manifest(self.step("one", f"touch {self.mark}; echo ok")))
        step = good["steps"][0]
        bad: dict[str, tuple[str, object]] = {
            "block YAML": ("not JSON syntax", f"schema_version: 1\nreset: {FAKE_VALUE}\n"),
            "tab": ("tab", "{\t\"schema_version\": 1}"),
            "deep nesting": ("nested too deeply", "[" * 200000 + "]" * 200000),
            "huge number": ("nested too deeply", json.dumps(good)[:-1] + ', "timeout_seconds": ' + "1" * 5000 + "}"),
            "repeated key": ("repeats a field", json.dumps(good)[:-1] + ', "reset": "true"}'),
            "not an object": ("must be an object", [good]),
            "newer schema": ("schema_version", {**good, "schema_version": 2}),
            "boolean schema": ("schema_version", {**good, "schema_version": True}),
            "unknown field": ("unknown field", {**good, "teardown": FAKE_VALUE}),
            "no reset": ("needs reset", {k: v for k, v in good.items() if k != "reset"}),
            "no steps": ("1 to 50", {**good, "steps": []}),
            "env with a value": ("names only", {**good, "env": [f"TOKEN={FAKE_VALUE}"]}),
            "env object": ("names only", {**good, "env": {"TOKEN": FAKE_VALUE}}),
            "tool with a path": ("names only", {**good, "requires": [f"../{FAKE_VALUE}"]}),
            "zero timeout": ("timeout_seconds", {**good, "timeout_seconds": 0}),
            "huge timeout": ("timeout_seconds", {**good, "timeout_seconds": 86400}),
            "no expect": ("needs expect", {**good, "steps": [{k: v for k, v in step.items() if k != "expect"}]}),
            "empty expect": ("non-empty", {**good, "steps": [{**step, "expect": ""}]}),
            "path name": ("start with a letter", {**good, "steps": [{**step, "name": "../x"}]}),
            "number name": ("start with a letter", {**good, "steps": [{**step, "name": "1"}]}),
            "same name": ("repeats a step name", {**good, "steps": [step, step]}),
            "short commit": ("full commit ID", {**good, "steps": [{**step, "commit": "abc123"}]}),
        }
        self.commit(README="x")
        draft = self.root / "draft.yaml"
        for label, (reason, content) in bad.items():
            with self.subTest(label):
                draft.write_text(content if isinstance(content, str) else json.dumps(content))
                text = self.refuse(reason, "rehearse", self.repo, "--manifest", draft, "--trust")
                self.assertNotIn(FAKE_VALUE, text)
                self.assertNotIn("Traceback", text)
        self.assertFalse(self.mark.exists())
        draft.write_text(json.dumps(good))
        self.call("rehearse", self.repo, "--manifest", draft, "--trust")
        self.assertTrue(self.mark.exists())

    def test_wrong_locations_and_steps_explain_what_to_do(self) -> None:
        demo = self.example()
        self.refuse("local folder", "rehearse", "https://example.invalid/demo.git", "--trust")
        self.refuse("not a git repository", "rehearse", self.root, "--trust")
        _, text = self.call("rehearse", demo, "--slot-minutes", 0, "--trust", code=2)
        self.assertIn("--slot-minutes: invalid", text)
        for wanted in ("missing", "0", "4"):
            self.refuse("1 hello, 2 names, 3 count", "checkpoint", demo, wanted, "--trust")


class Example(LiveCode):
    def shell(self, script: str, cwd: Path) -> subprocess.CompletedProcess[str]:
        return subprocess.run(["bash", "-c", script], cwd=cwd, env=self.env, capture_output=True, text=True, timeout=60)

    def test_quick_start_commits_without_a_git_identity(self) -> None:
        config = Path(self.env["GIT_CONFIG_GLOBAL"])
        config.write_text("[user]\nuseConfigOnly = true\n")
        for name in ("EMAIL", "XDG_CONFIG_HOME"):
            self.env.pop(name, None)
        self.env["LIVE_CODE_DIR"] = str(SKILL)
        quick_start = (EXAMPLE / "README.md").read_text().split("```sh\n")[1].split("```")[0]
        done = self.shell("set -e\n" + quick_start, self.root)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(config.read_text(), "[user]\nuseConfigOnly = true\n")
        self.assertEqual(self.call("rehearse", self.root / "hello-demo", "--trust")[0]["status"], "passed")

    def test_sourcing_a_script_runs_nothing(self) -> None:
        demo = self.example()
        self.assertEqual(self.shell("bash scripts/setup.sh", demo).returncode, 0)
        work = demo / "work"
        (work / "names.txt").write_text("Edited\n")
        before = {p.name: p.read_text() for p in work.iterdir()}
        scripts = sorted(str(p.relative_to(demo)) for p in demo.glob("*/*.sh") if p.parent != work)
        self.assertEqual(len(scripts), 5)
        for script in scripts:
            with self.subTest(script):
                done = self.shell(f"source {script}", demo)
                self.assertEqual((done.returncode, done.stdout, done.stderr), (0, "", ""))
                self.assertTrue(work.is_dir())
                self.assertEqual({p.name: p.read_text() for p in work.iterdir()}, before)

    def test_count_records_nothing_without_its_input(self) -> None:
        demo = self.example()
        self.assertEqual(self.shell("bash scripts/setup.sh", demo).returncode, 0)
        names = demo / "work" / "names.txt"
        for label in ("empty", "missing"):
            with self.subTest(label):
                names.write_text("") if label == "empty" else names.unlink()
                done = self.shell("bash steps/3-count.sh", demo)
                self.assertNotEqual(done.returncode, 0)
                self.assertEqual(done.stdout, "")
                self.assertIn("scripts/setup.sh", done.stderr)
                self.assertFalse((demo / "work" / "runs.txt").exists())
        self.shell("bash scripts/setup.sh", demo)
        self.assertEqual(self.shell("bash steps/3-count.sh", demo).stdout, "Run 1: greeted 2 people\n")


if __name__ == "__main__":
    sys.exit(0 if unittest.main(exit=False).result.wasSuccessful() else 1)
