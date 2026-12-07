"""The `board` command: a read-only, per-project snapshot of every Rex team task.

Contract (skills/rex-teamlead/state-schema.md Board, references/board.md):
  input : every regular `$REX_TEAM_HOME/*.json` task record, each project's
          `<main checkout>/.rex-team/board.json` (references/board-settings.md),
          and `git worktree list` of each record's `repo`.
  output: one JSON object, `schema_version` 1, with `projects[]` and a plain-text
          `markdown` projection no wider than `--width` terminal cells.
  errors: `BoardError` for a home that cannot be listed or a `--project` that
          does not resolve; one bad record or settings file degrades its own row
          or project and never fails the board.
  writes: nothing. It never migrates, locks, creates or caches anything; it
          reads no report and runs nothing a record or settings file names.

`team.py` injects its record validator, so this module never imports it.
"""

import datetime as dt
import errno
import json
import os
import re
import stat
import subprocess
import unicodedata
from pathlib import Path

BOARD_SCHEMA_VERSION = 1
SETTINGS_SCHEMA_VERSION = 1
#: A record or settings file larger than this is not read.
RECORD_MAX_BYTES = 16 * 1024 * 1024
SETTINGS_MAX_BYTES = 64 * 1024
#: Seconds one `git worktree list` may take before its repository counts as unresolved.
GIT_TIMEOUT_SEC = 10
DEFAULT_WIDTH = 80
MIN_WIDTH = 40
MAX_WIDTH = 500
SETTINGS_PATH = (".rex-team", "board.json")
STAGES = ("develop", "check", "review", "test", "gate", "needs-human")
DEFAULT_LABELS = {"develop": "Develop", "check": "Check", "review": "Review", "test": "Test", "gate": "Gate", "needs-human": "Needs human"}
UNKNOWN_COLUMN = {"id": "unknown", "label": "Unknown", "includes": ["unknown"]}
MAX_COLUMNS = 6
LABEL_MAX = 80
COLUMN_ID = re.compile(r"[a-z][a-z0-9-]{0,30}")
TASK_NAME = re.compile(r"[a-z][a-z0-9-]{0,30}")
REVIEW_ROLE = re.compile(r"review(-[0-9]+)?")
TEST_ROLE = re.compile(r"test(-[0-9]+)?")
GLYPHS = {"needs-human": "[!]", "develop": "[*]", "check": "[*]", "review": "[*]", "test": "[*]", "gate": "[o]", "unknown": "[?]"}
UNRESOLVED_NAME = "Unknown project"


class BoardError(Exception):
    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


class Unknown(Exception):
    """One record, project or settings file the board cannot use: it becomes an unknown row or a diagnostic."""

    def __init__(self, code, message):
        super().__init__(message)
        self.code = code
        self.message = message


def iso(moment):
    return moment.astimezone(dt.timezone.utc).isoformat()


def parse_utc(text):
    return dt.datetime.fromisoformat(text)


def read_regular(path, limit):
    """The bytes of a regular file at `path`, never through a symlink, a FIFO or a device, at most `limit` bytes."""
    try:
        fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    except FileNotFoundError:
        raise  # the caller decides what a missing file means
    except OSError as exc:
        if exc.errno == errno.ELOOP:
            raise Unknown("symlink", "{} is a symbolic link, which the board never follows — replace it with a regular file".format(path)) from None
        raise Unknown("unreadable", "{} cannot be opened ({}) — check its permissions".format(path, exc.strerror or exc)) from None
    try:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode):
            raise Unknown("not_regular", "{} is not a regular file — replace it with one".format(path))
        if info.st_size > limit:
            raise Unknown("too_large", "{} is larger than {} bytes — the board does not read it".format(path, limit))
        chunks, size = [], 0
        while True:
            chunk = os.read(fd, 1 << 20)
            if not chunk:
                break
            size += len(chunk)
            if size > limit:
                raise Unknown("too_large", "{} is larger than {} bytes — the board does not read it".format(path, limit))
            chunks.append(chunk)
        return b"".join(chunks)
    except OSError as exc:
        raise Unknown("unreadable", "{} cannot be read ({}) — check its permissions".format(path, exc.strerror or exc)) from None
    finally:
        os.close(fd)


