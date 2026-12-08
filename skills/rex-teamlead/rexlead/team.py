"""Rex-native team rounds: one session, one tab per worker, one state file.

Contract:
  argv  : `up`, `spawn`, `assign`, `wait`, `candidate`, `check`, `verdict`,
          `package`, `authority`, `diagnose`, `ledger`, `attention`, `resolve`, `stow`, `resume`, `standup`, `retro`, `retros`, `suggest`, `status`, `down`, `board` (see `--help`).
  stdout: one JSON object per command.
  stderr: `{"error":{"code","message"}}` on failure.
  exit  : 0 success; 1 failure; 2 usage error. `check` exits 0 once its runs
          are classified, whatever the verdict: the verdict is data.
  state : `$REX_TEAM_HOME/<task>.json` (default `~/.rex-team`), schema in
          skills/rex-teamlead/state-schema.md. Reports live beside it,
          under `$REX_TEAM_HOME/<task>/`. `check` keeps no command output.
          `board` (rexlead/board.py) reads every record without migrating or
          writing, and takes no `--task`.

Workers are interactive agent TUIs in their own Rex tab. A worker's state is
its own OSC 7501 program status, read from Rex events; delivery is that
status reaching `done` after the dispatch plus the report file carrying the
dispatch's nonce. Nothing parses pane text.
"""

import argparse
import contextlib
import datetime as dt
import fcntl
import functools
import hashlib
import itertools
import json
import math
import os
import re
import secrets
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import NoReturn

from . import board as boardmod
from .rex import FINISHED, READY, Rex, RexError, Timeout

SCHEMA_VERSION = 12
#: Fix rounds after the first developer dispatch before `assign` refuses another.
FIX_ALLOWANCE = 5
READY_TIMEOUT_SEC = 90
#: Agents whose first Enter can be dropped while they still load startup state (copilot's managed policy): `assign` waits for
#: their status to change after the brief and presses Enter again, up to SUBMIT_RETRIES times, SUBMIT_CONFIRM_SEC apart.
SUBMIT_VERIFIED_AGENTS = ("copilot",)
SUBMIT_CONFIRM_SEC = 20
SUBMIT_RETRIES = 3
ASSIGN_SETTLE_SEC = 15  # a fresh worker's startup `working` blip (codex) settles within this
# Below the shell-tool limit of an agent lead (Claude Code's Bash caps at 600 s),
# so a long turn ends as `state: timeout`, never as a killed command.
DEFAULT_WAIT_TIMEOUT_SEC = 300
#: Per-command budget of a `check` run; the lead's shell call needs longer.
DEFAULT_CHECK_TIMEOUT_SEC = 1800
#: How often a refused group kill is retried, and for how long: macOS refuses
#: a group whose only members are zombies until they are reaped.
CHECK_POLL_SEC = 0.05
CHECK_KILL_SETTLE_SEC = 1
CHECK_VERDICTS = ("pass", "fail", "invalid")
#: Seconds one `gh` call may take in `authority` before it answers `authority_failed`.
GH_TIMEOUT_SEC = 60
#: The judge's remedy ladder, in the order a task may descend it.
LADDER = ("continue", "restructure", "stop")
#: The most developer attempts one diagnosis may grant, and the most diagnoses a task takes.
BOUND_CEILING = 5
MAX_DIAGNOSES = 5
#: The round evidence a ledger entry records, by event, with the fields each carries besides `event` and `at`.
LEDGER_EVENTS = {
    "authority": {"repo": str, "viewer_login": str, "owner_login": str, "authorized": bool},
    "check": {"role": str, "candidate": str, "verdict": str},
    "package": {"candidate": str, "package": str},
    "verdict": {"role": str, "candidate": str, "verdict": str, "report": str},
}
#: The fields that name what a ledger fact is about; a fact repeats only when the latest one for its subject differs.
LEDGER_SUBJECTS = {"authority": ("repo",), "check": ("role", "candidate"), "package": ("candidate",), "verdict": ("role", "candidate")}
#: What opens an obligation for the operator: a worker that stopped, an allowance that ran out, a delivery or a ruling that needs a human.
ATTENTION_KINDS = ("blocked", "error", "stall", "fix_exhausted", "delivery_unconfirmed", "stopped")
ATTENTION_ID = re.compile(r"a[0-9]+")
#: A terminal's session id as a marker file name; anything else leaves no marker.
LEAD_MARKER = re.compile(r"[A-Za-z0-9][A-Za-z0-9._-]*")
#: The format of a lead marker file, its single line `schema_version: <n>`; the Stop gate accepts exactly this one.
LEAD_MARKER_VERSION = 1
STOW_ID = re.compile(r"s[0-9]+")
RETRO_ID = re.compile(r"r[0-9]+")
#: Seconds `standup --ask` waits for the idle workers' answers.
ASK_TIMEOUT_SEC = 120
ASK_TIMEOUT_MAX_SEC = 3600
STANDUP_LABELS = ("DONE", "PLAN", "BLOCKED", "REPORT")
STANDUP_QUESTION = """# Standup

Answer this question in a file. Its first line is the task nonce below, and exactly four
lines follow, each starting with its label:

DONE: what you finished since your last report
PLAN: what you will do next
BLOCKED: what stops you, or `none`
REPORT: the path of your latest report, or `none`

Write nothing else and run no other tool than the one that writes the answer file.

Answer file:

    {report}

First line of the file, exactly:

    task-nonce: {nonce}

Finish your turn once the file is written.
"""
#: Seconds after the last retrospective before the next one is due while work exists.
RETRO_INTERVAL_SEC = 86400
#: The format of a retrospective file, its first line `schema_version: <n>`; a reader accepts exactly this one.
RETRO_SCHEMA_VERSION = 1
#: What a retrospective's digest counted when it was written; each is a non-negative integer.
RETRO_COVERS = ("ledger", "diagnoses", "attention", "stows", "workers")
#: The most characters a resolution or a stowed note may carry.
RESOLUTION_MAX = 500
STOW_MAX_BYTES = 20000
JUDGE_ROLE = re.compile(r"judge(-[0-9]+)?")
INVESTIGATOR_ROLE = re.compile(r"spec-investigator(-[0-9]+)?")
REVIEW_VERDICTS = ("approve", "changes-requested")
TEST_VERDICTS = ("pass", "fail")
PACKAGE_SCHEMA_VERSION = 1
TESTER_ROLE = re.compile(r"test(-[0-9]+)?")
#: Advisory read-only roles: the designer judges UI/UX, the architect judges structure, integration, documentation and security.
DESIGNER_ROLE = re.compile(r"design(-[0-9]+)?")
ARCHITECT_ROLE = re.compile(r"architect(-[0-9]+)?")
#: Interactive launch per agent kind: the executable and its model/effort flags.
AGENTS = {
    "claude": lambda model, effort: ["claude"] + (["--model", model] if model else []) + (["--effort", effort] if effort else []),
    "codex": lambda model, effort: ["codex"] + (["-m", model] if model else []) + (["-c", "model_reasoning_effort=" + effort] if effort else []),
    "grok": lambda model, effort: ["grok"] + (["--model", model] if model else []) + (["--reasoning-effort", effort] if effort else []),
    "copilot": lambda model, effort: ["copilot"] + (["--model", model] if model else []) + (["--reasoning-effort", effort] if effort else []),
    "agy": lambda model, effort: ["agy"] + (["--model", model] if model else []) + (["--effort", effort] if effort else []),
    "pi": lambda model, effort: ["pi"] + (["--model", model] if model else []) + (["--thinking", effort] if effort else []),
}
#: Agent kinds that may seat a read-only role (reviewer, tester, judge); pi is developer-only until it has a track record (#93).
READ_ONLY_AGENTS = ("agy", "claude", "codex", "copilot", "grok")
#: The schema_version that first admits an agent kind; the original three are absent.
AGENT_SINCE = {"pi": 10, "copilot": 11, "agy": 12}
#: How long `spawn` waits for a model-required agent's footer to name the model: the footer draws a moment after the first idle status.
MODEL_CONFIRM_SEC = 15
MODEL_CONFIRM_POLL_SEC = 0.5
#: Agent kinds with no default model: `--model <provider>/<id>` names one, and the launched footer must show it.
MODEL_REQUIRED_AGENTS = ("pi",)
#: Per-agent flag that turns off approval prompts; `spawn` adds it unless `--safe` (SKILL.md, spawn row).
ALLOW_ALL_FLAGS = {
    "claude": ["--permission-mode", "bypassPermissions"],
    "codex": ["--dangerously-bypass-approvals-and-sandbox"],
    "grok": ["--always-approve"],
    "agy": ["--dangerously-skip-permissions"],
    "copilot": ["--allow-all-tools", "--allow-all-paths", "--no-ask-user"],  # no tool or path prompts, and no ask_user question that would block the worker
    "pi": ["--approve"],  # pi has no approval prompts; --approve skips its project-local trust dialog
}


def model_ok(agent, model):
    """Whether `model` is a `<provider>/<id>` with a non-empty provider and id, an optional `:<thinking>` suffix aside."""
    head, _, level = model.rpartition(":")
    return bool(re.fullmatch(r"[^/\s]+/\S+", head if head and level in EFFORT_LEVELS[agent] else model))


#: Per-agent environment that turns on allow-all and, for copilot, trusts the worktree so its folder-trust dialog never opens.
ALLOW_ALL_ENV = {"copilot": ["COPILOT_ALLOW_ALL=true"]}
#: API-key and cloud-billing variables `spawn` removes from every worker, whatever its kind: agents run on the
#: operator's subscriptions, never an API key (state-schema.md Worker Environment). No flag keeps one. The names
#: are the provider keys and billing switches the installed claude, codex, grok, agy and pi read.
WORKER_UNSET_ENV = (
    "ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_FOUNDRY_API_KEY", "ANTHROPIC_FOUNDRY_AUTH_TOKEN", "AWS_BEARER_TOKEN_BEDROCK",
    "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY", "CLAUDE_CODE_USE_ANTHROPIC_AWS", "CLAUDE_CODE_USE_GATEWAY",
    "OPENAI_API_KEY", "CODEX_API_KEY", "AZURE_OPENAI_API_KEY", "XAI_API_KEY", "GROK_CODE_XAI_API_KEY",
    "GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_AI_API_KEY", "GOOGLE_GENAI_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI", "OPENROUTER_API_KEY",
    "CURSOR_API_KEY", "GATEWAY_API_KEY", "AI_GATEWAY_API_KEY", "TOGETHER_API_KEY",
    "ANT_LING_API_KEY", "BASETEN_API_KEY", "CEREBRAS_API_KEY", "CLOUDFLARE_API_KEY", "DEEPSEEK_API_KEY", "FIREWORKS_API_KEY", "GOOGLE_CLOUD_API_KEY",
    "GROQ_API_KEY", "KIMI_API_KEY", "LLAMA_API_KEY", "META_API_KEY", "MINIMAX_API_KEY", "MINIMAX_CN_API_KEY", "MISTRAL_API_KEY", "MOONSHOT_API_KEY",
    "NVIDIA_API_KEY", "OPENCODE_API_KEY", "QWEN_TOKEN_PLAN_API_KEY", "QWEN_TOKEN_PLAN_CN_API_KEY", "QWEN_TOKEN_PLAN_INDIVIDUAL_API_KEY",
    "QWEN_TOKEN_PLAN_INDIVIDUAL_CN_API_KEY", "QWEN_TOKEN_PLAN_TEAM_API_KEY", "QWEN_TOKEN_PLAN_TEAM_CN_API_KEY", "XIAOMI_API_KEY",
    "XIAOMI_TOKEN_PLAN_AMS_API_KEY", "XIAOMI_TOKEN_PLAN_CN_API_KEY", "XIAOMI_TOKEN_PLAN_SGP_API_KEY", "ZAI_API_KEY", "ZAI_CODING_CN_API_KEY",
)


def worker_env(task, role):
    """The `env` prefix of every worker's launch: the billing variables removed, then the team markers."""
    return ["env"] + [arg for name in WORKER_UNSET_ENV for arg in ("-u", name)] + ["REX_TEAM_TASK=" + task, "REX_TEAM_ROLE=" + role]


def launch_env(agent, allow_all):
    """The `NAME=value` assignments `spawn` puts before the agent's argv, beyond the team markers."""
    return ALLOW_ALL_ENV.get(agent, []) if allow_all else []


def launch_argv(agent, model, effort, allow_all):
    """The agent's argv: its model and effort flags, then its allow-all flag unless the worker was started safe."""
    return AGENTS[agent](model, effort) + (ALLOW_ALL_FLAGS[agent] if allow_all else [])


#: Each agent's reasoning-effort levels, lowest first: the order a role's floor is measured on.
EFFORT_LEVELS = {
    "claude": ("low", "medium", "high", "xhigh", "max"),
    "codex": ("minimal", "low", "medium", "high", "xhigh"),
    "grok": ("low", "medium", "high"),
    "agy": ("low", "medium", "high", "xhigh", "max"),
    "copilot": ("none", "minimal", "low", "medium", "high", "xhigh", "max"),
    "pi": ("off", "minimal", "low", "medium", "high", "xhigh", "max"),
}
#: A judge rules at this effort or above; no flag lowers it.
JUDGE_EFFORT_FLOOR = "high"
#: An architect runs on a model the lead names, at this effort or above; no flag lowers it.
ARCHITECT_EFFORT_FLOOR = "high"
NAME = re.compile(r"[a-z][a-z0-9-]{0,30}")
DELIVERY = """

## Delivery

Write your complete report to this file:

    {report}

The report's first line must be exactly:

    task-nonce: {nonce}

Finish your turn once the report is written. Do not ask the lead questions:
decide, record the decision in the report, and continue. A genuine block goes
in a `## BLOCKED` section of the report, then stop.
"""


class UsageError(Exception):
    pass


class Busy(Exception):
    """A task's lock is held by another command and the caller chose not to wait for it."""


class TeamError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


def utcnow():
    return dt.datetime.now(dt.timezone.utc)


def budget_left(deadline, now):
    """Seconds of a shared wait budget still unspent: never negative, so a spent budget still allows one status check."""
    return max((deadline - now).total_seconds(), 0.0)


def parse_time(text):
    try:
        return dt.datetime.fromisoformat(text)
    except (TypeError, ValueError):
        return None


