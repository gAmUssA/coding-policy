"""Exercise the public command against an isolated gh process."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "ci_audit.py"
CLI = ["--repo", "github.com/shop/demo", "--workflow", "test.yml", "--event", "push"]
GH = r'''
import json, pathlib, sys
root = pathlib.Path.cwd()
with (root / "calls").open("a") as out:
    out.write(json.dumps(sys.argv[1:]) + "\n")
if sys.argv[1:6] != ["api", "--hostname", "github.com", "--method", "GET"]:
    sys.exit(4)
endpoint = sys.argv[6]
if endpoint.startswith("repos/shop/demo/actions/workflows/test.yml/runs?"):
    name = "runs"
elif endpoint.startswith("repos/shop/demo/actions/runs/") and sys.argv[7:] == ["--paginate", "--slurp"]:
    name = endpoint.split("/")[5]
else:
    sys.exit(5)
file = root / name
if not file.exists():
    print("PRIVATE PROVIDER DIAGNOSTIC", file=sys.stderr)
    sys.exit(6)
print(file.read_text())
'''


def stamp(seconds: int) -> str:
    return f"2026-12-12T00:00:{seconds:02d}Z"


def run(run_id: int, end: int, result: str = "success", attempt: int = 1) -> dict:
    return dict(id=run_id, event="push", head_branch="main", created_at=stamp(0),
                updated_at=stamp(end), run_attempt=attempt, status="completed", conclusion=result)


def job(run_id: int, jid: int, name: str, start: int, end: int, result: str = "success") -> dict:
    step = dict(name="build", started_at=stamp(start), completed_at=stamp(end), conclusion=result)
    return dict(id=jid, name=name, run_id=run_id, run_attempt=1, status="completed",
                conclusion=result, created_at=stamp(0), steps=[step],
                started_at=stamp(start), completed_at=stamp(end))


class Audit(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        gh = self.root / "gh"
        gh.write_text("#!" + sys.executable + "\n" + GH)
        gh.chmod(0o700)
        self.sample([run(1, 40)])
        self.pages(1, [job(1, 1, "Linux", 5, 35)])

    def sample(self, rows):
        (self.root / "runs").write_text(json.dumps(dict(total_count=len(rows), workflow_runs=rows)))

    def pages(self, run_id, rows):
        pages = [dict(total_count=len(rows), jobs=[row]) for row in rows]
        (self.root / str(run_id)).write_text(json.dumps(pages))

    def invoke(self, *extra, rc=0):
        result = subprocess.run([sys.executable, str(SCRIPT), *CLI, *extra], text=True,
                                cwd=self.root, env={**os.environ, "PATH": str(self.root)}, capture_output=True)
        self.assertEqual(rc, result.returncode, result.stderr)
        self.assertNotIn("PRIVATE PROVIDER", result.stderr)
        if rc != 0:
            self.assertEqual(result.stdout, "")
            self.assertTrue(result.stderr)
            self.assertNotIn("Traceback", result.stderr)
            return {}
        return json.loads(result.stdout)

    def test_parallel_overlap_pagination_skips_and_failure_cost(self):
        self.sample([run(1, 40), run(2, 50), run(3, 10, "failure"),
                     run(4, 59, attempt=2), run(5, 9, "cancelled")])
        self.pages(1, [job(1, 1, "Linux", 5, 35), job(1, 2, "Rust", 8, 30),
                       job(1, 3, "Docs", 0, 0, "skipped")])
        self.pages(2, [job(2, 4, "Linux", 1, 37), job(2, 5, "Rust", 10, 45)])
        self.pages(3, [job(3, 6, "Rust", 1, 9, "failure")])
        data = self.invoke("--branch", "main")
        self.assertEqual(data["elapsed_s"], {"n": 2, "median": 45, "p90": 50})
        self.assertEqual(data["runner_minutes"]["median"], 1.02)
        self.assertEqual(data["skipped_jobs"], {"Docs": 1})
        self.assertEqual(data["outcomes"], {"success": 3, "failure": 1, "cancelled": 1})
        self.assertEqual(data["excluded_from_timings"][0]["failed_jobs"], [{"name": "Rust", "steps": ["build"]}])
        self.assertEqual(data["excluded_from_timings"][0]["elapsed_s"], 10)
        self.assertNotIn("elapsed_s", data["excluded_from_timings"][1])
        self.assertEqual(len(data["excluded_from_timings"]), 3)
        self.assertEqual(data["slowest_runs"][0]["run"], 2)
        rows = {j["name"]: j for j in data["jobs"]}
        self.assertEqual(rows["Linux"]["last_alone"], 1)
        self.assertEqual(rows["Linux"]["tail_s"]["median"], 2.5)
        self.assertEqual(rows["Rust"]["tail_s"]["p90"], 8)
        self.assertEqual(rows["Rust"]["top_steps_s"], {"build": 57})
        calls = [json.loads(line) for line in (self.root / "calls").read_text().splitlines()]
        self.assertEqual(len(calls), 4)
        self.assertIn("branch=main", calls[0][5])
        self.assertIn("per_page=50", calls[0][5])
        self.assertIn("/runs/3/attempts/1/jobs?", calls[-1][5])

    def test_tie_has_no_exclusive_tail(self):
        self.pages(1, [job(1, 1, "A", 0, 35), job(1, 2, "B", 12, 35)])
        report = self.invoke()
        self.assertEqual([j["last_alone"] for j in report["jobs"]], [0, 0])
        self.assertEqual(report["slowest_runs"][0]["last_jobs"], ["A", "B"])

    def test_optional_timeline_matches_the_timed_sample(self):
        self.sample([dict(run(1, 40), head_sha="a" * 40), run(2, 50, attempt=2)])
        self.pages(1, [dict(job(1, 3, "build", 5, 35), labels=["ubuntu-latest"])])
        self.assertNotIn("timed_runs", self.invoke())
        self.assertEqual(self.invoke("--details")["timed_runs"], [
            {"run": 1, "created": stamp(0), "head_sha": "a" * 40, "elapsed_s": 40,
             "jobs": [{"job": 3, "name": "build", "labels": ["ubuntu-latest"],
                       "start": stamp(5), "end": stamp(35)}]}])

    def test_single_job_never_saves_its_queue_time(self):
        row = self.invoke()["jobs"][0]
        self.assertEqual(row["tail_s"]["median"], 30)
        self.assertEqual(row["start_delay_s"]["median"], 5)

    def test_no_timed_success_is_explicit(self):
        self.sample([run(1, 40, "cancelled")])
        self.assertIsNone(self.invoke()["elapsed_s"])

    def test_invalid_targets_never_call_gh(self):
        for args in (("--repo", "elsewhere/shop/demo"), ("--repo", "github.com/shop/.."),
                     ("--workflow", "../jobs"), ("--limit", "0"), ("--limit", "101")):
            with self.subTest(args=args):
                self.invoke(*args, rc=2)
        self.assertFalse((self.root / "calls").exists())

    def test_provider_errors_and_invalid_output_never_return_partial_data(self):
        self.sample([run(1, 40), run(2, 35)])
        self.invoke(rc=1)
        for contents in ("not JSON", "[]", '[{"total_count": 1, "jobs": []}]'):
            (self.root / "2").write_text(contents)
            self.invoke(rc=1)

    def test_duplicate_jobs_bad_timing_and_wrong_run_are_rejected(self):
        valid = job(1, 1, "Linux", 0, 20)
        for jobs in ([valid, valid], [job(1, 1, "Rust", 30, 20)], [job(5, 1, "other", 1, 9)],
                     [dict(valid, run_attempt=2)], [dict(valid, status="queued")]):
            with self.subTest(jobs=jobs):
                self.pages(1, jobs)
                self.invoke(rc=1)

    def test_empty_duplicate_and_unrelated_samples_are_rejected(self):
        for rows in ([], [run(1, 5), run(1, 12)], [dict(run(1, 5), event="deployment")]):
            self.sample(rows)
            self.invoke(rc=1)

    def test_branch_mismatch_and_missing_runs_never_mix_samples(self):
        self.invoke("--branch", "dev", rc=1)
        (self.root / "runs").write_text(json.dumps({"total_count": 2, "workflow_runs": [run(1, 40)]}))
        self.invoke(rc=1)

    def test_missing_cli_fails_with_no_report(self):
        (self.root / "gh").unlink()
        self.invoke(rc=1)


if __name__ == "__main__":
    unittest.main()