def _no_duplicates(pairs):
    seen = set()
    for key, _ in pairs:
        if key in seen:
            raise ValueError("duplicate key {!r}".format(key))
        seen.add(key)
    return dict(pairs)


def _no_constant(name):
    raise ValueError("non-standard number {}".format(name))


def parse_json(data, path, strict_keys):
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        raise Unknown("not_utf8", "{} is not UTF-8 text".format(path)) from None
    try:
        if strict_keys:
            return json.loads(text, object_pairs_hook=_no_duplicates, parse_constant=_no_constant)
        return json.loads(text)
    except (ValueError, RecursionError) as exc:
        raise Unknown("not_json", "{} is not valid JSON ({})".format(path, exc)) from None


def read_record(path, task, validate, current):
    """`(record, None)` for a record of the current version `current`, else `(hint, Unknown)`: `hint` is the parsed object or None."""
    try:
        data = read_regular(path, RECORD_MAX_BYTES)
    except FileNotFoundError:
        return None, Unknown("record_vanished", "{} disappeared while the board read it".format(path))
    except Unknown as problem:
        return None, problem
    try:
        record = parse_json(data, path, strict_keys=True)
    except Unknown as problem:
        return None, Unknown("state_corrupt", problem.message + " — restore it, or remove it and run `team up` again")
    if not isinstance(record, dict):
        return None, Unknown("state_corrupt", "{} is not a JSON object — restore it, or remove it and run `team up` again".format(path))
    version = record.get("schema_version")
    if type(version) is not int:
        return record, Unknown("state_corrupt", "{} has no integer schema_version — restore it, or remove it and run `team up` again".format(path))
    if version > current:
        return record, Unknown("state_newer", "{} has schema_version {}, newer than this plugin reads ({}) — update coding-policy".format(path, version, current))
    if version < 1:
        return record, Unknown("state_corrupt", "{} has schema_version {}, which no writer produced — restore it, or remove it and run `team up` again".format(path, version))
    if version < current:
        # A non-owner reader never migrates: an older record has no usable prior state until its owner upgrades it.
        return record, Unknown("state_older", "{} has schema_version {}, older than the current {} — run `team status --task {}` once so its owner migrates it".format(path, version, current, task))
    try:
        problem = validate(record, current)
    except (TypeError, ValueError, KeyError, AttributeError, RecursionError):
        problem = "its fields are not in the documented shape"
    if problem is None and record.get("task") != task:
        problem = "it records task {!r}".format(record.get("task"))
    if problem:
        return record, Unknown("state_corrupt", "{} is malformed: {} — restore it, or remove it and run `team up` again".format(path, problem))
    return record, None


#: Variables that make git use another repository than the `-C` path names.
GIT_REPOSITORY_VARIABLES = ("GIT_DIR", "GIT_COMMON_DIR", "GIT_WORK_TREE", "GIT_OBJECT_DIRECTORY",
                            "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_INDEX_FILE", "GIT_NAMESPACE")


def git_env():
    """This process's environment for git, without repository selection, with optional locks and prompts off."""
    env = {name: value for name, value in os.environ.items() if name not in GIT_REPOSITORY_VARIABLES}
    return {**env, "GIT_OPTIONAL_LOCKS": "0", "GIT_TERMINAL_PROMPT": "0"}