class Store:
    """One JSON record per task. Written whole, atomically."""

    def __init__(self, home):
        self.home = Path(home)
        self._held = {}

    def path(self, task):
        return self.home / (task + ".json")

    def _read(self, task):
        """The record on disk, validated against its own version's shape: `(record, version)`."""
        path = self.path(task)
        try:
            record = json.loads(path.read_text())
        except FileNotFoundError:
            raise TeamError("no_task", "no team state for task {} — run `team up --task {}` first".format(task, task)) from None
        except json.JSONDecodeError:
            raise TeamError("state_corrupt", "{} is not JSON — restore it or remove it and run `team up` again".format(path)) from None
        version = record.get("schema_version") if isinstance(record, dict) else None
        if type(version) is not int:
            version = None  # JSON `true` would otherwise compare equal to 1
        if version is not None and version > SCHEMA_VERSION:
            raise TeamError("state_newer", "{} has schema_version {}, newer than this plugin reads ({}) — update coding-policy and retry".format(path, version, SCHEMA_VERSION))
        if version is None or version not in range(1, SCHEMA_VERSION + 1):
            # Version 1 has no predecessor, so any other value is corrupt, not older.
            raise TeamError("state_corrupt", "{} has schema_version {!r}, which no writer produced — restore it, or remove it and run `team up` again".format(path, version))
        problem = invalid(record, version) or (None if record["task"] == task else "it records task {!r}".format(record["task"]))
        if problem:
            raise TeamError("state_corrupt", "{} is malformed: {} — restore it, or remove it and run `team up` again".format(path, problem))
        return record, version

    def load(self, task, wait=True):
        """The record, migrated to the current version under the task's lock; `wait=False` raises Busy rather than block for that lock."""
        record, version = self._read(task)
        if version < SCHEMA_VERSION:
            # The owner migrates under the lock and on a fresh read: another writer may have migrated and
            # added entries since this copy was read, and saving the stale copy would drop them.
            with self.locked(task, wait=wait):
                record, version = self._read(task)
                if version < SCHEMA_VERSION:
                    # Version 2 adds the optional worker `check`, version 3 the optional dispatch `head` and `fix`,
                    # version 4 the `diagnoses` list, and every later version a list or field with a default.
                    record["schema_version"] = SCHEMA_VERSION
                    for worker in record["workers"].values():
                        worker.setdefault("check", None)
                        worker.setdefault("allow_all", False)  # a worker started before version 9 ran with its agent's prompts
                    record.setdefault("diagnoses", [])
                    record.setdefault("ledger", [])
                    record.setdefault("attention", [])
                    record.setdefault("stows", [])
                    record.setdefault("lead_session", None)
                    record.setdefault("retros", [])
                    self.save(record)
        return record

    @contextlib.contextmanager
    def locked(self, task, wait=True):
        """Hold the task's advisory lock: one writer at a time reads, changes and saves the record.

        Reentrant within a thread, so a locked command may call a locked helper: a second `flock`
        on a new file handle in the same process would wait on itself. `wait=False` raises Busy when
        another holder has the lock, so a caller that already holds other locks can never deadlock on it."""
        held = self._held.setdefault(threading.get_ident(), {})
        if held.get(task):
            held[task] += 1
            try:
                yield
            finally:
                held[task] -= 1
            return
        self.home.mkdir(parents=True, exist_ok=True)
        with open(self.home / (task + ".lock"), "a") as handle:
            try:
                fcntl.flock(handle, fcntl.LOCK_EX if wait else fcntl.LOCK_EX | fcntl.LOCK_NB)
            except BlockingIOError:
                raise Busy(task) from None
            held[task] = 1
            try:
                yield
            finally:
                held[task] = 0
                fcntl.flock(handle, fcntl.LOCK_UN)

    def save(self, record):
        self.home.mkdir(parents=True, exist_ok=True)
        path = self.path(record["task"])
        # A temporary file of its own: two saves at once never replace each other's half-written file.
        tmp = path.with_name("{}.{}.tmp".format(path.name, secrets.token_hex(4)))
        try:
            tmp.write_text(json.dumps(record, indent=2) + "\n")
            os.replace(tmp, path)
        finally:
            tmp.unlink(missing_ok=True)

    def reports(self, task):
        directory = self.home / task / "reports"
        directory.mkdir(parents=True, exist_ok=True)
        return directory


RECORD_FIELDS = {"task": str, "repo": str, "base": str, "session": str, "workers": dict}
DIAGNOSIS_FIELDS = {"judge": str, "nonce": str, "remedy": str, "candidate": str, "assessment": str, "report": str, "report_sha256": str, "recorded_at": str}
WORKER_FIELDS = {"agent": str, "window": str, "block": str, "worktree": str, "commit": str, "dispatches": list}
#: What a finished `wait` shows on the worker's tab, by outcome.
OUTCOME_LABELS = {"delivered": "delivered", "undelivered": "no report", "blocked": "blocked", "error": "error"}
DISPATCH_FIELDS = {"nonce": str, "report": str, "sent_at": str}


def utc_stamp(text):
    """Whether `text` is an ISO-8601 date and time at offset +00:00."""
    stamp = parse_time(text)
    return stamp is not None and stamp.utcoffset() == dt.timedelta(0) and "T" in text


def invalid(record, version=SCHEMA_VERSION):
    """The first contract violation in a task record, or None (state-schema.md)."""
    for field, kind in RECORD_FIELDS.items():
        if not isinstance(record.get(field), kind):
            return "field {} is missing or not a {}".format(field, kind.__name__)
    for field, minimum in (("attention", 6), ("stows", 6)):
        if field in record and version < minimum:
            return "field {} predates schema_version {}".format(field, minimum)
        if version >= minimum and field not in record:
            return "field {} is missing".format(field)
    for field in ("attention", "stows"):
        if not isinstance(record.get(field, []), list):
            return "field {} is not a list".format(field)
    seen = set()
    for entry in record.get("attention", []):
        if (not isinstance(entry, dict) or set(entry) != {"id", "kind", "role", "detail", "opened_at", "resolved_at", "resolution"}
                or not isinstance(entry["id"], str) or not ATTENTION_ID.fullmatch(entry["id"]) or entry["id"] in seen
                or entry["kind"] not in ATTENTION_KINDS or not isinstance(entry["role"], str) or not isinstance(entry["detail"], str)
                or not isinstance(entry["opened_at"], str) or not utc_stamp(entry["opened_at"])
                or (entry["resolved_at"] is None) != (entry["resolution"] is None)
                or (entry["resolved_at"] is not None and not (isinstance(entry["resolved_at"], str) and utc_stamp(entry["resolved_at"]) and isinstance(entry["resolution"], str)
                                                              and entry["resolution"].strip() and len(entry["resolution"]) <= RESOLUTION_MAX))):
            return "an attention entry is not {id, kind, role, detail, opened_at, resolved_at, resolution} in the documented shape"
        seen.add(entry["id"])
    seen = set()
    for entry in record.get("stows", []):
        if (not isinstance(entry, dict) or set(entry) != {"id", "path", "sha256", "at"} or not isinstance(entry["id"], str) or not STOW_ID.fullmatch(entry["id"])
                or entry["id"] in seen or not isinstance(entry["path"], str) or not isinstance(entry["sha256"], str)
                or not isinstance(entry["at"], str) or not utc_stamp(entry["at"])):
            return "a stow is not {id, path, sha256, at} in the documented shape"
        seen.add(entry["id"])
    if "retros" in record and version < 8:
        return "field retros predates schema_version 8"
    if version >= 8 and "retros" not in record:
        return "field retros is missing"
    retros = record.get("retros", [])
    if not isinstance(retros, list):
        return "field retros is not a list"
    seen_retros = set()
    for entry in retros:
        if (not isinstance(entry, dict) or set(entry) != {"id", "path", "sha256", "at", "covers"} or not isinstance(entry["id"], str)
                or not RETRO_ID.fullmatch(entry["id"]) or entry["id"] in seen_retros or not isinstance(entry["path"], str)
                or not isinstance(entry["sha256"], str) or not isinstance(entry["at"], str) or not utc_stamp(entry["at"])
                or not isinstance(entry["covers"], dict) or set(entry["covers"]) != set(RETRO_COVERS)
                or any(type(v) is not int or v < 0 for v in entry["covers"].values())):
            return "a retrospective is not {id, path, sha256, at, covers} in the documented shape"
        seen_retros.add(entry["id"])
    if "lead_session" in record and version < 7:
        return "field lead_session predates schema_version 7"
    if version >= 7:
        if "lead_session" not in record:
            return "field lead_session is missing"
        if record["lead_session"] is not None and not (isinstance(record["lead_session"], str) and record["lead_session"]):
            return "field lead_session is neither null nor a non-empty string"
    if "ledger" in record and version < 5:
        return "field ledger predates schema_version 5"
    if version >= 5 and "ledger" not in record:
        return "field ledger is missing"
    ledger = record.get("ledger", [])
    if not isinstance(ledger, list):
        return "field ledger is not a list"
    for entry in ledger:
        kind = entry.get("event") if isinstance(entry, dict) else None
        shape = LEDGER_EVENTS.get(kind) if isinstance(kind, str) else None
        if (shape is None or set(entry) != {"event", "at"} | set(shape) or not isinstance(entry["at"], str) or not utc_stamp(entry["at"])
                or any(type(entry[name]) is not kind for name, kind in shape.items())):
            return "a ledger entry is not {event, at, and exactly the fields its event names}"
    if "diagnoses" in record and version < 4:
        return "field diagnoses predates schema_version 4"
    if version >= 4 and "diagnoses" not in record:
        return "field diagnoses is missing"
    diagnoses = record.get("diagnoses", [])
    if not isinstance(diagnoses, list):
        return "field diagnoses is not a list"
    for entry in diagnoses:
        if (not isinstance(entry, dict) or any(not isinstance(entry.get(f), k) for f, k in DIAGNOSIS_FIELDS.items())
                or entry["remedy"] not in LADDER or not utc_stamp(entry["recorded_at"])
                or ("bound" in entry) == (entry["remedy"] == "stop")
                or ("bound" in entry and (type(entry["bound"]) is not int or not 1 <= entry["bound"] <= BOUND_CEILING))):
            return "a diagnosis is not {judge, nonce, remedy, candidate, assessment, report, report_sha256, recorded_at, bound for a non-stop remedy only}"
    if len(diagnoses) > MAX_DIAGNOSES:
        return "more than {} diagnoses".format(MAX_DIAGNOSES)
    if len({entry["nonce"] for entry in diagnoses if isinstance(entry, dict) and isinstance(entry.get("nonce"), str)}) != len(diagnoses):
        return "two diagnoses share a nonce"
    for position, entry in enumerate(diagnoses):
        if position and diagnoses[position - 1]["remedy"] == "stop":
            return "a diagnosis follows a `stop` remedy"
        if position and LADDER.index(entry["remedy"]) < LADDER.index(diagnoses[position - 1]["remedy"]):
            return "the diagnoses run the remedy ladder backwards"
        if position > 1 and entry["remedy"] == diagnoses[position - 1]["remedy"] == diagnoses[position - 2]["remedy"]:
            return "a rung is repeated more than once"
    for role, worker in record["workers"].items():
        if not isinstance(worker, dict):
            return "worker {} is not an object".format(role)
        for field, kind in WORKER_FIELDS.items():
            if not isinstance(worker.get(field), kind):
                return "worker {} field {} is missing or not a {}".format(role, field, kind.__name__)
        for field in ("branch", "model", "effort"):
            if worker.get(field) is not None and not isinstance(worker[field], str):
                return "worker {} field {} is not a string or null".format(role, field)
        kind = worker.get("agent")
        since = AGENT_SINCE.get(kind) if isinstance(kind, str) else None
        if since and version < since:
            return "worker {} agent {} predates schema_version {}".format(role, kind, since)
        if worker.get("agent") == "pi" and (not isinstance(worker.get("model"), str) or not model_ok("pi", worker["model"]) or not isinstance(worker.get("branch"), str)):
            return "worker {} is a pi worker without a <provider>/<id> model or a writer branch".format(role)
        if "allow_all" in worker and version < 9:
            return "worker {} field allow_all predates schema_version 9".format(role)
        if version >= 9 and type(worker.get("allow_all")) is not bool:
            return "worker {} field allow_all is missing or not a boolean".format(role)
        for dispatch in worker["dispatches"]:
            if not isinstance(dispatch, dict) or any(not isinstance(dispatch.get(f), k) for f, k in DISPATCH_FIELDS.items()):
                return "worker {} has a dispatch without nonce, report and sent_at".format(role)
            if not utc_stamp(dispatch["sent_at"]):
                return "worker {} has a dispatch whose sent_at is not an ISO-8601 UTC timestamp".format(role)
            if ("head" in dispatch or "fix" in dispatch) and version < 3:
                return "worker {} has a dispatch whose head or fix predates schema_version 3".format(role)
            if "fix" in dispatch and dispatch["fix"] is not True:
                return "worker {} has a dispatch whose fix is not true".format(role)
            if "head" in dispatch and not isinstance(dispatch["head"], str):
                return "worker {} has a dispatch whose head is not a string".format(role)
        check = worker.get("check")
        if "check" in worker and version < 2:
            return "worker {} field check predates schema_version 2".format(role)
        if check is not None and (not isinstance(check, dict) or not isinstance(check.get("candidate"), str)
                                  or check.get("verdict") not in CHECK_VERDICTS or not isinstance(check.get("checked_at"), str)
                                  or not utc_stamp(check["checked_at"])):
            return "worker {} field check is not {{candidate, verdict, checked_at}} with a UTC checked_at".format(role)
    return None


def classify_stall(worktree, head):
    """What a worker that stopped without a report left in its checkout (state-schema.md Stalls).

    `partial_work` (mid-operation, staged, modified or untracked files) outranks `committed`
    (commits past `head`), which outranks `no_work`; without `head` nothing is established."""
    if head is None:
        return {"kind": "unknown_base", "ahead": None, "dirty": []}
    try:
        return _classify_stall(Path(worktree), head)
    except TeamError as exc:
        # A checkout git cannot compare reaches no verdict, so it establishes nothing.
        return {"kind": "unknown_base", "ahead": None, "dirty": [], "reason": exc.message}


