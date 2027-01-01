#!/usr/bin/env python3
"""Read one workflow and event from GitHub.com using gh, without fetching logs.

Run with --repo github.com/OWNER/REPO --workflow FILE.yml --event EVENT
[--limit 1..100] [--branch HEAD_BRANCH] [--details]. Requires Python 3.11+ and gh with
Actions read access and --paginate --slurp. No local writes or API mutations.
Stdout on success is one JSON report. Durations are seconds except runner_minutes.
Exit 0 for a report, 1 for unavailable or incomplete evidence, 2 for usage.
"""

import argparse
from collections import Counter, defaultdict
from datetime import datetime
import json
import math
import re
from statistics import median
import subprocess
import sys
from urllib.parse import urlencode


def options() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Measure completed GitHub Actions runs.")
    parser.add_argument("--repo", required=True, help="github.com/OWNER/REPO")
    parser.add_argument("--workflow", required=True, help="workflow file name or numeric ID")
    parser.add_argument("--event", required=True, help="e.g. pull_request or push")
    parser.add_argument("--branch", help="head branch, normally for push runs")
    parser.add_argument("--details", action="store_true", help="include job intervals for each timed run")
    parser.add_argument("--limit", type=int, default=50, help="1 to 100 completed runs")
    args = parser.parse_args()
    if not re.fullmatch(r"github\.com/[\w-]+/(?!\.{1,2}$)[\w.-]+", args.repo, re.ASCII):
        parser.error("--repo must name github.com/OWNER/REPO")
    if not re.fullmatch(r"[0-9]+|[\w.-]+\.ya?ml", args.workflow, re.ASCII):
        parser.error("--workflow must name a workflow file or numeric ID")
    if not re.fullmatch(r"[a-z][a-z0-9_]*", args.event) or not 1 <= args.limit <= 100:
        parser.error("use a GitHub event name and --limit between 1 and 100")
    if args.branch is not None and not args.branch.strip():
        parser.error("--branch cannot be empty")
    return args


def fetch(path: str, *, pages: bool = False):
    command = ["gh", "api", "--hostname", "github.com", "--method", "GET", path]
    if pages:
        command.extend(["--paginate", "--slurp"])
    result = subprocess.run(command, capture_output=True, timeout=60, check=False)
    if result.returncode:
        raise RuntimeError(f"gh api exited {result.returncode}. Check the workflow, gh login and Actions read access.")
    return json.loads(result.stdout)


def positive(value: int) -> int:
    if type(value) is not int or value < 1:
        raise ValueError("expected a positive integer")
    return value


def jobs(root: str, run: dict) -> list[dict]:
    run_id, attempt = positive(run["id"]), positive(run["run_attempt"])
    data = fetch(f"{root}/runs/{run_id}/attempts/{attempt}/jobs?per_page=100", pages=True)
    if not isinstance(data, list) or not data:
        raise ValueError("missing job pages")
    if not all(isinstance(page["jobs"], list) for page in data):
        raise ValueError("missing jobs")
    items = [job for page in data for job in page["jobs"]]
    if (any(page["total_count"] != len(items) for page in data)
            or len({positive(job["id"]) for job in items}) != len(items)
            or any(job["run_id"] != run_id or job["run_attempt"] != attempt
                   or job["status"] != "completed" or not job["conclusion"]
                   or not isinstance(job["name"], str) or not job["name"] for job in items)):
        raise ValueError(f"incomplete job evidence for {run_id}")
    return items


def instant(value: str) -> datetime:
    dt = datetime.fromisoformat(value)
    if dt.tzinfo is None:
        raise ValueError("timestamp without a timezone")
    return dt


def seconds(start: str, end: str) -> float:
    duration = (instant(end) - instant(start)).total_seconds()
    if duration < 0:
        raise ValueError("negative duration")
    return duration


def distribution(values: list[float]) -> dict | None:
    if not values:
        return None
    ordered = sorted(values)
    return {"n": len(values), "median": round(median(ordered), 2),
            "p90": round(ordered[math.ceil(0.9 * len(ordered)) - 1], 2)}