def run_git(repo, *args):
    try:
        done = subprocess.run(["git", "-C", repo, *args], capture_output=True, check=False, timeout=GIT_TIMEOUT_SEC,
                              env=git_env())
    except subprocess.TimeoutExpired:
        raise Unknown("git_timeout", "git did not list the worktrees of {} within {} s".format(repo, GIT_TIMEOUT_SEC)) from None
    except OSError as exc:
        raise Unknown("git_failed", "git could not run ({})".format(exc.strerror or exc)) from None
    except ValueError:
        # A NUL byte or a lone surrogate cannot become an argument; UnicodeEncodeError is a ValueError.
        raise Unknown("repo_invalid", "the repo path holds a character no path can contain") from None
    if done.returncode != 0:
        raise Unknown("git_failed", "git cannot list the worktrees of {} — the path is gone or is not a repository".format(repo))
    return done.stdout


def main_checkout(repo):
    """The canonical path of the main checkout `repo` belongs to; linked worktrees resolve to their main one."""
    if not isinstance(repo, str) or not os.path.isabs(repo):
        raise Unknown("repo_invalid", "the record's repo is not an absolute path")
    listing = run_git(repo, "worktree", "list", "--porcelain", "-z")
    first = listing.split(b"\0\0", 1)[0].split(b"\0")
    if not first or not first[0].startswith(b"worktree "):
        raise Unknown("git_failed", "git listed no main worktree for {}".format(repo))
    if b"bare" in first[1:]:
        raise Unknown("bare_repository", "{} belongs to a bare repository, which has no main checkout".format(repo))
    path = os.fsdecode(first[0][len(b"worktree "):])
    try:
        return str(Path(path).resolve(strict=True))
    except OSError:
        raise Unknown("repo_missing", "the main checkout {} of {} is gone".format(path, repo)) from None


def load_settings(checkout):
    """`(columns, settings)` for a project: the operator's `.rex-team/board.json` or the defaults, never a partial file."""
    path = os.path.join(checkout, *SETTINGS_PATH)
    directory = os.path.join(checkout, SETTINGS_PATH[0])
    try:
        info = os.lstat(directory)
    except FileNotFoundError:
        return default_columns(), settings_state(path, "default", None, None)
    except OSError as exc:
        return default_columns(), settings_state(path, "invalid", None, Unknown("unreadable", "{} cannot be read ({})".format(directory, exc.strerror or exc)))
    if stat.S_ISLNK(info.st_mode):
        return default_columns(), settings_state(path, "invalid", None, Unknown("symlink", "{} is a symbolic link, which the board never follows — make it a directory".format(directory)))
    if not stat.S_ISDIR(info.st_mode):
        return default_columns(), settings_state(path, "invalid", None, Unknown("not_regular", "{} is not a directory".format(directory)))
    try:
        data = read_regular(path, SETTINGS_MAX_BYTES)
    except FileNotFoundError:
        return default_columns(), settings_state(path, "default", None, None)
    except Unknown as problem:
        return default_columns(), settings_state(path, "invalid", None, problem)
    try:
        settings = parse_json(data, path, strict_keys=True)
    except Unknown as problem:
        return default_columns(), settings_state(path, "invalid", None, problem)
    version = settings.get("schema_version") if isinstance(settings, dict) else None
    version = version if type(version) is int else None
    try:
        columns = validate_settings(settings)
    except Unknown as problem:
        return default_columns(), settings_state(path, "invalid", version, Unknown(problem.code, "{}: {}".format(path, problem.message)))
    return columns + [dict(UNKNOWN_COLUMN, includes=["unknown"])], settings_state(path, "loaded", version, None)


def settings_state(path, status, version, problem):
    return {"path": path, "status": status, "schema_version": version,
            "error": {"code": problem.code, "message": problem.message} if problem else None}


def default_columns():
    return [{"id": stage, "label": DEFAULT_LABELS[stage], "includes": [stage]} for stage in STAGES] + [dict(UNKNOWN_COLUMN, includes=["unknown"])]


def label_ok(label):
    return (isinstance(label, str) and 1 <= len(label) <= LABEL_MAX and label.strip() == label and label
            and not any(unicodedata.category(ch) in ("Cc", "Cf", "Zl", "Zp", "Cs") for ch in label))