def _classify_stall(root, head):
    # Raw bytes: the porcelain's first column is a space for an unstaged change.
    dirty = git_bytes(root, "status", "--porcelain", "--untracked-files=all").decode(errors="replace").splitlines()
    markers = ("MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "rebase-merge", "rebase-apply")
    paths = git(root, "rev-parse", *[arg for name in markers for arg in ("--git-path", name)]).splitlines()
    ongoing = [name for name, path in zip(markers, paths) if (root / path).exists()]
    if dirty or ongoing:
        # Established by the checkout alone: history that git cannot compare must not discard it.
        try:
            ahead = int(git(root, "rev-list", "--count", head + "..HEAD"))
        except TeamError:
            ahead = None
        return {"kind": "partial_work", "ahead": ahead, "dirty": dirty[:5] + ongoing}
    ahead = int(git(root, "rev-list", "--count", head + "..HEAD"))
    # A branch the worker moved off the dispatch's head (reset, rebase) is changed work, whatever `ahead` says.
    ancestry = subprocess.run(["git", "-C", str(root), "merge-base", "--is-ancestor", head, "HEAD"], capture_output=True, check=False).returncode
    if ancestry not in (0, 1):
        raise TeamError("git_failed", "`git merge-base` failed in {} (exit {}) — check the worktree and its object store".format(root, ancestry))
    descends = ancestry == 0
    kind = "committed" if ahead and descends else "diverged" if not descends else "no_work"
    return {"kind": kind, "ahead": ahead, "dirty": []}


def worktree_entry(listing, path):
    """`path`'s block in `git worktree list --porcelain` output, or None.
    Git reports resolved paths (`/private/var/…` for `/var/…`), so compare resolved."""
    target = Path(path).resolve()
    return next((block for block in listing.split("\n\n")
                 if block.startswith("worktree ") and Path(block.split("\n", 1)[0][len("worktree "):]).resolve() == target), None)


def detached_at(repo, path, commit):
    """Whether live git lists `path` as a detached checkout at `commit`.
    Whole porcelain lines are compared: a branch named `detached-fix` is a branch."""
    entry = worktree_entry(git(repo, "worktree", "list", "--porcelain"), path)
    lines = entry.splitlines() if entry else []
    return "detached" in lines and "HEAD {}".format(commit) in lines


def signal_name(number):
    """The signal's name, or its number when the platform defines no name.

    Linux real-time signals (SIGRTMIN..SIGRTMAX) have no `signal.Signals`
    member, and a ValueError here would lose runs already classified.
    """
    try:
        return signal.Signals(number).name
    except ValueError:
        return str(number)


def kill_group(pgid):
    """SIGKILL whatever is left in process group `pgid`. Returns False when
    the kill is still refused after CHECK_KILL_SETTLE_SEC: a member this user
    cannot signal may be alive."""
    deadline = time.monotonic() + CHECK_KILL_SETTLE_SEC
    while True:
        try:
            os.killpg(pgid, signal.SIGKILL)
            return True
        except ProcessLookupError:
            return True  # the group is empty
        except PermissionError:
            # macOS also refuses a group whose only members are zombies, until
            # they are reaped; a refusal that outlasts the deadline is reported.
            if time.monotonic() >= deadline:
                return False
            time.sleep(CHECK_POLL_SEC)


def run_check(command, cwd, timeout):
    """Run one check command with `bash -c` in `cwd` in its own session: no
    stdin, its output discarded, its whole process group killed at `timeout`
    seconds, once its leader exits, or when the wait is interrupted. The CLI
    turns SIGTERM and SIGHUP into interrupts while checking. SIGKILL cannot
    trigger cleanup; a process that left the group with `setsid` is not killed.
    A refused kill makes the run `invalid`. The caller checks the worktree."""
    started = time.monotonic()

    def ran(code, verdict, reason):
        return {"command": command, "exit": code, "verdict": verdict, "reason": reason,
                "seconds": round(time.monotonic() - started, 2)}

    try:
        proc = subprocess.Popen(["bash", "-c", command], cwd=str(cwd), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                stderr=subprocess.DEVNULL, start_new_session=True)
    except OSError as exc:
        return ran(None, "invalid", "bash could not start: {}".format(exc.strerror or exc))
    reasons = []
    try:
        code = proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        kill_group(proc.pid)
        try:
            proc.wait(timeout=CHECK_KILL_SETTLE_SEC)
        except subprocess.TimeoutExpired:
            return ran(None, "invalid", "timed out after {}s and could not be killed; its process group {} may still be running".format(timeout, proc.pid))
        code, reasons = None, ["timed out after {}s and was killed".format(timeout)]
    finally:
        # The group remains ours while any member lives, even after its leader exits.
        if not kill_group(proc.pid):
            reasons.append("the kill of its process group {} was refused, so a process it left running may still be alive".format(proc.pid))
    if code is not None and code < 0:
        reasons.append("killed by signal {}".format(signal_name(-code)))
    if reasons:
        return ran(code if code is not None and code >= 0 else None, "invalid", "; ".join(reasons))
    # Any non-zero exit is a failure, 126 and 127 included: the command
    # launched, so `bash` started and the command's own status stands.
    return ran(code, "pass" if code == 0 else "fail", "exit {}".format(code))


#: Forced on every content read: `core.fileMode=false` would make `git add -A`
#: keep the candidate's mode and hide an executable-bit change.
CONTENT_CONFIG = ("core.fileMode=true",)
SPARSE = "sparse checkout: the check cannot see the candidate's full tree"


def sparse_checkout(root):
    """Whether the checkout at `root` is sparse, by its own `core.sparseCheckout`."""
    done = subprocess.run(["git", "-C", str(root), "config", "--type=bool", "--get", "core.sparseCheckout"],
                          capture_output=True, text=True, check=False)
    if done.returncode not in (0, 1):  # 1: the setting is unset
        raise TeamError("git_failed", "`git config core.sparseCheckout` failed in {} — check repository permissions and the core.sparseCheckout boolean setting, then retry".format(root))
    return done.stdout.strip() == "true"


def gitlinks(root):
    """Paths of the submodules in `root`'s HEAD tree, never read from the index."""
    return [entry.split("\t", 1)[1] for entry in filter(None, git(root, "ls-tree", "-r", "-z", "HEAD").split("\0"))
            if entry.startswith("160000 ")]


def content_diff(root):
    """`root`'s working tree against its own HEAD, by content, one line each:
    HEAD is read into a temporary index in the checkout's own git directory,
    which git never lists as worktree content, and the working tree staged
    into it, so every tracked and untracked, non-ignored file is hashed
    through the repository's filters. An untracked nested repository is
    reported by path and kept out of the staging. The real index and its
    cached stat data and flags are never read or written."""
    config = [arg for setting in CONTENT_CONFIG for arg in ("-c", setting)]
    tmp = tempfile.mkdtemp(prefix="rex-team-index-", dir=git(root, "rev-parse", "--absolute-git-dir"))
    try:
        env = dict(os.environ, GIT_INDEX_FILE=str(Path(tmp) / "index"))

        def run(*args):
            done = subprocess.run(["git", "-C", str(root)] + config + list(args), capture_output=True, text=True, check=False, env=env)
            if done.returncode != 0:
                raise TeamError("git_failed", "`git {}` failed in {} — check repository permissions and clean-filter configuration, then retry".format(" ".join(args[:2]), root))
            return done.stdout

        run("read-tree", "HEAD")
        # `ls-files --others` lists a nested repository as `<path>/`, never its files.
        nested = [path for path in run("ls-files", "--others", "--exclude-standard", "-z").split("\0") if path.endswith("/")]
        run("add", "-A", "--", ".", *[":(exclude,literal)" + path for path in nested])
        fields = run("diff", "--cached", "--name-status", "--no-renames", "--ignore-submodules=none", "-z", "HEAD").split("\0")
    finally:
        shutil.rmtree(tmp)
    return ["{} {}".format(status, path) for status, path in zip(fields[0::2], fields[1::2])] + \
        ["A {} (nested repository)".format(path) for path in nested]


def changes(worktree):
    """Every difference between `worktree` and its candidate, one line each;
    empty when clean. Ignored paths are exempt. A sparse checkout is reported:
    its omitted paths cannot be compared."""
    if sparse_checkout(worktree):
        return SPARSE
    return "\n".join(content_diff(worktree))


def unsupported(worktree):
    """Why `check` cannot vouch for this checkout, or None: a sparse checkout,
    or a candidate holding submodules."""
    if sparse_checkout(worktree):
        return SPARSE
    paths = gitlinks(worktree)
    if paths:
        return "the candidate has submodules at {}: the check does not support submodules".format(", ".join(paths))
    return None


def worktree_change(worktree, candidate):
    """Why `worktree` is no longer a clean checkout of `candidate`, or None."""
    try:
        head = git(worktree, "rev-parse", "HEAD")
        dirty = changes(worktree)
    except TeamError as exc:
        return "the worktree is unreadable after the run: " + exc.message
    if head != candidate:
        return "the run moved HEAD to {}".format(head)
    if dirty:
        return "the run left uncommitted or untracked changes: {}".format("; ".join(dirty.splitlines()[:3]))
    return None


def check_name(value, what):
    if not NAME.fullmatch(value):
        raise UsageError("{} must match [a-z][a-z0-9-]{{0,30}}".format(what))


GITHUB_REMOTE = re.compile(r"(?:https://(?:[^/@\s]+@)?github\.com/|git@github\.com:|ssh://(?:[^/@\s]+@)?github\.com(?::[0-9]+)?/)([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+?)(?:\.git)?/?")


#: A GitHub login as the API reports it: non-empty, no whitespace or path characters (bots end in `[bot]`).
LOGIN = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.\[\]-]*")


def github_slug(url):
    """`owner/repo` of a github.com remote URL, or None for any other host or shape."""
    match = GITHUB_REMOTE.fullmatch(url.strip())
    return match.group(1) if match else None


def git_bytes(repo, *args):
    """Raw git stdout: a diff may hold text in any encoding, which `git` would refuse to decode."""
    done = subprocess.run(["git", "-C", str(repo)] + list(args), capture_output=True, check=False)
    if done.returncode != 0:
        raise TeamError("git_failed", "`git {}` failed in {} — check the repository path, permissions and Git configuration, then retry".format(" ".join(args[:2]), repo))
    return done.stdout.rstrip(b"\n")


def git(repo, *args):
    done = subprocess.run(["git", "-C", str(repo)] + list(args), capture_output=True, text=True, check=False)
    if done.returncode != 0:
        raise TeamError("git_failed", "`git {}` failed in {} — check the repository path, permissions and Git configuration, then retry".format(" ".join(args[:2]), repo))
    return done.stdout.strip()


def serialized(method):
    """Run a `Team` method that reads, changes and saves the task record under the task's lock; `task` is its first argument."""
    @functools.wraps(method)
    def wrapper(self, task, *args, **kwargs):
        with self.store.locked(task):
            return method(self, task, *args, **kwargs)
    return wrapper