def summarize(root: str, runs: list[dict], details: bool) -> dict:
    elapsed, runner, excluded = [], [], []
    durations, waits = defaultdict(list), defaultdict(list)
    steps = defaultdict(lambda: defaultdict(float))
    last, skipped = Counter(), Counter()
    tails = defaultdict(dict)
    examples, timelines = [], []
    for run in runs:
        run_id, attempt = positive(run["id"]), positive(run["run_attempt"])
        conclusion = run["conclusion"]
        if run["status"] != "completed" or not isinstance(conclusion, str) or not conclusion:
            raise ValueError("expected completed runs")
        wall = seconds(run["created_at"], run["updated_at"])
        if attempt > 1 or conclusion != "success":
            row = {"run": run_id, "attempt": attempt, "conclusion": conclusion}
            if attempt == 1:
                row["elapsed_s"] = wall
            if conclusion == "failure":
                row["failed_jobs"] = [
                    {"name": job["name"], "steps": [s["name"] for s in job["steps"] if s["conclusion"] == "failure"]}
                    for job in jobs(root, run) if job["conclusion"] == "failure"
                ]
            excluded.append(row)
            continue
        active, intervals = [], []
        for job in jobs(root, run):
            name = job["name"]
            if job["conclusion"] == "skipped":
                skipped[name] += 1
                continue
            duration = seconds(job["started_at"], job["completed_at"])
            durations[name].append(duration)
            waits[name].append(seconds(job["created_at"], job["started_at"]))
            active.append((instant(job["completed_at"]), name, duration))
            if details:
                intervals.append({"job": job["id"], "name": name, "labels": job["labels"],
                                  "start": job["started_at"], "end": job["completed_at"]})
            for step in job["steps"]:
                if step["conclusion"] != "skipped":
                    steps[name][step["name"]] += seconds(step["started_at"], step["completed_at"])
        if not active:
            raise ValueError(f"no executed jobs for successful run {run_id}")
        if details:
            timelines.append({"run": run_id, "head_sha": run["head_sha"], "created": run["created_at"],
                              "elapsed_s": wall, "jobs": intervals})
        elapsed.append(wall)
        runner.append(sum(entry[2] for entry in active) / 60)
        active.sort()
        end, name, duration = active[-1]
        examples.append({"run": run_id, "elapsed_s": wall,
                         "last_jobs": [n for t, n, _ in active if t == end]})
        # Only the unshared tail can disappear if all other finish times stay fixed.
        if len(active) == 1 or end > active[-2][0]:
            last[name] += 1
            margin = (end - active[-2][0]).total_seconds() if len(active) > 1 else duration
            tails[name][run_id] = min(duration, margin)

    samples = {r["id"] for r in runs if r["run_attempt"] == 1 and r["conclusion"] == "success"}
    rows = []
    for name in sorted(durations, key=lambda key: (-last[key], -sum(durations[key]), key)):
        rows.append({"name": name, "duration_s": distribution(durations[name]),
                     "start_delay_s": distribution(waits[name]), "last_alone": last[name],
                     "tail_s": distribution([tails[name].get(i, 0) for i in samples]),
                     "runner_minutes": round(sum(durations[name]) / 60, 2),
                     "top_steps_s": dict(sorted(steps[name].items(), key=lambda item: -item[1])[:3])})
    return {**({"timed_runs": timelines} if details else {}),
            "runs": len(runs), "from": min(r["created_at"] for r in runs),
            "to": max(r["created_at"] for r in runs),
            "outcomes": dict(Counter(r["conclusion"] for r in runs)),
            "excluded_from_timings": excluded, "elapsed_s": distribution(elapsed),
            "runner_minutes": distribution(runner), "skipped_jobs": dict(skipped), "jobs": rows,
            "slowest_runs": sorted(examples, key=lambda x: -x["elapsed_s"])[:3]}


def main() -> int:
    args = options()
    root = f"repos/{args.repo.split('/', 1)[1]}/actions"
    query = dict(event=args.event, status="completed", per_page=str(args.limit))
    if args.branch:
        query["branch"] = args.branch
    try:
        data = fetch(f"{root}/workflows/{args.workflow}/runs?{urlencode(query)}")
        runs = data["workflow_runs"]
        if (not isinstance(runs, list) or not runs or len(runs) != min(positive(data["total_count"]), args.limit)
                or len({r["id"] for r in runs}) != len(runs)
                or any(r["event"] != args.event for r in runs)
                or (args.branch and any(r["head_branch"] != args.branch for r in runs))):
            raise ValueError("invalid run sample")
        report = summarize(root, runs, args.details)
    except (OSError, subprocess.TimeoutExpired, RuntimeError) as exc:
        print(f"ci-audit: {exc}", file=sys.stderr)
        return 1
    except (KeyError, TypeError, ValueError, OverflowError):
        print("ci-audit: incomplete, empty or invalid GitHub metadata. Check the workflow and event.", file=sys.stderr)
        return 1
    print(json.dumps({**vars(args), **report}, allow_nan=False))
    return 0


if __name__ == "__main__":
    sys.exit(main())