def validate_settings(settings):
    """The columns of a version-1 settings object, or Unknown naming the first violation (references/board-settings.md)."""
    if not isinstance(settings, dict):
        raise Unknown("settings_invalid", "the file is not a JSON object")
    version = settings.get("schema_version")
    if type(version) is not int:
        raise Unknown("settings_invalid", "schema_version is missing or not an integer — set it to {}".format(SETTINGS_SCHEMA_VERSION))
    if version > SETTINGS_SCHEMA_VERSION:
        raise Unknown("settings_newer", "schema_version {} is newer than this plugin reads ({}) — update coding-policy or set it to {}".format(version, SETTINGS_SCHEMA_VERSION, SETTINGS_SCHEMA_VERSION))
    if version != SETTINGS_SCHEMA_VERSION:
        raise Unknown("settings_invalid", "schema_version {} was never documented — set it to {}".format(version, SETTINGS_SCHEMA_VERSION))
    if set(settings) != {"schema_version", "stages"}:
        extra = sorted(set(settings) - {"schema_version", "stages"})
        raise Unknown("settings_invalid", "unknown field {}".format(extra[0]) if extra else "field stages is missing")
    stages = settings["stages"]
    if not isinstance(stages, list) or not 1 <= len(stages) <= MAX_COLUMNS:
        raise Unknown("settings_invalid", "stages is not a list of 1 to {} columns".format(MAX_COLUMNS))
    columns, ids, covered = [], set(), []
    for position, column in enumerate(stages, 1):
        if not isinstance(column, dict) or set(column) != {"id", "label", "includes"}:
            raise Unknown("settings_invalid", "column {} is not exactly {{id, label, includes}}".format(position))
        if not isinstance(column["id"], str) or not COLUMN_ID.fullmatch(column["id"]) or column["id"] == "unknown":
            raise Unknown("settings_invalid", "column {} id is not [a-z][a-z0-9-]{{0,30}} other than `unknown`".format(position))
        if column["id"] in ids:
            raise Unknown("settings_invalid", "column id {} repeats".format(column["id"]))
        if not label_ok(column["label"]):
            raise Unknown("settings_invalid", "column {} label is not 1 to {} printable characters without control, format or separator characters".format(column["id"], LABEL_MAX))
        includes = column["includes"]
        if (not isinstance(includes, list) or not includes or any(not isinstance(s, str) or s not in STAGES for s in includes)
                or len(set(includes)) != len(includes)):
            raise Unknown("settings_invalid", "column {} includes is not a non-empty list of distinct stages from {}".format(column["id"], ", ".join(STAGES)))
        ids.add(column["id"])
        covered.extend(includes)
        columns.append({"id": column["id"], "label": column["label"], "includes": list(includes)})
    missing = [s for s in STAGES if s not in covered]
    if missing or len(covered) != len(set(covered)):
        twice = sorted({s for s in covered if covered.count(s) > 1})
        raise Unknown("settings_invalid", "every stage must appear in exactly one column: {}".format(
            "missing " + ", ".join(missing) if missing else "repeated " + ", ".join(twice)))
    return columns


def latest_verdict(ledger, pattern, candidate):
    """The newest ledger verdict entry, by position, from a role matching `pattern` on `candidate`."""
    found = None
    for entry in ledger:
        if entry["event"] == "verdict" and pattern.fullmatch(entry["role"]) and entry["candidate"] == candidate:
            found = entry
    return found