class Team:
    def __init__(self, rex, store, worktrees, now=utcnow, nonce=lambda: secrets.token_hex(8), gh_bin="gh", lead_session=None, warn=None, which=shutil.which):
        self.which = which
        self.warn = warn or (lambda message: print(message, file=sys.stderr))
        self.gh_bin = gh_bin
        self.lead_session = lead_session or None
        self.rex = rex
        self.store = store
        self.worktrees = Path(worktrees)
        self.now = now
        self.nonce = nonce

    def _marker_path(self):
        """Where this terminal's lead marker lives, or None outside Rex or for a session id that is not a safe file name."""
        bare = self.lead_session[len("session:"):] if self.lead_session and self.lead_session.startswith("session:") else self.lead_session
        return self.store.home / "leads" / bare if bare and LEAD_MARKER.fullmatch(bare) else None

    def _mark_lead(self):
        """Leave the versioned marker the Stop gate's failure paths read: this terminal ran `up` as a lead.

        Best effort: a marker that cannot be written costs the gate its failure-path hold, never the round."""
        path = self._marker_path()
        if path is None:
            return
        try:
            with self.store.locked("lead-" + path.name):
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("schema_version: {}\n".format(LEAD_MARKER_VERSION))
        except OSError as exc:
            self.warn("team: could not write the lead marker {} ({}) — the Stop gate will not hold this terminal if it fails".format(path, type(exc).__name__))

    def _other_round_holds_the_marker(self, other):
        """Whether another task's record, read under its lock, keeps this terminal's marker; a record it cannot trust keeps it, with a warning."""
        try:
            record = json.loads(other.read_text())
        except (OSError, ValueError):
            self.warn("team: keeping the lead marker: {} cannot be read — check its permissions, or restore or remove it, then run `team down` again".format(other.name))
            return True  # a record it cannot read might still be this terminal's round
        version = record.get("schema_version") if isinstance(record, dict) else None
        if type(version) is not int or not 1 <= version <= SCHEMA_VERSION:
            if type(version) is int and version > SCHEMA_VERSION:
                self.warn("team: keeping the lead marker: {} is of schema_version {}, newer than this plugin reads ({}) — update coding-policy, then run `team down` again".format(other.name, version, SCHEMA_VERSION))
            else:
                self.warn("team: keeping the lead marker: {} has an invalid schema_version ({!r}) — restore it from a backup, or remove it only if its round is over, then run `team down` again".format(other.name, version))
            return True  # a version this plugin does not read might be this terminal's round
        problem = invalid(record, version) or (None if record["task"] == other.stem else "it records task {!r}".format(record["task"]))
        if problem:
            self.warn("team: keeping the lead marker: {} is malformed ({}) — restore it from a backup or remove it if its round is over, then run `team down` again".format(other.name, problem))
            return True
        if version < SCHEMA_VERSION:
            # The owner migrates a record it reads (stateful-artifacts), under the lock the caller holds.
            try:
                record = self.store.load(other.stem)
            except TeamError as exc:
                self.warn("team: keeping the lead marker: {} could not be migrated ({}) — restore it from a backup, or remove it if its round is over, then run `team down` again".format(other.name, exc.message))
                return True
        if record["lead_session"] != self.lead_session or not record["workers"]:
            return False  # a record migrated from before leads existed carries no lead_session
        try:
            live = self.rex.live_blocks(record["session"])
        except RexError as exc:
            self.warn("team: keeping the lead marker: Rex could not confirm the workers of {} ({}) — check the server with `rex whoami`, then run `team down` again".format(other.stem, exc.message))
            return True
        return any(worker["block"] in live for worker in record["workers"].values())  # a worker of another round this terminal leads is confirmed live

    def _release_lead(self, task):
        """Remove this terminal's marker once no other round it leads still has workers."""
        path = self._marker_path()
        if path is None:
            return
        try:
            # The marker lock covers the scan and the unlink, so a `spawn` of another task that saves its
            # worker meanwhile either is seen here or writes the marker again after this unlink.
            with self.store.locked("lead-" + path.name):
                for other in sorted(self.store.home.glob("*.json")):
                    if other.stem == task:
                        continue
                    # The other task's lock is tried before its record is read and held through the read, the
                    # validation and any migration. This `down` already holds its own task lock and the marker
                    # lock, so that lock is never waited for: two concurrent `down` calls could deadlock on it.
                    try:
                        with self.store.locked(other.stem, wait=False):
                            keep = self._other_round_holds_the_marker(other)
                    except Busy:
                        self.warn("team: keeping the lead marker: {} is held by another command and was not read — run `team down` again once that command finishes".format(other.name))
                        return
                    if keep:
                        return
                path.unlink(missing_ok=True)
        except OSError as exc:
            self.warn("team: could not remove the lead marker {} ({})".format(path, type(exc).__name__))

    @serialized
    def up(self, task, repo):
        repo = Path(repo).resolve()
        git(repo, "rev-parse", "--git-dir")
        try:
            record = self.store.load(task)
        except TeamError as exc:
            if exc.code != "no_task":
                raise
            record = None
        if record and record["repo"] != str(repo):
            raise TeamError("repo_mismatch", "task {} belongs to {} — use another task id for {}".format(task, record["repo"], repo))
        if record and any(s.get("session_id") == record["session"] for s in self.rex.sessions()):
            if self.lead_session and record["lead_session"] != self.lead_session:
                # A replaced lead binds the round to its own terminal; the Stop gate reads this.
                record["lead_session"] = self.lead_session
                self.store.save(record)
            self._mark_lead()
            return {"task": task, "session": record["session"], "base": record["base"], "reused": True, "workers": sorted(record["workers"]), **self._kept(record)}
        session, window, _ = self.rex.new_session("team-" + task, str(repo))
        shell_tab = "shell · " + repo.name
        try:
            self.rex.set_window_label(session, window, shell_tab)
            tab = {"tab_label": shell_tab}
        except RexError as exc:
            tab = {"tab_label": None, "tab_label_error": exc.message}
        if record:
            # The session died (a Rex restart): keep the base and the workers,
            # whose tabs are gone; `down` forgets them and `spawn` reuses their worktrees.
            record["session"] = session
            if self.lead_session:
                record["lead_session"] = self.lead_session
        else:
            record = {"schema_version": SCHEMA_VERSION, "task": task, "repo": str(repo), "base": git(repo, "rev-parse", "HEAD"),
                      "session": session, "workers": {}, "diagnoses": [], "ledger": [], "attention": [], "stows": [], "lead_session": self.lead_session, "retros": []}
        self.store.save(record)
        self._mark_lead()
        return {"task": task, "session": session, "base": record["base"], "reused": False, "workers": sorted(record["workers"]), **self._kept(record), **tab}

    def spawn(self, task, role, agent, model=None, effort=None, ref=None, read_only=False, timeout=READY_TIMEOUT_SEC, safe=False):
        check_name(role, "role")
        if agent not in AGENTS:
            raise UsageError("agent must be one of " + ", ".join(sorted(AGENTS)))
        if agent in MODEL_REQUIRED_AGENTS and not (model and model_ok(agent, model)):
            raise UsageError("{} has no default model: pass `--model` as `<provider>/<id>`".format(agent))
        if read_only and agent not in READ_ONLY_AGENTS:
            raise UsageError("{} seats a developer only: spawn a read-only role with one of {}".format(agent, ", ".join(READ_ONLY_AGENTS)))
        if JUDGE_ROLE.fullmatch(role):
            levels = EFFORT_LEVELS[agent]
            if effort not in levels or levels.index(effort) < levels.index(JUDGE_EFFORT_FLOOR):
                raise UsageError("a judge runs at effort {} or above on {}: pass `--effort` as one of {}".format(JUDGE_EFFORT_FLOOR, agent, ", ".join(levels[levels.index(JUDGE_EFFORT_FLOOR):])))
        if DESIGNER_ROLE.fullmatch(role) or ARCHITECT_ROLE.fullmatch(role):
            if not read_only:
                raise UsageError("{} advises and edits nothing: spawn it with `--read-only` and `--ref <sha>`".format(role))
        if ARCHITECT_ROLE.fullmatch(role):
            levels = EFFORT_LEVELS[agent]
            if not model:
                raise UsageError("an architect runs on a model you name: pass `--model` (`references/advisory-roles.md` Tier names the pick)")
            if effort not in levels or levels.index(effort) < levels.index(ARCHITECT_EFFORT_FLOOR):
                raise UsageError("an architect runs at effort {} or above on {}: pass `--effort` as one of {}".format(ARCHITECT_EFFORT_FLOOR, agent, ", ".join(levels[levels.index(ARCHITECT_EFFORT_FLOOR):])))
        record = self.store.load(task)
        held = record["workers"].get(role)
        if held is not None:
            if (DESIGNER_ROLE.fullmatch(role) or ARCHITECT_ROLE.fullmatch(role)) and held.get("branch"):
                # A schema-12 record may hold a writer under an adviser's name; an adviser never reuses one.
                family = role.split("-")[0]
                fresh = next("{}-{}".format(family, n) for n in itertools.count(2) if "{}-{}".format(family, n) not in record["workers"])
                raise TeamError("role_taken", "{} holds a writer worktree on branch {}, not a read-only adviser — `team down --task {} --role {}` closes it (its worktree stays), then spawn the adviser as `{}`".format(role, held["branch"], task, role, fresh))
            if held["agent"] == agent and held["block"] in self.rex.live_blocks(record["session"]):
                # Repeating a spawn reconnects to the worker it started, at the tier it started with.
                for flag, asked, had in (("--model", model, held.get("model")), ("--effort", effort, held.get("effort"))):
                    if asked is not None and asked != had:
                        raise TeamError("tier_mismatch", "{} was started with {} {}, not {} — `team down --task {} --role {}`, then spawn again".format(role, flag, had or "its default", asked, task, role))
                if safe and held["allow_all"]:
                    raise TeamError("tier_mismatch", "{} was started in allow-all mode — `team down --task {} --role {}`, then spawn again with `--safe`".format(role, task, role))
                if JUDGE_ROLE.fullmatch(role) and (held.get("effort") not in EFFORT_LEVELS[agent] or EFFORT_LEVELS[agent].index(held["effort"]) < EFFORT_LEVELS[agent].index(JUDGE_EFFORT_FLOOR)):
                    raise TeamError("tier_mismatch", "{} was started below the judge effort floor — `team down --task {} --role {}`, then spawn again with `--effort`".format(role, task, role))
                self._mark_lead()
                return {"task": task, "role": role, "block": held["block"], "worktree": held["worktree"], "branch": held.get("branch"),
                        "commit": held["commit"], "state": (self.rex.status(record["session"], held["block"]) or {}).get("state"), "reused": True,
                        "launch": launch_argv(agent, held.get("model"), held.get("effort"), held["allow_all"])}
            raise TeamError("role_taken", "task {} has a {} {} worker whose tab is gone or differs — `team down --task {} --role {}`, then spawn again".format(task, held["agent"], role, task, role))
        writers = {w["agent"] for w in record["workers"].values() if w.get("branch")}
        if read_only and agent in writers:
            raise TeamError("not_independent", "the developer is a {} agent; spawn the reviewer with a different `--agent` ({})".format(agent, ", ".join(sorted(set(READ_ONLY_AGENTS) - writers))))
        repo = Path(record["repo"])
        path = self.worktrees / repo.name / "{}-{}".format(task, role)
        commit = git(repo, "rev-parse", ref or record["base"])
        branch = None if read_only else "team/{}-{}".format(task, role)
        created = self._provision(repo, path, branch, commit)  # (worktree, branch) this call created
        if branch and not created[1]:  # the branch pre-dates this call: kept work, whether or not its worktree survived
            try:
                commit = self._align_kept(path, commit, ref is not None)
            except TeamError as exc:
                try:
                    self._unprovision(repo, path, branch, created[0], False)  # only a worktree this call re-added
                except TeamError as undo:
                    raise TeamError(exc.code, "{} (cleanup also failed: {})".format(exc.message, undo.message)) from None
                raise
        label = "{}-{}".format(task, role)
        # REX_TEAM_TASK/REX_TEAM_ROLE mark a Rex team worker (rules/agent-team-operation.md); the login shell Rex
        # starts the worker in exports the operator's keys, so the argv itself removes them.
        argv = worker_env(task, role) + launch_env(agent, not safe) + launch_argv(agent, model, effort, not safe)
        try:
            window, block = self.rex.launch(record["session"], label, str(path), argv)
        except RexError as exc:
            try:
                self._unprovision(repo, path, branch, *created)
            except TeamError as undo:
                # Keep the launch failure as the cause; name what is left behind.
                raise RexError("{} (cleanup also failed: {})".format(exc.message, undo.message)) from None
            raise
        worker = {"agent": agent, "model": model, "effort": effort, "allow_all": not safe, "window": window, "block": block, "worktree": str(path),
                  "branch": branch, "commit": commit, "dispatches": [], "check": None}
        with self.store.locked(task):
            record = self.store.load(task)
            if role in record["workers"]:
                # Another spawn of this role finished first: its worker is the recorded one, so this launch is the orphan.
                raise TeamError("role_taken", "task {} gained a {} worker while this one started — `team down --task {} --role {}` closes the recorded one; close the tab {}-{} this spawn opened by hand".format(task, role, task, role, task, role))
            record["workers"][role] = worker
            self.store.save(record)
        # A terminal that spawns is leading a round, whether or not an earlier `down` released its marker.
        self._mark_lead()
        tab = self._label(record, role)
        try:
            ready = self.rex.wait_status(record["session"], block, lambda r: bool(r) and r.get("state") in READY + ("error",), timeout)
        except Timeout:
            raise TeamError("not_ready", "{} in tab {} reported no ready prompt within {}s — answer its startup dialog there (trust the repository once), then `team status --task {}` shows it idle".format(agent, label, timeout, task)) from None
        if ready.get("state") == "error":
            raise TeamError("agent_failed", "{} in tab {} failed at startup — read the error there and fix the agent (login, install, flags), then `team down --task {} --role {}` and spawn again".format(agent, label, task, role))
        if agent in MODEL_REQUIRED_AGENTS:
            try:
                self._confirm_model(record["session"], block, agent, model, label, "spawn again (this spawn closed the tab and removed what it created)")
            except TeamError as exc:
                # A worker on the wrong model must not stay seated: each undo step runs whether or not the one before it failed.
                failures = []
                try:
                    self.rex.close(record["session"], block)
                except RexError as undo:
                    failures.append(undo.message)
                seated = True  # whether the recorded worker is still this call's: a `down` and a new `spawn` may have replaced it
                try:
                    with self.store.locked(task):
                        record = self.store.load(task)
                        seated = (record["workers"].get(role) or {}).get("block") == block
                        if seated:
                            del record["workers"][role]
                            self.store.save(record)
                except (TeamError, OSError) as undo:
                    failures.append(getattr(undo, "message", None) or str(undo))
                try:
                    if seated:
                        self._unprovision(repo, path, branch, *created)
                except TeamError as undo:
                    failures.append(undo.message)
                if failures:
                    raise TeamError(exc.code, "{} (cleanup also failed: {})".format(exc.message, "; ".join(failures))) from None
                raise
        # The launch argv is the agent started with these flags: an omitted flag is the agent's own default.
        return {"task": task, "role": role, "block": block, "worktree": str(path), "branch": branch, "commit": commit, "state": ready.get("state"),
                "reused": False, "launch": launch_argv(agent, model, effort, not safe), **tab}

    def _confirm_model(self, session, block, agent, model, label, remedy):
        """Fail closed unless the tab's footer names the requested model: an agent that cannot start it falls back to its settings default."""
        wanted = model.split("/", 1)[1]
        head, _, level = wanted.rpartition(":")
        if head and level in EFFORT_LEVELS[agent]:  # `<id>:<thinking>`; an Ollama tag such as `:27b` is part of the id
            wanted = head
        # The footer shows a display name (`Claude Haiku 4.5 (latest)`, `Flint (rec)`): its words, less a trailing parenthetical,
        # must be the id's words, whatever separates them. A longer name (`gpt-5-mini`, `llama3.1`) is another model.
        words = re.findall(r"[a-z0-9]+", wanted.rsplit("/", 1)[-1].lower())
        deadline = time.monotonic() + MODEL_CONFIRM_SEC
        while True:
            try:
                screen = self.rex.capture(session, block)
            except RexError as exc:  # no verdict is a refusal, never a pass
                raise TeamError("model_mismatch", "{} in tab {} could not be read to confirm {}: {} — {}".format(agent, label, model, exc.message, remedy)) from None
            lines = [line for line in screen.splitlines() if line.strip()]
            field = lines[-1].split("│", 1)[0].lower() if lines else ""  # the model field, before the tab label and the stats
            if words and re.findall(r"[a-z0-9]+", re.sub(r"\s*\([^)]*\)\s*$", "", field.strip())) == words:
                return
            if time.monotonic() >= deadline:
                break
            time.sleep(MODEL_CONFIRM_POLL_SEC)
        raise TeamError("model_mismatch", "{} in tab {} is not running {} (its footer shows another model or none) — start the model's server, then {}".format(agent, label, model, remedy))

    @staticmethod
    def _align_kept(path, commit, asked):
        """A kept writer worktree keeps its work. Returns the commit it is really at;
        a requested `--ref` ahead of it moves it only by a fast-forward of a clean tree."""
        head = git(path, "rev-parse", "HEAD")
        if not asked or head == commit:
            return head
        clean = not git(path, "status", "--porcelain")
        verdict = subprocess.run(["git", "-C", str(path), "merge-base", "--is-ancestor", head, commit], capture_output=True, check=False).returncode
        if verdict not in (0, 1):  # 1: not an ancestor, an expected answer
            raise TeamError("git_failed", "`git merge-base --is-ancestor` failed in {} — check the repository path, permissions and Git configuration, then retry".format(path))
        if not (clean and verdict == 0):
            raise TeamError("worktree_conflict", "{} is a kept worktree at {} with its own work, not at the requested ref {} — "
                            "spawn without `--ref` to keep working on it, or merge the ref into the branch yourself first".format(path, head[:12], commit[:12]))
        git(path, "merge", "--ff-only", commit)
        return commit

    def _provision(self, repo, path, branch, commit):
        """Create the worker's worktree, or adopt the one an interrupted spawn
        or an earlier session left at `path`. True when this call created it."""
        listing = git(repo, "worktree", "list", "--porcelain")
        entry = worktree_entry(listing, path)
        if entry is not None:
            lines = entry.splitlines()
            on_branch = "branch refs/heads/{}".format(branch) in lines if branch else "detached" in lines
            at_commit = branch is not None or "HEAD {}".format(commit) in lines
            if on_branch and at_commit:
                return (False, False)
            raise TeamError("worktree_conflict", "{} is already a worktree on another branch or commit — remove it with `git worktree remove {}` or use another role name".format(path, path))
        if path.exists():
            raise TeamError("worktree_conflict", "{} exists but is not a worktree of {} — move it away or use another role name".format(path, repo))
        if branch is None:
            git(repo, "worktree", "add", "--detach", str(path), commit)
            return (True, False)
        if git(repo, "branch", "--list", branch):
            git(repo, "worktree", "add", str(path), branch)
            return (True, False)
        git(repo, "worktree", "add", "-b", branch, str(path), commit)
        return (True, True)

    @staticmethod
    def _unprovision(repo, path, branch, created_worktree, created_branch):
        """Undo only what this spawn created, before any work landed in it."""
        if created_worktree:
            git(repo, "worktree", "remove", str(path))
        if created_branch and branch:
            git(repo, "branch", "-d", branch)

    @serialized
    def assign(self, task, role, brief, fix=False):
        record = self.store.load(task)
        worker = self._worker(record, role)
        rounds = sum(1 for d in worker["dispatches"] if d.get("fix"))
        if fix and not worker.get("branch"):
            raise UsageError("{} is a read-only worker; only a writer has fix rounds".format(role))
        diagnoses = record.get("diagnoses", [])
        if fix:
            self._verify_diagnoses(diagnoses)
        if fix and diagnoses and diagnoses[-1]["remedy"] == "stop":
            raise TeamError("fix_stopped", "the judge's remedy is `stop`: implementation on this task has ended — bring the remaining findings to the operator")
        allowance = self._allowance(record)
        if fix and rounds >= allowance:
            self._attend(task, "fix_exhausted", role, "{} spent its {} fix rounds with blocking work open".format(role, allowance))
            raise TeamError("fix_exhausted", "{} has had {} fix rounds of {} allowed — run `team diagnose` through the judge, or stop the round and bring the remaining findings to the operator".format(role, rounds, allowance))
        nonce = self.nonce()
        # The nonce keeps a respawned role from overwriting an earlier report, a recorded ruling's included.
        report = self.store.reports(task) / "{}-{}-{}.md".format(role, len(worker["dispatches"]) + 1, nonce[-8:])
        text = Path(brief).read_text() + DELIVERY.format(report=report, nonce=nonce)
        state = (self.rex.status(record["session"], worker["block"]) or {}).get("state")
        if state not in READY and not worker["dispatches"]:
            # Nothing was ever sent, so the work is startup noise: give it a bounded moment to settle.
            try:
                state = self.rex.wait_status(record["session"], worker["block"], lambda r: bool(r) and r.get("state") in READY, ASSIGN_SETTLE_SEC).get("state")
            except Timeout:
                pass
        if state not in READY:
            raise TeamError("worker_busy", "{} reports {!r}, not a ready prompt — `team wait` for it, or answer its dialog in tab {}-{}".format(role, state, task, role))
        if worker["agent"] in MODEL_REQUIRED_AGENTS and not worker["dispatches"]:
            # The first brief confirms the model, whatever path seated the worker (a `not_ready` spawn, a reconnect).
            self._confirm_model(record["session"], worker["block"], worker["agent"], worker["model"], "{}-{}".format(task, role),
                                "`team down --task {} --role {}`, then spawn again (nothing was removed)".format(task, role))
        dispatch = {"nonce": nonce, "report": str(report), "sent_at": self.now().isoformat(),
                    "head": git(Path(worker["worktree"]), "rev-parse", "HEAD")}
        if fix:
            dispatch["fix"] = True
        worker["dispatches"].append(dispatch)
        self.store.save(record)
        try:
            self.rex.paste(record["session"], worker["block"], text)
        except RexError as exc:
            if not exc.timed_out:
                # Refused: nothing reached the worker, so the dispatch must not count as sent.
                worker["dispatches"].pop()
                self.store.save(record)
                raise
            self._unconfirmed(task, role, "`rex` did not answer the paste of the brief")
        try:
            self.rex.keys(record["session"], worker["block"], "enter")
        except RexError as exc:
            self._unconfirmed(task, role, "the brief is pasted but Enter " + ("got no answer" if exc.timed_out else "was refused"))
        if worker["agent"] in SUBMIT_VERIFIED_AGENTS:
            self._confirm_submit(record, task, role, worker, dispatch)
        tab = self._label(record, role, "#{}".format(len(worker["dispatches"])))
        return {"task": task, "role": role, "report": str(report), "nonce": nonce, **tab}

    @staticmethod
    def _verify_diagnoses(diagnoses):
        """A recorded ruling grants rounds or ends the task only while its report is still the one that was read."""
        for entry in diagnoses:
            try:
                digest = hashlib.sha256(Path(entry["report"]).read_bytes()).hexdigest()
            except OSError:
                digest = None
            if digest != entry["report_sha256"]:
                raise TeamError("diagnosis_unverified", "the judge report {} for the recorded {} ruling is missing or changed — no fix round is granted on it; bring the diagnosis to the operator".format(entry["report"], entry["remedy"]))

    @staticmethod
    def _allowance(record):
        """Fix rounds the writer may be sent: the base allowance plus every recorded diagnosis's bound."""
        return FIX_ALLOWANCE + sum(entry.get("bound") or 0 for entry in record.get("diagnoses", []))

    @serialized
    def diagnose(self, task, role, assessment_role, sha):
        """Record the judge's diagnosis of an exhausted fix loop (state-schema.md Diagnoses)."""
        if not JUDGE_ROLE.fullmatch(role):
            raise UsageError("{} is not a judge: a judge role is `judge` or `judge-<n>`".format(role))
        if not INVESTIGATOR_ROLE.fullmatch(assessment_role):
            raise UsageError("{} is not an investigator: its role is `spec-investigator` or `spec-investigator-<n>`".format(assessment_role))
        record = self.store.load(task)
        worker = self._worker(record, role)
        if worker.get("branch"):
            raise UsageError("{} is not a judge: its checkout must be read-only".format(role))
        investigator = self._worker(record, assessment_role)
        if investigator.get("branch"):
            raise UsageError("{} is not an investigator: its role is `spec-investigator` or `spec-investigator-<n>` and its checkout is read-only".format(assessment_role))
        writers = [name for name, w in record["workers"].items() if w.get("branch")]
        if len(writers) != 1:
            raise TeamError("candidate_mismatch", "the task has {} writers ({}), not one — a diagnosis needs exactly one developer branch".format(len(writers), ", ".join(writers) or "none"))
        developer = record["workers"][writers[0]]
        candidate = self.candidate(task, writers[0], sha)["candidate"]
        if worker["dispatches"]:
            # Idempotent: a retry after a lost answer returns the ruling already recorded, for the same candidate and assessment.
            for entry in record["diagnoses"]:
                if entry["nonce"] == worker["dispatches"][-1]["nonce"]:
                    if entry["candidate"] != candidate or not investigator["dispatches"] or entry["assessment"] != investigator["dispatches"][-1]["report"]:
                        raise TeamError("replay_mismatch", "{}'s ruling is recorded for candidate {} and assessment {} — repeat `diagnose` with those, or `team status` shows the recorded diagnoses".format(role, entry["candidate"], entry["assessment"]))
                    self._verify_diagnoses([entry])
                    return {"task": task, "role": role, "remedy": entry["remedy"], "bound": entry.get("bound"), "allowance": self._allowance(record),
                            "diagnoses": len(record["diagnoses"]), "report": worker["dispatches"][-1]["report"], "replayed": True}
        for name, held in ((role, worker), (assessment_role, investigator)):
            # The recorded checkout is a hint; the live one must still be the candidate.
            if not detached_at(Path(record["repo"]), held["worktree"], candidate):
                raise TeamError("checkout_moved", "{}'s checkout at {} is no longer a detached checkout of the candidate {} — `down` the judge and the investigator, then run the diagnosis again from the investigator's spawn".format(name, held["worktree"], candidate))
        self._verify_diagnoses(record["diagnoses"])
        rounds = sum(1 for d in developer["dispatches"] if d.get("fix"))
        if rounds < self._allowance(record):
            raise TeamError("not_exhausted", "{} has used {} of {} fix rounds — a diagnosis follows an exhausted allowance only".format(writers[0], rounds, self._allowance(record)))
        if rounds > self._allowance(record):
            raise TeamError("fix_overrun", "{} has had {} fix rounds against an allowance of {} — the record is inconsistent; bring it to the operator".format(writers[0], rounds, self._allowance(record)))
        diagnoses = record["diagnoses"]
        if diagnoses and diagnoses[-1]["remedy"] == "stop":
            raise TeamError("fix_stopped", "the judge already ruled `stop`: implementation on this task has ended, and no later diagnosis runs")
        # A backstop: the ladder ends the legal sequences (five diagnoses at most) before this fires.
        if len(diagnoses) >= MAX_DIAGNOSES:
            raise TeamError("diagnoses_spent", "the task has had {} diagnoses — bring the remaining findings to the operator".format(len(diagnoses)))
        unassigned = [name for name, held in ((writers[0], developer), (assessment_role, investigator), (role, worker)) if not held["dispatches"]]
        if unassigned:
            raise TeamError("not_dispatched", "{} has no assignment yet — `team assign` it, then `team wait`".format(", ".join(unassigned)))
        verdict, found = worker["dispatches"][-1], investigator["dispatches"][-1]
        for name, dispatch in ((role, verdict), (assessment_role, found)):
            delivered, reason = self._delivery(dispatch)
            if not delivered:
                raise TeamError("not_delivered", "{}'s current report is not delivered: {} — `team wait` for it first".format(name, reason))
        sent_by_developer = parse_time(developer["dispatches"][-1]["sent_at"])
        sent_to_investigator = parse_time(found["sent_at"])
        if sent_by_developer is None or sent_to_investigator is None or sent_to_investigator <= sent_by_developer:
            raise TeamError("assessment_stale", "{}'s assignment predates the developer's latest attempt — assign a fresh investigation, then diagnose".format(assessment_role))
        lines = [line.strip() for line in Path(verdict["report"]).read_text().splitlines()]

        def one(prefix):
            found_lines = [line[len(prefix):].strip() for line in lines if line.startswith(prefix)]
            return found_lines[0] if len(found_lines) == 1 else None
        reviewed, remedy, bound, assessment, progress = one("reviewed:"), one("remedy:"), one("bound:"), one("assessment:"), one("progress:")
        if reviewed is None or reviewed.strip("`") != candidate:
            raise TeamError("review_mismatch", "{}'s report does not name the candidate {} on one `reviewed:` line — send it one correction brief".format(role, candidate))
        if remedy not in LADDER:
            raise TeamError("no_verdict", "{}'s report has no single `remedy: continue`, `remedy: restructure` or `remedy: stop` line — send it one correction brief".format(role))
        if assessment is None or assessment.strip("`") != found["report"]:
            raise TeamError("assessment_mismatch", "{}'s report does not cite the investigator report {} on one `assessment:` line — the judge rules on that assessment, never investigates from scratch".format(role, found["report"]))
        if remedy == "stop":
            if bound != "none":
                raise TeamError("bound_invalid", "a `stop` remedy carries `bound: none`")
            number = None
        else:
            if bound is None or not (bound.isascii() and bound.isdigit()) or not 1 <= int(bound) <= BOUND_CEILING:
                raise TeamError("bound_invalid", "a `{}` remedy needs one `bound: <attempts>` line from 1 to {} — the ceiling is never silently honoured".format(remedy, BOUND_CEILING))
            number = int(bound)
        if diagnoses:
            previous = LADDER.index(diagnoses[-1]["remedy"])
            if LADDER.index(remedy) < previous:
                raise TeamError("ladder_backwards", "the ladder runs continue, restructure, stop and never backwards: the last remedy was `{}`".format(diagnoses[-1]["remedy"]))
            if LADDER.index(remedy) == previous:
                if len(diagnoses) > 1 and diagnoses[-2]["remedy"] == remedy:
                    raise TeamError("rung_spent", "the `{}` rung was already repeated once — descend the ladder".format(remedy))
                if not progress:
                    raise TeamError("progress_missing", "repeating the `{}` rung needs one `progress:` line naming what the prior remedy changed".format(remedy))
        entry = {"judge": role, "nonce": verdict["nonce"], "remedy": remedy, "candidate": candidate, "assessment": found["report"], "report": verdict["report"],
                 "report_sha256": hashlib.sha256(Path(verdict["report"]).read_bytes()).hexdigest(), "recorded_at": self.now().isoformat()}
        if number is not None:
            entry["bound"] = number
        diagnoses.append(entry)
        # One atomic save: the ruling settles the exhaustion it answers, so a later exhaustion opens a new obligation.
        for open_one in record["attention"]:
            if open_one["kind"] == "fix_exhausted" and open_one["role"] == writers[0] and open_one["resolved_at"] is None:
                open_one["resolved_at"] = self.now().isoformat()
                open_one["resolution"] = "the judge ruled stop" if remedy == "stop" else "the judge ruled {} and granted {} more fix round(s)".format(remedy, number)
        if remedy == "stop":
            # One atomic save: a ruling that ends the task never lacks the obligation that tells the operator.
            self._open(record, "stopped", writers[0], "the judge ruled stop on {}: implementation has ended with blocking work open".format(candidate))
        self.store.save(record)
        return {"task": task, "role": role, "remedy": remedy, "bound": number, "allowance": self._allowance(record), "diagnoses": len(diagnoses), "report": verdict["report"]}

    def _confirm_submit(self, record, task, role, worker, dispatch):
        """Wait for the worker's status to move after the brief; a dropped Enter is pressed again, a worker that never reacts is unconfirmed."""
        failure = self._press_until_reacted(record, worker, parse_time(dispatch["sent_at"]), "the brief")
        if failure:
            self._unconfirmed(task, role, failure)

    def _press_until_reacted(self, record, worker, sent, what, left=None):
        """None once the worker's status moved at or after `sent`, pressing Enter again up to SUBMIT_RETRIES times; else why it could not be confirmed.

        `left`, when given, returns the seconds a shared budget still has: each attempt waits an equal part of it, so every Enter gets pressed, and none starts once it is spent."""
        def reacted(status):
            changed = parse_time((status or {}).get("updated_at"))
            return sent is not None and changed is not None and changed >= sent

        for attempt in range(SUBMIT_RETRIES + 1):
            try:
                self.rex.wait_status(record["session"], worker["block"], reacted, SUBMIT_CONFIRM_SEC if left is None else min(SUBMIT_CONFIRM_SEC, left() / (SUBMIT_RETRIES + 1 - attempt)))
                return None
            except Timeout:
                if attempt == SUBMIT_RETRIES:
                    break
                if left is not None and left() <= 0:
                    return "the --timeout budget ran out before {} reacted to {}".format(worker["agent"], what)
                try:
                    self.rex.keys(record["session"], worker["block"], "enter")
                except RexError as exc:
                    return "{} is pasted but Enter ".format(what) + ("got no answer" if exc.timed_out else "was refused")
            except RexError as exc:
                return "`rex` could not confirm that {} reacted to {} ({}); check that Rex is running and look at the worker's tab".format(worker["agent"], what, exc.message)
        return "{} did not react to {} after {} Enter presses".format(worker["agent"], what, SUBMIT_RETRIES + 1)

    def _unconfirmed(self, task, role, what) -> NoReturn:
        """The dispatch stays recorded and counted: the brief may be in the worker's prompt."""
        self._attend(task, "delivery_unconfirmed", role, "{} may have an unsubmitted brief in tab {}-{}".format(role, task, role))
        raise TeamError("delivery_unconfirmed", "{} for {} — tell the operator to look at tab {}-{}; run `team wait` only if the worker is running, and never assign again unless they say the prompt is empty".format(what, role, task, role))

    def wait(self, task, role, timeout=DEFAULT_WAIT_TIMEOUT_SEC):
        record = self.store.load(task)
        worker = self._worker(record, role)
        if not worker["dispatches"]:
            raise TeamError("not_dispatched", "{} has no assignment to wait for — `team assign` first".format(role))
        dispatch = worker["dispatches"][-1]
        sent = parse_time(dispatch["sent_at"])

        def settled(status):
            changed = parse_time((status or {}).get("updated_at"))
            fresh = changed is not None and sent is not None and changed >= sent
            return fresh and status.get("state") in FINISHED + ("blocked",)

        try:
            status = self.rex.wait_status(record["session"], worker["block"], settled, timeout)
        except Timeout:
            return {"task": task, "role": role, "state": "timeout", "delivered": False, "report": dispatch["report"]}
        state = status.get("state")
        if state == "done":
            delivered, reason = self._delivery(dispatch)
        else:
            delivered, reason = False, "worker reported {!r}, not done".format(state)
        if state == "blocked":
            outcome = OUTCOME_LABELS["blocked"] + (": " + status["kind"] if status.get("kind") else "")
        elif state == "error":
            outcome = OUTCOME_LABELS["error"]
        else:
            outcome = OUTCOME_LABELS["delivered" if delivered else "undelivered"]
        tab = self._label(record, role, "#{} {}".format(len(worker["dispatches"]), outcome))
        result = {"task": task, "role": role, "state": state, "kind": status.get("kind"), "delivered": delivered,
                  "reason": reason, "report": dispatch["report"], **tab}
        if not delivered and state in ("done", "error"):
            # A stall: no report, a terminal status, the wait's budget spent.
            result["stall"] = classify_stall(worker["worktree"], dispatch.get("head"))
        if state == "blocked":
            # Only a kind this plugin knows is named; Rex's own text never reaches the record.
            what = "permission" if status.get("kind") == "permission" else "dialog"
            self._attend(task, "blocked", role, "{} is blocked on a {} prompt in tab {}-{}".format(role, what, task, role))
        elif state == "error":
            self._attend(task, "error", role, "{}'s agent reported an error in tab {}-{}".format(role, task, role))
        elif "stall" in result:
            self._attend(task, "stall", role, "{} stopped without a report; its checkout is {}".format(role, result["stall"]["kind"]))
        return result

    def candidate(self, task, role, sha):
        """Is `sha` the tip of the writer's branch? The gate before review."""
        record = self.store.load(task)
        worker = self._worker(record, role)
        if not worker.get("branch"):
            raise UsageError("{} is a read-only worker; the candidate comes from the developer's branch".format(role))
        tip = git(Path(record["repo"]), "rev-parse", "refs/heads/" + worker["branch"])
        try:
            given = git(Path(record["repo"]), "rev-parse", "--verify", "--quiet", sha + "^{commit}")
        except TeamError:
            given = ""
        if given != tip:
            raise TeamError("candidate_mismatch", "{} is not the tip of {} ({}) — use the branch tip as the candidate, or ask the developer why its report differs".format(sha, worker["branch"], tip))
        return {"task": task, "role": role, "branch": worker["branch"], "candidate": tip}

    def check(self, task, role, sha, commands, timeout=DEFAULT_CHECK_TIMEOUT_SEC):
        """Run the lead's own check commands in the writer's worktree at the
        candidate and classify each run `pass`, `fail` or `invalid`."""
        if not commands:
            raise UsageError("name at least one check command with --run")
        if timeout < 1:
            raise UsageError("--timeout must be at least 1 second")
        record = self.store.load(task)
        worker = self._worker(record, role)
        if not worker.get("branch"):
            raise TeamError("check_mismatch", "{} is a read-only worker — run the checks in the developer's worktree, `--role` of the writer".format(role))
        try:
            candidate = self.candidate(task, role, sha)["candidate"]
        except TeamError as exc:
            if exc.code != "candidate_mismatch":
                raise
            raise TeamError("check_mismatch", exc.message) from None
        worktree = Path(worker["worktree"])
        head = git(worktree, "rev-parse", "HEAD")
        if head != candidate:
            raise TeamError("check_mismatch", "{}'s worktree {} is at {}, not the candidate {} — ask the developer to check out its branch tip, then check again".format(role, worktree, head, candidate))
        reason = unsupported(worktree)
        if reason == SPARSE:
            raise TeamError("check_unsupported", "{}'s worktree {} is a {} — stop and report this to the operator for a decision".format(role, worktree, SPARSE))
        if reason:
            raise TeamError("check_unsupported", "{}'s worktree {}: {} — stop and report this to the operator for a decision".format(role, worktree, reason))
        dirty = changes(worktree)
        if dirty:
            raise TeamError("check_dirty", "{}'s worktree {} has uncommitted or untracked changes ({}) — the run would not test the candidate; ask the developer to commit or remove them, then confirm the new tip as the candidate".format(
                role, worktree, "; ".join(dirty.splitlines()[:3])))
        runs, stopped = [], None
        for command in commands:
            if stopped:
                runs.append({"command": command, "exit": None, "verdict": "invalid", "reason": stopped, "seconds": 0.0})
                continue
            run = run_check(command, worktree, timeout)
            moved = worktree_change(worktree, candidate)
            if moved:
                run.update(verdict="invalid", reason=moved if run["verdict"] != "invalid" else run["reason"] + "; " + moved)
                stopped = "not run: an earlier run changed the worktree"
            runs.append(run)
        verdicts = {run["verdict"] for run in runs}
        verdict = next(v for v in ("invalid", "fail", "pass") if v in verdicts)
        # Re-read before writing, under the lock: the runs may have taken long.
        with self.store.locked(task):
            record = self.store.load(task)
            worker = self._worker(record, role)
            worker["check"] = {"candidate": candidate, "verdict": verdict, "checked_at": self.now().isoformat()}
            self._note(record, "check", role=role, candidate=candidate, verdict=verdict)
            self.store.save(record)
        n = len(worker["dispatches"])
        tab = self._label(record, role, ("#{} ".format(n) if n else "") + "checks " + verdict)
        return {"task": task, "role": role, "candidate": candidate, "verdict": verdict, "runs": runs, **tab}

    def verdict(self, task, role, sha):
        """Read the reviewer's current report: it must review `sha` and give a verdict."""
        record = self.store.load(task)
        worker = self._worker(record, role)
        if not worker["dispatches"]:
            raise TeamError("not_dispatched", "{} has no report yet — `team assign` and `team wait` first".format(role))
        dispatch = worker["dispatches"][-1]
        delivered, reason = self._delivery(dispatch)
        if not delivered:
            raise TeamError("not_delivered", "{}'s current report is not delivered: {} — `team wait` for it first".format(role, reason))
        lines = [line.strip() for line in Path(dispatch["report"]).read_text().splitlines()]
        reviewed = [line[len("reviewed:"):].strip() for line in lines if line.startswith("reviewed:")]
        verdicts = [line[len("verdict:"):].strip() for line in lines if line.startswith("verdict:")]
        candidate = git(Path(record["repo"]), "rev-parse", sha)
        # The release ships the writer's branch, so it must still end at the reviewed commit.
        writers = [name for name, w in record["workers"].items() if w.get("branch")]
        if len(writers) != 1:
            raise TeamError("candidate_mismatch", "the task has {} writers ({}), not one — the verdict needs exactly one developer branch".format(len(writers), ", ".join(writers) or "none"))
        self.candidate(task, writers[0], candidate)
        # The recorded commit is a hint; the live checkout must still be the candidate.
        if worker.get("branch") is None and not detached_at(Path(record["repo"]), worker["worktree"], candidate):
            raise TeamError("review_mismatch", "{}'s checkout at {} is no longer a detached checkout of the candidate {} — spawn a fresh reviewer with `--ref {}`".format(role, worker["worktree"], candidate, candidate))
        if len(reviewed) != 1 or reviewed[0].strip("`") != candidate:
            raise TeamError("review_mismatch", "{}'s report does not review exactly {} (found {}) — brief a fresh reviewer on the candidate".format(role, candidate, reviewed or "no `reviewed:` line"))
        # A role named `test`, `test-2`, ... is a tester; every other read-only role is a reviewer.
        accepted = TEST_VERDICTS if TESTER_ROLE.fullmatch(role) else REVIEW_VERDICTS
        if len(verdicts) != 1 or verdicts[0] not in accepted:
            raise TeamError("no_verdict", "{}'s report has no single {} line — send it one correction brief".format(role, " or ".join("`verdict: {}`".format(v) for v in accepted)))
        self._record(task, "verdict", role=role, candidate=candidate, verdict=verdicts[0], report=dispatch["report"])
        return {"task": task, "role": role, "reviewed": candidate, "verdict": verdicts[0], "report": dispatch["report"]}

    def package(self, task, sha):
        """Write the review package for base..`sha`: commits, stat and diff, named by both commits."""
        record = self.store.load(task)
        writers = [name for name, w in record["workers"].items() if w.get("branch")]
        if len(writers) != 1:
            raise TeamError("candidate_mismatch", "the task has {} writers ({}), not one — the package needs exactly one developer branch".format(len(writers), ", ".join(writers) or "none"))
        candidate = self.candidate(task, writers[0], sha)["candidate"]
        repo, base = Path(record["repo"]), record["base"]
        rng = "{}..{}".format(base, candidate)
        diff = ["--no-color", "--no-ext-diff", "--no-textconv", "--no-renames"]
        text = b"\n".join([
            "Review package\nschema_version: {}\nBASE: {}\nHEAD: {}\n\n## Commits".format(PACKAGE_SCHEMA_VERSION, base, candidate).encode(),
            git_bytes(repo, "log", "--no-color", "--no-decorate", "--reverse", "--topo-order", "--format=%H %s", rng, "--"),
            b"\n## Stat", git_bytes(repo, "diff", *diff, "--stat=80", "--stat-count=0", rng, "--"),
            b"\n## Diff", git_bytes(repo, "diff", *diff, "--binary", "--full-index", "-U10", rng, "--")]) + b"\n"
        path = self.store.reports(task) / "review-{}..{}.diff".format(base[:7], candidate[:7])
        path.parent.mkdir(parents=True, exist_ok=True)
        if path.exists() and path.read_bytes() != text:
            raise TeamError("package_conflict", "{} exists with different content — move it away, then build the package again".format(path))
        partial = path.with_name(path.name + ".tmp")
        partial.write_bytes(text)
        os.replace(partial, path)
        self._record(task, "package", candidate=candidate, package=str(path))
        return {"task": task, "package": str(path), "base": base, "candidate": candidate}

    def authority(self, task):
        """Does the operator own the repo the round writes in? Namespace ownership: write permission never decides."""
        record = self.store.load(task)
        repo = Path(record["repo"])
        remote = subprocess.run(["git", "-C", str(repo), "remote", "get-url", "--push", "--all", "origin"], capture_output=True, text=True, check=False)
        # Git exits 2 for a remote that does not exist; its message is localized, so only the code is read.
        if remote.returncode not in (0, 2):
            raise TeamError("git_failed", "`git remote get-url` failed in {} (exit {}) — run it by hand to read its message, check the repository path, permissions and Git configuration, then retry".format(repo, remote.returncode))
        urls = remote.stdout.split() if remote.returncode == 0 else []
        slugs = {github_slug(url) for url in urls}
        if len(slugs) > 1:
            raise TeamError("authority_failed", "`origin` pushes to {} different locations in {} — a push writes to all of them, so no single verdict covers it; keep one push URL (`git remote set-url --delete --push origin <url>`), then run again".format(len(slugs), repo))
        slug = next(iter(slugs), None)
        if slug is None:
            raise TeamError("no_remote", "{} has no github.com `origin` push URL in a shape this check reads (https, ssh, optional user and port), so ownership cannot be checked — set `origin` to the repository's github.com URL (`git remote add origin <url>`), then run again".format(repo))

        def gh(*args):
            try:
                done = subprocess.run([self.gh_bin, *args], capture_output=True, text=True, check=False, timeout=GH_TIMEOUT_SEC)
            except subprocess.TimeoutExpired:
                raise TeamError("authority_failed", "`{} {}` did not answer within {}s — no verdict; check the network and `gh auth status --hostname github.com`, then run again".format(self.gh_bin, " ".join(args[:2]), GH_TIMEOUT_SEC)) from None
            except FileNotFoundError:
                raise TeamError("authority_failed", "`{}` not found — install the GitHub CLI (`brew install gh` on macOS) and run `gh auth login --hostname github.com`".format(self.gh_bin)) from None
            except OSError as exc:
                raise TeamError("authority_failed", "`{}` could not be started ({}) — check that it is the GitHub CLI and executable (`ls -l $(command -v gh)`), then run again".format(self.gh_bin, type(exc).__name__)) from None
            return done.returncode, done.stdout, done.stderr.strip()

        def api(path):
            code, out, err = gh("api", "--hostname", "github.com", path)
            if code != 0:
                raise TeamError("authority_failed", "`gh api {}` failed (exit {}) — no verdict; run it by hand to read its message, check `gh auth status --hostname github.com` and the network, then run again".format(path, code))
            try:
                return json.loads(out)
            except json.JSONDecodeError:
                raise TeamError("authority_failed", "`gh api {}` did not return JSON — no verdict; run it by hand and inspect the output".format(path)) from None

        code, _, err = gh("auth", "status", "--hostname", "github.com")
        if code != 0:
            raise TeamError("authority_failed", "`gh auth status` failed (exit {}) — run `gh auth login --hostname github.com`, then run again".format(code))
        viewer, info = api("user"), api("repos/" + slug)
        viewer_login = viewer.get("login") if isinstance(viewer, dict) else None
        owner = info.get("owner") if isinstance(info, dict) else None
        owner = owner if isinstance(owner, dict) else {}
        owner_login = owner.get("login")
        if not (isinstance(viewer_login, str) and LOGIN.fullmatch(viewer_login) and isinstance(owner_login, str) and LOGIN.fullmatch(owner_login)):
            raise TeamError("authority_failed", "`gh api` payloads lack a valid login — no verdict; run `gh api user` and `gh api repos/{}` by hand and inspect them".format(slug))
        owner_type = owner.get("type")
        if owner_type not in ("User", "Organization"):
            raise TeamError("authority_failed", "`gh api repos/{}` reports an owner type this check does not know — no verdict; run it by hand and inspect `owner.type`".format(slug))
        perms = info["permissions"] if isinstance(info.get("permissions"), dict) else {}
        permission = next((name for name, key in (("admin", "admin"), ("maintain", "maintain"), ("write", "push"), ("triage", "triage"), ("read", "pull")) if perms.get(key)), "none")
        owns = viewer_login.lower() == owner_login.lower()
        if not owns and owner_type == "Organization":
            code, out, err = gh("api", "--hostname", "github.com", "orgs/{}/memberships/{}".format(owner_login, viewer_login))
            if code == 0:
                try:
                    membership = json.loads(out)
                except json.JSONDecodeError:
                    raise TeamError("authority_failed", "the org membership answer was not JSON — no verdict; run `gh api orgs/{}/memberships/{}` by hand".format(owner_login, viewer_login)) from None
                if not isinstance(membership, dict) or membership.get("state") not in ("active", "pending") or membership.get("role") not in ("admin", "member", "billing_manager"):
                    raise TeamError("authority_failed", "the org membership answer has no known state and role — no verdict; run `gh api orgs/{}/memberships/{}` by hand and inspect it".format(owner_login, viewer_login))
                # A pending invitation also answers, with the invited role: only an active admin owns.
                owns = membership["state"] == "active" and membership["role"] == "admin"
            elif "HTTP 404" not in err:
                raise TeamError("authority_failed", "could not read org membership of {} in {} (exit {}) — no verdict; run `gh api orgs/{}/memberships/{}` by hand to read its message, then run again".format(viewer_login, owner_login, code, owner_login, viewer_login))
        self._record(task, "authority", repo=slug, viewer_login=viewer_login, owner_login=owner_login, authorized=bool(owns))
        return {"task": task, "repo": slug, "viewer_login": viewer_login, "owner_login": owner_login, "owner_type": owner_type,
                "viewer_permission": permission, "namespace_owner": owns, "authorized": owns}

    def _note(self, record, event, **fields):
        """Append one fact to the round's ledger unless the latest entry for the same subject already says it; True when it was added."""
        subject = [name for name in LEDGER_SUBJECTS[event]]
        latest = next((entry for entry in reversed(record["ledger"]) if entry["event"] == event and all(entry[name] == fields[name] for name in subject)), None)
        if latest is not None and all(latest[name] == value for name, value in fields.items()):
            return False
        record["ledger"].append({"event": event, "at": self.now().isoformat(), **fields})
        return True

    @staticmethod
    def _kept(record):
        """What an earlier lead left in the record: the open obligations and the stowed notes."""
        return {"open_attention": sum(1 for e in record["attention"] if e["resolved_at"] is None), "stows": len(record["stows"])}

    def _open(self, record, kind, role, detail):
        """Add an obligation to `record` unless an open one for this kind and role exists; True when it was added."""
        if any(entry["kind"] == kind and entry["role"] == role and entry["resolved_at"] is None for entry in record["attention"]):
            return False
        record["attention"].append({"id": "a{}".format(len(record["attention"]) + 1), "kind": kind, "role": role, "detail": detail,
                                    "opened_at": self.now().isoformat(), "resolved_at": None, "resolution": None})
        return True

    @serialized
    def _attend(self, task, kind, role, detail):
        """Open an obligation on a freshly read record and save it."""
        fresh = self.store.load(task)
        if self._open(fresh, kind, role, detail):
            self.store.save(fresh)

    def attention(self, task, include_resolved=False):
        """The obligations the operator still owes an answer, oldest first."""
        record = self.store.load(task)
        entries = [e for e in record["attention"] if include_resolved or e["resolved_at"] is None]
        return {"task": task, "open": sum(1 for e in record["attention"] if e["resolved_at"] is None), "entries": entries}

    @serialized
    def resolve(self, task, entry_id, resolution):
        """Close one obligation with what settled it; the lead writes `resolution`, a fact it can name, never a secret."""
        if not resolution.strip() or len(resolution) > RESOLUTION_MAX:
            raise UsageError("`--resolution` is one to {} characters naming what settled the obligation".format(RESOLUTION_MAX))
        record = self.store.load(task)
        entry = next((e for e in record["attention"] if e["id"] == entry_id), None)
        if entry is None:
            raise TeamError("no_attention", "task {} has no obligation {} — `team attention --task {}` lists them".format(task, entry_id, task))
        if entry["resolved_at"] is not None:
            raise TeamError("already_resolved", "{} was resolved at {}: {}".format(entry_id, entry["resolved_at"], entry["resolution"]))
        entry["resolved_at"], entry["resolution"] = self.now().isoformat(), resolution
        self.store.save(record)
        return {"task": task, "id": entry_id, "resolved_at": entry["resolved_at"], "open": sum(1 for e in record["attention"] if e["resolved_at"] is None)}

    @serialized
    def stow(self, task, note):
        """Keep the lead's handoff note outside its conversation; the note is a hint for a later lead, never an authority."""
        record = self.store.load(task)
        try:
            text = Path(note).read_bytes()
        except OSError as exc:
            raise TeamError("note_unreadable", "the note {} could not be read ({}) — pass the path of a readable text file".format(note, type(exc).__name__)) from None
        if not text.strip() or len(text) > STOW_MAX_BYTES:
            raise UsageError("the note is 1 to {} bytes of text".format(STOW_MAX_BYTES))
        stow_id = "s{}".format(len(record["stows"]) + 1)
        directory = self.store.home / task / "memory"
        directory.mkdir(parents=True, exist_ok=True)
        path = directory / (stow_id + ".md")
        path.write_bytes(text)
        record["stows"].append({"id": stow_id, "path": str(path), "sha256": hashlib.sha256(text).hexdigest(), "at": self.now().isoformat()})
        self.store.save(record)
        return {"task": task, "id": stow_id, "path": str(path), "stows": len(record["stows"])}

    def resume(self, task, stow_id=None):
        """The stowed note and what the record said when it was stowed, for a lead that lost its conversation."""
        record = self.store.load(task)
        if not record["stows"]:
            raise TeamError("no_stow", "task {} has no stowed note — `team stow --task {} --note <file>` writes one".format(task, task))
        entry = record["stows"][-1] if stow_id is None else next((e for e in record["stows"] if e["id"] == stow_id), None)
        if entry is None:
            raise TeamError("no_stow", "task {} has no stow {} — `team resume --task {}` reads the latest".format(task, stow_id, task))
        try:
            data = Path(entry["path"]).read_bytes()
        except OSError:
            data = None
        if data is None or hashlib.sha256(data).hexdigest() != entry["sha256"]:
            raise TeamError("memory_unverified", "the stowed note {} is missing or changed since it was stowed — treat nothing in it as known and rebuild the handoff from `team status` and `team ledger`".format(entry["id"]))
        return {"task": task, "id": entry["id"], "stowed_at": entry["at"], "note": data.decode("utf-8", errors="replace"), "open_attention": sum(1 for e in record["attention"] if e["resolved_at"] is None), "hint": True}

    @staticmethod
    def _retro_intact(entry):
        """Whether a saved retrospective is still the file that was saved, in the format this plugin reads."""
        try:
            data = Path(entry["path"]).read_bytes()
        except OSError:
            return False
        return hashlib.sha256(data).hexdigest() == entry["sha256"] and data.decode("utf-8", errors="replace").splitlines()[:1] == ["schema_version: {}".format(RETRO_SCHEMA_VERSION)]

    def _uncovered(self, record, roles):
        """Roles with an assignment that no intact retrospective saved at or after its latest one covers.

        One retrospective covers every worker whose latest assignment predates it; a worker with no assignment is exempt."""
        saved = [parse_time(entry["at"]) for entry in record["retros"] if self._retro_intact(entry)]
        newest = max(filter(None, saved), default=None)
        out = []
        for name in roles:
            dispatches = record["workers"][name]["dispatches"]
            if not dispatches:
                continue
            sent = parse_time(dispatches[-1]["sent_at"])
            if newest is None or sent is None or newest < sent:  # an unreadable stamp never reads as covered
                out.append(name)
        return out

    def _retro_due(self, record):
        """Whether a retrospective is due now: advisory, never a gate (state-schema.md Retrospective Cadence).

        Work with no retrospective yet is due at once; a team with no assignment has only its baseline to set."""
        assigned = any(worker["dispatches"] for worker in record["workers"].values())
        verified = [entry for entry in record["retros"] if self._retro_intact(entry)]
        last = max(filter(None, (parse_time(entry["at"]) for entry in verified)), default=None)
        if not assigned:
            return {"due": False, "reason": "no assignment yet: the first one sets the baseline", "last_at": last.isoformat() if last else None}
        if last is None:
            reason = "work exists and no saved retrospective verifies (missing, changed or of another format)" if record["retros"] else "work exists and no retrospective has been saved"
            return {"due": True, "reason": reason, "last_at": None}
        age = (self.now() - last).total_seconds()
        if age >= RETRO_INTERVAL_SEC:
            return {"due": True, "reason": "the last retrospective is {} hours old (interval {})".format(int(age // 3600), RETRO_INTERVAL_SEC // 3600), "last_at": last.isoformat()}
        return {"due": False, "reason": "the last retrospective is {} hours old (interval {})".format(int(age // 3600), RETRO_INTERVAL_SEC // 3600), "last_at": last.isoformat()}

    def _from_record(self, record, role, worker):
        """What a worker that was not asked would answer, drawn from the record alone."""
        last = worker["dispatches"][-1] if worker["dispatches"] else None
        open_items = sum(1 for e in record["attention"] if e["role"] == role and e["resolved_at"] is None)
        delivered = "none sent" if last is None else ("last report delivered" if self._delivery(last)[0] else "last report not delivered")
        return {"done": "{} assignment(s); {}".format(len(worker["dispatches"]), delivered), "plan": None,
                "blocked": "{} open obligation(s)".format(open_items) if open_items else "none", "report": last["report"] if last else "none"}

    def _ask(self, task, record, role, worker):
        """Paste the four-line question to one ready worker; return what it needs to be awaited, or why it was refused."""
        nonce = self.nonce()
        report = self.store.reports(task) / "standup-{}-{}.md".format(role, nonce[-8:])
        text = STANDUP_QUESTION.format(report=report, nonce=nonce)
        sent = self.now()
        try:
            self.rex.paste(record["session"], worker["block"], text)
        except RexError as exc:
            if exc.timed_out:
                return {"unconfirmed": "`rex` did not answer the paste of the question"}
            return {"refused": exc.message}  # nothing reached the worker
        try:
            self.rex.keys(record["session"], worker["block"], "enter")
        except RexError as exc:
            return {"unconfirmed": "the question is pasted but Enter " + ("got no answer" if exc.timed_out else "was refused")}
        return {"nonce": nonce, "report": str(report), "sent": sent}

    def _collect(self, record, role, worker, pending, remaining):
        """Wait up to `remaining` seconds for one asked worker to finish its turn, then read its answer from the nonce-bound file.

        Returns the row's `ask` label, its answer or None, the worker's state when it ended the turn blocked or in error, and a Rex diagnostic."""
        sent = pending["sent"]

        def settled(status):
            changed = parse_time((status or {}).get("updated_at"))
            return changed is not None and changed >= sent and status.get("state") in FINISHED + ("blocked", "error")

        try:
            final = self.rex.wait_status(record["session"], worker["block"], settled, max(remaining, 0))
        except Timeout:
            try:
                live = (self.rex.status(record["session"], worker["block"]) or {}).get("state")
            except RexError:
                live = None  # the state stays what it was when the question went out
            return "no_answer", None, live, None
        except RexError as exc:
            return "rex_failed", None, None, exc.message
        state = (final or {}).get("state")
        ended = state if state in ("blocked", "error") else None
        delivered, _ = self._delivery(pending)
        if not delivered:
            return (ended or "no_answer"), None, state, None
        lines = Path(pending["report"]).read_text().splitlines()[1:]
        answer = {}
        for label in STANDUP_LABELS:
            found = next((line[len(label) + 1:].strip() for line in lines if line.startswith(label + ":")), None)
            answer[label.lower()] = found[:300] if found is not None else None
        return ("answered", answer, state, None) if any(v is not None for v in answer.values()) else ("unparseable", None, state, None)

    def standup(self, task, ask=False, timeout=ASK_TIMEOUT_SEC):
        """Where every worker stands, from the record and Rex's live status: one row each and a table to present.

        With `ask`, each ready worker is sent a four-line question and its answer is read from a nonce-bound file;
        every other worker's answer is drawn from the record. No dispatch is recorded, so asking changes no state."""
        record = self.store.load(task)
        rows = []
        for role, worker in record["workers"].items():
            last = worker["dispatches"][-1] if worker["dispatches"] else None
            rows.append({"role": role, "agent": worker["agent"], "state": (self.rex.status(record["session"], worker["block"]) or {}).get("state", "unknown"),
                         "dispatches": len(worker["dispatches"]), "delivered": self._delivery(last)[0] if last else None,
                         "fix_rounds": sum(1 for d in worker["dispatches"] if d.get("fix")) if worker.get("branch") else None,
                         "check": (worker.get("check") or {}).get("verdict"),
                         "open_attention": sum(1 for e in record["attention"] if e["role"] == role and e["resolved_at"] is None)})
        asked = {}
        if ask:
            if not math.isfinite(timeout) or not 1 <= timeout <= ASK_TIMEOUT_MAX_SEC:
                raise UsageError("--timeout is a number of seconds from 1 to {}".format(ASK_TIMEOUT_MAX_SEC))
            # One budget for the whole round: the confirmation of each question and the waits for the answers share it rather than add up.
            deadline = self.now() + dt.timedelta(seconds=timeout)
            for row in rows:
                worker = record["workers"][row["role"]]
                row["answer"] = self._from_record(record, row["role"], worker)
                # The task lock covers the live check and the paste, so an `assign` cannot land between them.
                with self.store.locked(task):
                    live = (self.rex.status(record["session"], worker["block"]) or {}).get("state", "unknown")
                    # An open unconfirmed delivery means a prompt may sit unsubmitted in the tab: never paste on top of it.
                    unsubmitted = any(e["role"] == row["role"] and e["kind"] == "delivery_unconfirmed" and e["resolved_at"] is None for e in self.store.load(task)["attention"])
                    held = self._ask(task, record, row["role"], worker) if live in READY and not unsubmitted else None
                    if unsubmitted:
                        row["error"] = "an unconfirmed delivery is open for this worker: the tab may hold an unsubmitted prompt, so it was not asked"
                    if held is None:
                        row["state"] = live
                    else:
                        asked[row["role"]] = held
                        if "unconfirmed" in held:
                            self._attend(task, "delivery_unconfirmed", row["role"], "{} may have an unsubmitted standup question in tab {}-{}".format(row["role"], task, row["role"]))
                if held is None:
                    row["ask"] = "not_asked"
                elif "refused" in held:
                    row["ask"], row["error"] = "refused", held["refused"]
                elif "unconfirmed" in held:
                    row["ask"], row["error"] = "unconfirmed", held["unconfirmed"]
                else:
                    row["ask"] = "pending"
            # Every question is sent before any confirmation waits, so a slow worker cannot spend the budget of one asked after it.
            confirming = [row for row in rows if row["ask"] == "pending" and record["workers"][row["role"]]["agent"] in SUBMIT_VERIFIED_AGENTS]
            for index, row in enumerate(confirming):
                worker = record["workers"][row["role"]]
                # Each worker's confirmation gets an equal share of what is left, so a slow one cannot spend the budget of those after it.
                share = self.now() + dt.timedelta(seconds=budget_left(deadline, self.now()) / (len(confirming) - index))
                with self.store.locked(task):
                    failure = self._press_until_reacted(record, worker, asked[row["role"]]["sent"], "the question", functools.partial(lambda end: budget_left(end, self.now()), share))
                    if failure:
                        self._attend(task, "delivery_unconfirmed", row["role"], "{} may have an unsubmitted standup question in tab {}-{}".format(row["role"], task, row["role"]))
                if failure:
                    row["ask"], row["error"] = "unconfirmed", failure
            for row in rows:
                if row["ask"] == "pending":
                    remaining = budget_left(deadline, self.now())
                    row["ask"], answer, observed, error = self._collect(record, row["role"], record["workers"][row["role"]], asked[row["role"]], remaining)
                    if answer:
                        row["answer"] = answer
                    if error:
                        row["error"] = error
                    if observed:
                        row["state"] = observed
                    if observed in ("blocked", "error"):
                        self._attend(task, observed, row["role"], "{} ended its standup turn {} in tab {}-{}".format(row["role"], observed, task, row["role"]))
            # The obligations just opened were saved on a fresh read: count from the record as it is now.
            record = self.store.load(task)
            for row in rows:
                row["open_attention"] = sum(1 for e in record["attention"] if e["role"] == row["role"] and e["resolved_at"] is None)
        header = ("role", "agent", "state", "sent", "delivered", "fix", "check", "open")
        cells = [tuple(str(v) if v is not None else "-" for v in (r["role"], r["agent"], r["state"], r["dispatches"], r["delivered"], r["fix_rounds"], r["check"], r["open_attention"])) for r in rows]
        widths = [max(len(h), *(len(c[i]) for c in cells)) if cells else len(h) for i, h in enumerate(header)]
        line = lambda values: "| " + " | ".join(v.ljust(widths[i]) for i, v in enumerate(values)) + " |"
        table = [line(header), "| " + " | ".join("-" * w for w in widths) + " |"] + [line(c) for c in cells]
        retro = self._retro_due(record)
        if ask:
            table.append("")
            for row in rows:
                answer = row["answer"]
                table.append("{} ({}) [{}]: {}".format(row["role"], row["agent"], row["ask"], " | ".join("{}: {}".format(label, answer[label.lower()] if answer[label.lower()] is not None else "-") for label in STANDUP_LABELS)))
        table.append("")
        table.append("retrospective: {} — {}".format("due" if retro["due"] else "not due", retro["reason"]))
        return {"task": task, "base": record["base"], "workers": rows, "retro": retro,
                "open_attention": sum(1 for e in record["attention"] if e["resolved_at"] is None), "markdown": "\n".join(table)}

    @serialized
    def retro(self, task, note):
        """Save the lead's retrospective as an immutable note after a digest of what the record held when it was written."""
        record = self.store.load(task)
        try:
            conclusions = Path(note).read_bytes().decode("utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            raise TeamError("note_unreadable", "the note {} could not be read as text ({}) — pass the path of a readable text file".format(note, type(exc).__name__)) from None
        if not conclusions.strip() or len(conclusions.encode()) > STOW_MAX_BYTES:
            raise UsageError("the note is 1 to {} bytes of text".format(STOW_MAX_BYTES))
        covers = {"ledger": len(record["ledger"]), "diagnoses": len(record["diagnoses"]), "attention": len(record["attention"]),
                  "stows": len(record["stows"]), "workers": len(record["workers"])}
        events = {}
        for entry in record["ledger"]:
            events[entry["event"]] = events.get(entry["event"], 0) + 1
        digest = ["- base `{}`".format(record["base"])]
        digest += ["- worker `{}` ({}): {} assignment(s), {} fix round(s)".format(role, w["agent"], len(w["dispatches"]), sum(1 for d in w["dispatches"] if d.get("fix"))) for role, w in record["workers"].items()]
        digest += ["- ledger: " + (", ".join("{} {}".format(n, name) for name, n in sorted(events.items())) or "empty")]
        digest += ["- diagnosis {}: `{}`{}".format(i, d["remedy"], " (bound {})".format(d["bound"]) if "bound" in d else "") for i, d in enumerate(record["diagnoses"], 1)]
        digest += ["- obligations: {} opened, {} resolved".format(len(record["attention"]), sum(1 for e in record["attention"] if e["resolved_at"] is not None))]
        retro_id = "r{}".format(len(record["retros"]) + 1)
        text = "schema_version: {}\n\n# Retrospective {} — task {}\n\n## Digest (computed from the task record)\n\n{}\n\n## Lead's conclusions\n\n{}\n".format(
            RETRO_SCHEMA_VERSION, retro_id, task, "\n".join(digest), conclusions.strip())
        data = text.encode("utf-8")
        directory = self.store.home / task / "retros"
        directory.mkdir(parents=True, exist_ok=True)
        path = directory / (retro_id + ".md")
        try:
            # Exclusive create: a retrospective is never overwritten, even by a concurrent `retro`.
            with open(path, "xb") as handle:
                handle.write(data)
        except FileExistsError:
            raise TeamError("retro_exists", "{} already exists and a retrospective is never overwritten — move it away, then run `team retro` again".format(path)) from None
        record["retros"].append({"id": retro_id, "path": str(path), "sha256": hashlib.sha256(data).hexdigest(), "at": self.now().isoformat(), "covers": covers})
        self.store.save(record)
        return {"task": task, "id": retro_id, "path": str(path), "covers": covers, "retros": len(record["retros"])}

    def retros(self, task, retro_id=None):
        """Every saved retrospective, or one with its text after its hash is checked."""
        record = self.store.load(task)
        if retro_id is None:
            return {"task": task, "retros": [{k: e[k] for k in ("id", "at", "covers", "path")} for e in record["retros"]]}
        entry = next((e for e in record["retros"] if e["id"] == retro_id), None)
        if entry is None:
            raise TeamError("no_retro", "task {} has no retrospective {} — `team retros --task {}` lists them".format(task, retro_id, task))
        try:
            data = Path(entry["path"]).read_bytes()
        except OSError:
            data = None
        if data is None or hashlib.sha256(data).hexdigest() != entry["sha256"]:
            raise TeamError("retro_unverified", "retrospective {} is missing or changed since it was saved — treat nothing in it as recorded".format(retro_id))
        text = data.decode("utf-8", errors="replace")
        if text.splitlines()[:1] != ["schema_version: {}".format(RETRO_SCHEMA_VERSION)]:
            raise TeamError("retro_unverified", "retrospective {} is in a format this plugin does not read — update coding-policy, and treat nothing in it as recorded".format(retro_id))
        return {"task": task, "id": retro_id, "at": entry["at"], "covers": entry["covers"], "text": text}

    @serialized
    def _record(self, task, event, **fields):
        """Note one fact on a freshly read record: the command's own slow work may have outlived the copy it started with."""
        fresh = self.store.load(task)
        if self._note(fresh, event, **fields):
            self.store.save(fresh)

    def ledger(self, task):
        """The round's evidence in order: authority, checks, packages, verdicts and the judge's diagnoses."""
        record = self.store.load(task)
        return {"task": task, "base": record["base"], "entries": record["ledger"],
                "diagnoses": [{"judge": d["judge"], "remedy": d["remedy"], "bound": d.get("bound"), "candidate": d["candidate"], "report": d["report"]} for d in record["diagnoses"]]}

    def suggest(self, task, role, avoid=(), writer=False):
        """Which agent kind should take `role`: the installed kinds the role admits, the least used among the seats now held first.

        Trusts no kind: the developer's kind never reviews, and equally used kinds rotate with the task and role.
        Only live seats count, the queried role's own included: `down --role` forgets a worker, so a closed reviewer's kind is free again."""
        check_name(role, "role")
        for kind in avoid:
            if kind not in AGENTS:
                raise UsageError("--avoid must be one of " + ", ".join(sorted(AGENTS)))
        record = self.store.load(task)
        read_only = not (writer or role == "dev")
        writers = {w["agent"] for w in record["workers"].values() if w.get("branch")}
        seats = {kind: sum(1 for w in record["workers"].values() if w["agent"] == kind) for kind in AGENTS}
        eligible, excluded = [], []
        for kind in sorted(AGENTS):
            if kind in avoid:
                reason = "avoided by the lead"
            elif kind in MODEL_REQUIRED_AGENTS:
                reason = "seated only on request: it needs `--model <provider>/<id>`"
            elif read_only and kind not in READ_ONLY_AGENTS:
                reason = "seats a developer only"
            elif read_only and kind in writers:
                reason = "the developer's kind"
            elif self.which(kind) is None:
                reason = "not installed on PATH"
            else:
                eligible.append(kind)
                continue
            excluded.append({"agent": kind, "reason": reason})
        held = record["workers"].get(role, {}).get("agent")
        if not eligible and held is None:
            raise TeamError("no_agent", "no agent can take {}: {} — report the missing kinds to the operator with their install commands, or drop an `--avoid`".format(role, "; ".join("{} {}".format(e["agent"], e["reason"]) for e in excluded)))
        start = int(hashlib.sha256("{}:{}".format(task, role).encode()).hexdigest(), 16) % len(eligible) if eligible else 0
        ranked = sorted(eligible, key=lambda kind: (seats[kind], (eligible.index(kind) - start) % len(eligible)))
        out = {"task": task, "role": role, "pick": ranked[0] if held is None else held, "seated": held is not None}
        if held is not None:
            # A seated role reconnects only to its own kind: `spawn` refuses another with `role_taken`.
            now = next((e["reason"] for e in excluded if e["agent"] == held), None)
            excluded = [e for e in excluded if e["agent"] != held]
            if held not in ranked:
                ranked.append(held)
            out["note"] = "{} is seated as {}{}; `spawn` reconnects only to it. To change the kind, run `team down --task {} --role {}` (it needs a saved retrospective), then `suggest` again".format(role, held, " ({} now)".format(now) if now else "", task, role)
        out.update({"candidates": [{"agent": kind, "seats": seats[kind]} for kind in ranked], "excluded": excluded})
        return out

    def status(self, task):
        record = self.store.load(task)
        out = {}
        for role, worker in record["workers"].items():
            state = (self.rex.status(record["session"], worker["block"]) or {}).get("state", "unknown")
            last = worker["dispatches"][-1] if worker["dispatches"] else None
            out[role] = {"agent": worker["agent"], "state": state, "delivered": self._delivery(last)[0] if last else None,
                         "check": worker.get("check")}
            if worker.get("branch"):
                out[role]["fix_rounds"] = sum(1 for d in worker["dispatches"] if d.get("fix"))
                out[role]["fix_allowance"] = self._allowance(record)
        diagnoses = [{"judge": d["judge"], "remedy": d["remedy"], "bound": d.get("bound"), "candidate": d["candidate"]} for d in record["diagnoses"]]
        # The smallest number past the recorded diagnoses whose roles no worker holds: a pair left at an earlier candidate is never reused.
        following = len(diagnoses) + 1
        while "judge-{}".format(following) in record["workers"] or "spec-investigator-{}".format(following) in record["workers"]:
            following += 1
        return {"task": task, "session": record["session"], "workers": out, "diagnoses": diagnoses, "retro": self._retro_due(record),
                "next_diagnosis": {"investigator": "spec-investigator-{}".format(following), "judge": "judge-{}".format(following)}}

    @serialized
    def down(self, task, role=None):
        """Close worker tabs and forget the workers. A read-only checkout's
        lifecycle ends here and it is removed; a writer's worktree stays for
        the release. A tab already gone counts as closed."""
        record = self.store.load(task)
        roles = [role] if role else list(record["workers"])
        for name in roles:
            self._worker(record, name)
        uncovered = self._uncovered(record, roles)
        if uncovered:
            raise TeamError("retro_required", "no retrospective saved after the latest assignment of {} — write one with `team retro --task {} --note <file>`, then run `team down` again (a worker that never had an assignment needs none)".format(", ".join(uncovered), task))
        live = self.rex.live_blocks(record["session"])
        repo = Path(record["repo"])
        closed, removed, kept, failed = [], [], [], []
        for name in roles:
            worker = record["workers"][name]
            if worker["block"] in live:
                self.rex.close(record["session"], worker["block"])
            if worker.get("branch") is None and Path(worker["worktree"]).exists():
                # A read-only checkout is disposable by contract; tests may leave
                # untracked output in it, so it is removed with --force — but only
                # once live git confirms it is still this worker's checkout.
                if not detached_at(repo, worker["worktree"], worker["commit"]):
                    failed.append({"role": name, "worktree": worker["worktree"],
                                   "error": "it is no longer this worker's detached checkout at {}".format(worker["commit"])})
                    continue
                try:
                    git(repo, "worktree", "remove", "--force", worker["worktree"])
                except TeamError as exc:
                    # Keep the worker so a later `down` retries the removal.
                    failed.append({"role": name, "worktree": worker["worktree"], "error": exc.message})
                    continue
                removed.append(worker["worktree"])
            elif worker.get("branch") is not None:
                kept.append(worker["worktree"])
            del record["workers"][name]
            self.store.save(record)
            closed.append(name)
        if failed:
            raise TeamError("worktree_remove_failed", "could not remove {} — fix what git names ({}), then run `team down --task {}` again; the worker stays recorded until it succeeds".format(
                ", ".join(f["worktree"] for f in failed), "; ".join(f["error"] for f in failed), task))
        if not record["workers"]:
            self._release_lead(task)
        return {"task": task, "closed": closed, "worktrees_removed": removed, "worktrees_kept": kept}

    def _label(self, record, role, suffix=None):
        """Name the worker's tab `<role> · <agent>[ · <suffix>]` (state-schema.md
        Naming). The label is cosmetic: a failure is reported, never raised."""
        worker = record["workers"][role]
        label = " · ".join([role, worker["agent"]] + ([suffix] if suffix else []))
        try:
            self.rex.set_window_label(record["session"], worker["window"], label)
        except RexError as exc:
            return {"tab_label": None, "tab_label_error": exc.message}
        return {"tab_label": label}

    @staticmethod
    def _worker(record, role):
        worker = record["workers"].get(role)
        if worker is None:
            raise TeamError("no_worker", "task {} has no {} worker — `team spawn --role {}` first".format(record["task"], role, role))
        return worker

    @staticmethod
    def _delivery(dispatch):
        path = Path(dispatch["report"])
        try:
            first = path.read_text().splitlines()[:1]
        except FileNotFoundError:
            return False, "report file missing"
        if first != ["task-nonce: " + dispatch["nonce"]]:
            return False, "report's first line is not this dispatch's nonce"
        return True, "report present with this dispatch's nonce"


class Parser(argparse.ArgumentParser):
    """Usage errors become the JSON envelope, never argparse's text."""

    def error(self, message):
        raise UsageError(message)


def parser():
    p = Parser(prog="team", description="Rex-native team rounds")
    p.add_argument("--rex", default=os.environ.get("REX_TEAM_REX_BIN", "rex"))
    sub = p.add_subparsers(dest="command", required=True, parser_class=Parser)
    up = sub.add_parser("up")
    up.add_argument("--task", required=True)
    up.add_argument("--repo", required=True)
    sp = sub.add_parser("spawn")
    sp.add_argument("--task", required=True)
    sp.add_argument("--role", required=True)
    sp.add_argument("--agent", required=True)
    sp.add_argument("--model")
    sp.add_argument("--effort")
    sp.add_argument("--ref", help="commit the worktree starts from (default: the task base)")
    sp.add_argument("--read-only", action="store_true", help="detached worktree, no branch (reviewers)")
    sp.add_argument("--timeout", type=int, default=READY_TIMEOUT_SEC)
    sp.add_argument("--safe", action="store_true", help="keep the agent's approval prompts (default: allow-all)")
    asg = sub.add_parser("assign")
    asg.add_argument("--task", required=True)
    asg.add_argument("--role", required=True)
    asg.add_argument("--brief", required=True)
    asg.add_argument("--fix", action="store_true", help="count this assignment as one of the writer's fix rounds")
    wt = sub.add_parser("wait")
    wt.add_argument("--task", required=True)
    wt.add_argument("--role", required=True)
    wt.add_argument("--timeout", type=int, default=DEFAULT_WAIT_TIMEOUT_SEC)
    cd = sub.add_parser("candidate")
    cd.add_argument("--task", required=True)
    cd.add_argument("--role", required=True)
    cd.add_argument("--sha", required=True)
    ck = sub.add_parser("check")
    ck.add_argument("--task", required=True)
    ck.add_argument("--role", required=True)
    ck.add_argument("--candidate", required=True)
    ck.add_argument("--run", action="append", required=True, help="a check command, run with `bash -c`; repeat for more")
    ck.add_argument("--timeout", type=int, default=DEFAULT_CHECK_TIMEOUT_SEC, help="seconds per command")
    vd = sub.add_parser("verdict")
    vd.add_argument("--task", required=True)
    vd.add_argument("--role", required=True)
    vd.add_argument("--candidate", required=True)
    dg = sub.add_parser("diagnose")
    dg.add_argument("--task", required=True)
    dg.add_argument("--role", required=True, help="the judge")
    dg.add_argument("--assessment", required=True, help="the investigator role the judge ruled on")
    dg.add_argument("--candidate", required=True)
    at = sub.add_parser("attention")
    at.add_argument("--task", required=True)
    at.add_argument("--all", action="store_true", help="include resolved obligations")
    rs = sub.add_parser("resolve")
    rs.add_argument("--task", required=True)
    rs.add_argument("--id", required=True)
    rs.add_argument("--resolution", required=True)
    sw = sub.add_parser("stow")
    sw.add_argument("--task", required=True)
    sw.add_argument("--note", required=True)
    rm = sub.add_parser("resume")
    rm.add_argument("--task", required=True)
    rm.add_argument("--id")
    su = sub.add_parser("standup")
    su.add_argument("--task", required=True)
    su.add_argument("--ask", action="store_true")
    su.add_argument("--timeout", type=float, default=ASK_TIMEOUT_SEC)
    ro = sub.add_parser("retro")
    ro.add_argument("--task", required=True)
    ro.add_argument("--note", required=True)
    rr = sub.add_parser("retros")
    rr.add_argument("--task", required=True)
    rr.add_argument("--id")
    lg = sub.add_parser("ledger")
    lg.add_argument("--task", required=True)
    pk = sub.add_parser("package")
    pk.add_argument("--task", required=True)
    pk.add_argument("--candidate", required=True)
    au = sub.add_parser("authority")
    au.add_argument("--task", required=True)
    sg = sub.add_parser("suggest")
    sg.add_argument("--task", required=True)
    sg.add_argument("--role", required=True)
    sg.add_argument("--avoid", action="append", default=[])
    sg.add_argument("--writer", action="store_true")
    st = sub.add_parser("status")
    st.add_argument("--task", required=True)
    dn = sub.add_parser("down")
    dn.add_argument("--task", required=True)
    dn.add_argument("--role")
    bd = sub.add_parser("board")
    bd.add_argument("--project", help="a path inside the project's checkout; default every project")
    bd.add_argument("--width", type=int, default=boardmod.DEFAULT_WIDTH, help="terminal cells the markdown may use")
    return p


def board(home, project, width, now):
    """`board` needs no task, no Rex and no lock: it reads the records and writes only its JSON."""
    if not boardmod.MIN_WIDTH <= width <= boardmod.MAX_WIDTH:
        raise UsageError("--width must be {} to {} cells — pass the pane's width, at least {}".format(boardmod.MIN_WIDTH, boardmod.MAX_WIDTH, boardmod.MIN_WIDTH))
    try:
        return boardmod.board(home, invalid, SCHEMA_VERSION, now, project, width)
    except boardmod.BoardError as exc:
        raise TeamError(exc.code, exc.message) from None


def envelope(stream, code, message):
    stream.write(json.dumps({"error": {"code": code, "message": message}}) + "\n")


def main(argv=None, rex=None, stdout=None, stderr=None, env=None, now=utcnow, nonce=None, which=shutil.which):
    stdout = stdout if stdout is not None else sys.stdout
    stderr = stderr if stderr is not None else sys.stderr
    env = os.environ if env is None else env
    try:
        args = parser().parse_args(argv)
    except UsageError as exc:
        envelope(stderr, "usage_error", str(exc))
        return 2
    try:
        if args.command != "board":
            check_name(args.task, "task")
    except UsageError as exc:
        envelope(stderr, "usage_error", str(exc))
        return 2
    home = env.get("REX_TEAM_HOME") or str(Path.home() / ".rex-team")
    # Worker checkouts live under ~/.worktrees/ (rules/agent-team-operation.md Workers).
    warnings = []

    def warn(message):
        # The launcher forwards stderr only on a failure, so a warning on a success also rides in the result.
        warnings.append(message)
        print(message, file=stderr)

    team = Team(rex or Rex(binary=args.rex), Store(home), str(Path(env.get("HOME") or Path.home()) / ".worktrees"), now=now,
                gh_bin=env.get("REX_TEAM_GH_BIN") or "gh", lead_session=env.get("REX_SESSION"), warn=warn, which=which, **({"nonce": nonce} if nonce else {}))
    try:
        if args.command == "board":
            result = board(home, args.project, args.width, now())
        elif args.command == "up":
            result = team.up(args.task, args.repo)
        elif args.command == "spawn":
            result = team.spawn(args.task, args.role, args.agent, args.model, args.effort, args.ref, args.read_only, args.timeout, args.safe)
        elif args.command == "assign":
            result = team.assign(args.task, args.role, args.brief, args.fix)
        elif args.command == "wait":
            result = team.wait(args.task, args.role, args.timeout)
        elif args.command == "status":
            result = team.status(args.task)
        elif args.command == "suggest":
            result = team.suggest(args.task, args.role, args.avoid, args.writer)
        elif args.command == "candidate":
            result = team.candidate(args.task, args.role, args.sha)
        elif args.command == "check":
            # Only check owns these handlers; embedded callers keep theirs afterward.
            handlers = {sig: signal.signal(sig, signal.default_int_handler) for sig in (signal.SIGTERM, signal.SIGHUP)}
            try:
                result = team.check(args.task, args.role, args.candidate, args.run, args.timeout)
            except KeyboardInterrupt:
                raise TeamError("check_interrupted", "check was interrupted without a verdict — stop and report this to the operator before rerunning the check") from None
            finally:
                for sig, handler in handlers.items():
                    signal.signal(sig, handler)
        elif args.command == "verdict":
            result = team.verdict(args.task, args.role, args.candidate)
        elif args.command == "attention":
            result = team.attention(args.task, args.all)
        elif args.command == "resolve":
            result = team.resolve(args.task, args.id, args.resolution)
        elif args.command == "stow":
            result = team.stow(args.task, args.note)
        elif args.command == "resume":
            result = team.resume(args.task, args.id)
        elif args.command == "standup":
            result = team.standup(args.task, ask=args.ask, timeout=args.timeout)
        elif args.command == "retro":
            result = team.retro(args.task, args.note)
        elif args.command == "retros":
            result = team.retros(args.task, args.id)
        elif args.command == "ledger":
            result = team.ledger(args.task)
        elif args.command == "diagnose":
            result = team.diagnose(args.task, args.role, args.assessment, args.candidate)
        elif args.command == "authority":
            result = team.authority(args.task)
        elif args.command == "package":
            result = team.package(args.task, args.candidate)
        else:
            result = team.down(args.task, args.role)
    except UsageError as exc:
        envelope(stderr, "usage_error", str(exc))
        return 2
    except TeamError as exc:
        envelope(stderr, exc.code, exc.message)
        return 1
    except RexError as exc:
        envelope(stderr, "rex_failed", exc.message)
        return 1
    except OSError as exc:
        envelope(stderr, "io_failed", "{} failed: {} — check the paths under REX_TEAM_HOME and the brief".format(type(exc).__name__, exc.strerror or exc))
        return 1
    # outer-boundary-process-contract: the lead and rex-team.sh read a failure
    # only as this JSON envelope on stderr; this emits it with code
    # `internal_error` and no stdout, where a propagating traceback would be
    # unparseable text the lead could misread as a result.
    except Exception as exc:  # noqa: BLE001 — outer-boundary-process-contract
        envelope(stderr, "internal_error", "team failed unexpectedly ({}) — rerun the same command; if it repeats, report it with the command".format(type(exc).__name__))
        return 1
    if warnings:
        result = {**result, "warnings": warnings}
    stdout.write(json.dumps(result) + "\n")
    return 0