def derive(record):
    """`(stage, stage_at, reason, signals)` of a valid record, from recorded activity only (state-schema.md Board)."""
    writers = {role: w for role, w in record["workers"].items() if w.get("branch")}
    signals = {"check": None, "check_candidate": None, "review": None, "test": None}
    review = test = None
    if len(writers) == 1:
        check = next(iter(writers.values())).get("check")
        if check:
            review = latest_verdict(record["ledger"], REVIEW_ROLE, check["candidate"])
            test = latest_verdict(record["ledger"], TEST_ROLE, check["candidate"])
            signals = {"check": check["verdict"], "check_candidate": check["candidate"],
                       "review": review["verdict"] if review else None, "test": test["verdict"] if test else None}
    open_entries = [e for e in record["attention"] if e["resolved_at"] is None]
    if open_entries:
        latest = max(parse_utc(e["opened_at"]) for e in open_entries)
        kinds = sorted({e["kind"] for e in open_entries})
        return "needs-human", iso(latest), "{} open obligation(s): {}".format(len(open_entries), ", ".join(kinds)), signals
    if not record["workers"]:
        return "unknown", None, "no workers are recorded: the round is closed or has not spawned anyone", signals
    if len(writers) == 1:
        role, writer = next(iter(writers.items()))
        check = writer.get("check")
        last = writer["dispatches"][-1] if writer["dispatches"] else None
        if (check and check["verdict"] == "pass" and review is not None and review["verdict"] == "approve"
                and test is not None and test["verdict"] == "pass"
                and last is not None):
            evidence = (parse_utc(check["checked_at"]), parse_utc(review["at"]), parse_utc(test["at"]))
            # A ledger `at` is the first time of a run of identical entries, never later than the fact: this errs toward no gate.
            if parse_utc(last["sent_at"]) <= min(evidence):
                return "gate", iso(max(evidence)), "{} passed its checks, review approved and tests passed on its candidate".format(role), signals
    observations = []
    for role, worker in sorted(record["workers"].items()):
        if not worker["dispatches"]:
            continue
        sent = parse_utc(worker["dispatches"][-1]["sent_at"])
        if worker.get("branch"):
            observations.append((sent, "develop", "{} was assigned".format(role)))
            check = worker.get("check")
            if check and parse_utc(check["checked_at"]) >= sent:
                observations.append((parse_utc(check["checked_at"]), "check", "{}'s check recorded {}".format(role, check["verdict"])))
        elif REVIEW_ROLE.fullmatch(role):
            observations.append((sent, "review", "{} was assigned".format(role)))
        elif TEST_ROLE.fullmatch(role):
            observations.append((sent, "test", "{} was assigned".format(role)))
        else:
            observations.append((sent, "unknown", "{} was assigned, and its mode is not recorded".format(role)))
    if not observations:
        return "unknown", None, "workers are spawned but none has an assignment", signals
    newest = max(moment for moment, _, _ in observations)
    latest = [(stage, why) for moment, stage, why in observations if moment == newest]
    stages = {stage for stage, _ in latest}
    if len(stages) > 1:
        return "unknown", iso(newest), "activities tie at the same time: {}".format("; ".join(why for _, why in latest)), signals
    stage = stages.pop()
    return stage, iso(newest), "latest recorded activity: {}".format("; ".join(why for _, why in latest)), signals


def task_row(task, record, problem):
    row = {"task": task, "record_schema_version": None, "session": None, "stage": "unknown", "column": "unknown",
           "stage_at": None, "reason": "", "open_attention": None, "check": None, "check_candidate": None,
           "review": None, "test": None, "error": None}
    if problem is not None:
        if isinstance(record, dict) and type(record.get("schema_version")) is int:
            row["record_schema_version"] = record["schema_version"]
        row["reason"] = "the record cannot be read: {}".format(problem.code)
        row["error"] = {"code": problem.code, "message": problem.message}
        return row
    stage, stage_at, reason, signals = derive(record)
    row.update(signals)
    row.update({"record_schema_version": record["schema_version"], "session": record["session"], "stage": stage,
                "stage_at": stage_at, "reason": reason,
                "open_attention": sum(1 for e in record["attention"] if e["resolved_at"] is None)})
    return row


def list_records(home):
    """Sorted `(task, path)` of the direct `*.json` children of `home`; a missing home is empty."""
    try:
        with os.scandir(home) as entries:
            names = sorted(entry.name for entry in entries if entry.name.endswith(".json"))
    except FileNotFoundError:
        return []
    except OSError as exc:
        raise BoardError("board_unreadable", "cannot list REX_TEAM_HOME {} ({}) — check that it is a readable directory".format(home, exc.strerror or exc)) from None
    return [(name[:-len(".json")], os.path.join(home, name)) for name in names]


def collect(home, validate, current, now, project=None):
    """The board object for every task record under `home`, or only `project` plus the unresolved bucket."""
    selected = None
    if project is not None:
        try:
            target = Path(project).absolute()
            # A file names the checkout of the directory that holds it.
            selected = main_checkout(str(target.parent if target.is_file() else target))
        except Unknown as problem:
            raise BoardError("project_unresolved", "--project {} does not resolve to a main checkout: {} — pass a path inside a git checkout".format(project, problem.message)) from None
    resolved = {}
    groups = {}
    for task, path in list_records(home):
        if not TASK_NAME.fullmatch(task):
            record, problem = None, Unknown("name_invalid", "{} is not named <task>.json with a task id [a-z][a-z0-9-]{{0,30}}".format(path))
        else:
            record, problem = read_record(path, task, validate, current)
        repo = record.get("repo") if isinstance(record, dict) else None
        if isinstance(repo, str) and repo not in resolved:
            try:
                resolved[repo] = main_checkout(repo)
            except Unknown:
                resolved[repo] = None
        key = resolved.get(repo) if isinstance(repo, str) else None
        groups.setdefault(key, []).append(task_row(task, record, problem))
    if selected is not None:
        groups = {key: rows for key, rows in groups.items() if key in (selected, None)}
        groups.setdefault(selected, [])
    projects = []
    for key in sorted((k for k in groups if k is not None)) + ([None] if None in groups else []):
        if key is None:
            columns, settings = default_columns(), settings_state(None, "unavailable", None, None)
        else:
            columns, settings = load_settings(key)
        placed = {stage: column["id"] for column in columns for stage in column["includes"]}
        tasks = sorted(groups[key], key=lambda row: row["task"])
        for row in tasks:
            row["column"] = placed.get(row["stage"], "unknown")
        projects.append({"repo": key, "name": os.path.basename(key) if key else UNRESOLVED_NAME,
                         "settings": settings, "columns": columns, "tasks": tasks})
    return {"schema_version": BOARD_SCHEMA_VERSION, "generated_at": iso(now), "projects": projects}


def visible(text):
    """`text` with every character that could steer a terminal shown as a visible escape; backslash doubles."""
    out = []
    for ch in str(text):
        code = ord(ch)
        if ch == "\\":
            out.append("\\\\")
        elif code < 0x20 or 0x7F <= code <= 0x9F or unicodedata.category(ch) in ("Cf", "Zl", "Zp", "Cs", "Co", "Cn"):
            out.append("\\x{:02x}".format(code) if code < 0x100 else "\\u{:04x}".format(code) if code < 0x10000 else "\\U{:08x}".format(code))
        else:
            out.append(ch)
    return "".join(out)


def cell_width(ch):
    if unicodedata.combining(ch):
        return 0
    return 2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1


def cells(text):
    return sum(cell_width(ch) for ch in text)


def chop(text, width):
    """The longest prefix of `text` that fits `width` cells, and the rest."""
    used = 0
    for index, ch in enumerate(text):
        used += cell_width(ch)
        if used > width:
            return text[:index], text[index:]
    return text, ""


def wrap(text, width, indent=""):
    """`text`, escaped, wrapped at spaces to `width` cells; a word longer than a line is split; continuation lines get `indent`."""
    return _wrap(visible(text), width, indent)


def _wrap(text, width, indent):
    lines, current, lead = [], "", ""
    for word in text.split(" "):
        if not word:
            continue
        while True:
            room = width - cells(lead)
            candidate = current + " " + word if current else word
            if cells(candidate) <= room:
                current = candidate
                break
            if current:
                lines.append(lead + current)
                current, lead = "", indent
                continue
            head, word = chop(word, room)
            lines.append(lead + head)
            lead = indent
            if not word:
                break
    if current or not lines:
        lines.append(lead + current)
    return lines


def pair(left, right, width):
    """`left` and `right` on one line when both fit, `right` flush right; otherwise each wrapped on its own lines."""
    left, right = visible(left), visible(right)
    if not right:
        return _wrap(left, width, "  ")
    gap = width - cells(left) - cells(right)
    if gap >= 1:
        return [left + " " * gap + right]
    return _wrap(left, width, "  ") + _wrap(right, width, "  ")


def short_time(stamp):
    return parse_utc(stamp).strftime("%m-%d %H:%MZ") if stamp else "-"


def render_task(row, width, combined=False):
    glyph = "[x]" if row["error"] else GLYPHS[row["stage"]]
    lines = pair("{} {}".format(glyph, row["task"]), short_time(row["stage_at"]) if row["stage_at"] else "", width)
    facts = ["stage:{}".format(row["stage"])] if combined else []
    facts += ["attn:{}".format(row["open_attention"])] if row["stage"] == "needs-human" else []
    facts += ["chk:{}".format(row["check"] or "-"), "rev:{}".format(row["review"] or "-"), "test:{}".format(row["test"] or "-")]
    detail = [] if row["error"] else wrap(" ".join(facts), width - 4)
    if row["stage"] in ("unknown", "needs-human"):
        detail += wrap(row["reason"], width - 4, "  ")
    if row["error"]:
        detail += wrap(row["error"]["message"], width - 4, "  ")
    return lines + ["    " + line for line in detail]


def render_project(project, generated_at, width):
    lines = pair("BOARD {}".format(project["name"]), parse_utc(generated_at).strftime("%Y-%m-%d %H:%M:%SZ"), width)
    if project["repo"]:
        lines += wrap(project["repo"], width, "  ")
    settings = project["settings"]
    if settings["status"] == "invalid":
        lines += wrap("[x] SETTINGS INVALID, defaults shown: {}".format(settings["error"]["message"]), width, "    ")
    else:
        lines += wrap("settings: {}".format(settings["status"]), width, "  ")
    lines += wrap("from recorded activity, not live state", width)
    human = [row["task"] for row in project["tasks"] if row["stage"] == "needs-human"]
    if human:
        lines += wrap("! {} need(s) a human: {}".format(len(human), ", ".join(human)), width, "  ")
    lines.append("=" * width)
    empty = []
    for column in project["columns"]:
        rows = [row for row in project["tasks"] if row["column"] == column["id"]]
        if not rows:
            empty.append(column["label"])
            continue
        lines += wrap("{} ({})".format(column["label"].upper(), len(rows)), width, "  ")
        for row in rows:
            lines += render_task(row, width, len(column["includes"]) > 1)
        lines.append("-" * width)
    if not project["tasks"]:
        lines += wrap("No task records for this project.", width)
    if empty:
        lines += wrap("Empty: {}".format(", ".join(empty)), width, "  ")
    return lines


def render(board, width):
    """The board as plain fixed-width text, no line wider than `width` cells; every dynamic value escaped."""
    if not board["projects"]:
        return "\n".join(pair("BOARD", parse_utc(board["generated_at"]).strftime("%Y-%m-%d %H:%M:%SZ"), width)
                         + wrap("No Rex team task records found.", width))
    blocks = [render_project(project, board["generated_at"], width) for project in board["projects"]]
    return "\n\n".join("\n".join(block) for block in blocks)


def board(home, validate, current, now, project=None, width=DEFAULT_WIDTH):
    result = collect(home, validate, current, now, project)
    result["markdown"] = render(result, width)
    return result
