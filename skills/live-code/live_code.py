#!/usr/bin/env python3
"""Replay a trusted, committed demo in a fresh local workspace.

Usage:
  live_code.py rehearse   DEMO_DIR [--manifest FILE] [--slot-minutes N] [--keep] [RUN]
  live_code.py checkpoint DEMO_DIR STEP [RUN]
  live_code.py rescue     DEMO_DIR STEP [--into DIR] [RUN]

RUN is one of:
  --confirm VALUE  run only what an earlier preview listed. VALUE is that
                   preview's "confirm" field. A different commit, manifest,
                   action or step is refused before any demo command runs.
  --trust          run the demo as it is now, without a preview
Without RUN the commands are listed and nothing runs.

STEP is a step name or number. DEMO_DIR is a folder in a local Git repository.
The demo.yaml fields and checkpoint format are in references/guide.md.

Each action checks out a commit into a new repository with no remote, runs
setup, then runs the steps in order and looks for each step's expected text.
  rehearse    replays every step, resets, then replays and resets again
  checkpoint  replays through STEP, resets, then saves the commit under
              refs/live-code/ in the source repository
  rescue      replays a saved checkpoint in a new folder and keeps it

Demo commands run as the current user with full access. Git isolation is not a
sandbox.

Stdout: one JSON object with "status", except for argument errors. Demo output
and environment values are never printed.
Stderr: usage, or what to do next when the status is not a success.
Exit: 0 passed or ready; 1 a check, command or expected result failed;
      2 usage, demo.yaml or Git error; 3 preview only; 130 interrupted.
Writes: temporary or rescue folders outside the source work tree. Only
        checkpoint writes to the source repository, and only its own refs.
"""
import argparse
from collections.abc import Iterator
from contextlib import contextmanager
from dataclasses import dataclass
import hashlib
import json
import math
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from types import FrameType
from typing import IO

SCHEMA_VERSION = 1
MANIFEST = "demo.yaml"
REFS = "refs/live-code"
DEFAULT_TIMEOUT = 120
MAX_TIMEOUT = 1800
MAX_STEPS = 50
GIT_TIMEOUT = 300
STOP_GRACE = 2
STOP_POLL = 0.02
READ_BYTES = 65536
# From `git rev-parse --local-env-vars`. An inherited GIT_DIR would aim a demo's git at the source.
GIT_LOCAL_ENV = frozenset((
    "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT",
    "GIT_OBJECT_DIRECTORY", "GIT_DIR", "GIT_WORK_TREE", "GIT_IMPLICIT_WORK_TREE", "GIT_GRAFT_FILE",
    "GIT_INDEX_FILE", "GIT_NO_REPLACE_OBJECTS", "GIT_REPLACE_REF_BASE", "GIT_PREFIX",
    "GIT_SHALLOW_FILE", "GIT_COMMON_DIR"))

STEP_NAME = re.compile(r"[a-z][a-z0-9-]{0,39}")
COMMAND_NAME = re.compile(r"[A-Za-z0-9_][A-Za-z0-9._+-]*")
ENV_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
FULL_COMMIT = re.compile(r"[0-9a-f]{40}|[0-9a-f]{64}")

Report = dict[str, object]


class LiveCodeError(Exception):
    """The request cannot run as given."""


@dataclass(frozen=True)
class Step:
    number: int
    name: str
    run: str
    expect: str
    commit: str | None

    @property
    def label(self) -> str:
        return f"Step {self.number} ({self.name})"


@dataclass(frozen=True)
class Demo:
    requires: list[str]
    env: list[str]
    setup: str | None
    reset: str
    timeout: int
    steps: list[Step]


@dataclass(frozen=True)
class Source:
    top: Path
    prefix: str
    head: str

    @property
    def refs(self) -> str:
        key = hashlib.sha256(os.fsencode(self.prefix)).hexdigest()[:12]
        return f"{REFS}/{key}"


@dataclass(frozen=True)
class Checkpoint:
    ref: str
    number: int
    name: str
    commit: str


def unique_fields(pairs: list[tuple[str, object]]) -> dict[str, object]:
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise LiveCodeError(f"{MANIFEST} repeats a field. Keep one of each.")
    return fields


def fields_of(value: object, where: str, required: set[str], optional: set[str]) -> dict[str, object]:
    if not isinstance(value, dict):
        raise LiveCodeError(f"{where} must be an object.")
    if missing := sorted(required - value.keys()):
        raise LiveCodeError(f"{where} needs {', '.join(missing)}.")
    if value.keys() - required - optional:
        raise LiveCodeError(f"{where} has an unknown field. Use only {', '.join(sorted(required | optional))}.")
    return value


def text_of(value: object, where: str) -> str:
    if not isinstance(value, str) or not value.strip() or "\0" in value:
        raise LiveCodeError(f"{where} must be non-empty text.")
    try:
        value.encode()
    except UnicodeEncodeError as exc:
        raise LiveCodeError(f"{where} must be valid UTF-8.") from exc
    return value


def names_of(value: object, where: str, pattern: re.Pattern[str]) -> list[str]:
    if not isinstance(value, list) or not all(isinstance(v, str) and pattern.fullmatch(v) for v in value):
        raise LiveCodeError(f"{where} must be a list of names only. Never put values here.")
    return value


def parse_step(value: object, number: int) -> Step:
    where = f"{MANIFEST} step {number}"
    fields = fields_of(value, where, {"name", "run", "expect"}, {"commit"})
    name = text_of(fields["name"], f"{where} name")
    if not STEP_NAME.fullmatch(name):
        raise LiveCodeError(f"{where} name must start with a letter and use only a-z, 0-9 and hyphens.")
    commit = fields.get("commit")
    if commit is not None and not (isinstance(commit, str) and FULL_COMMIT.fullmatch(commit)):
        raise LiveCodeError(f"{where} commit must be a full commit ID. Get it with git rev-parse.")
    return Step(number, name, text_of(fields["run"], f"{where} run"),
                text_of(fields["expect"], f"{where} expect"), commit)


def parse_demo(text: str) -> Demo:
    if "\t" in text:
        raise LiveCodeError(f"{MANIFEST} contains a tab. Indent with spaces.")
    try:
        data = json.loads(text, object_pairs_hook=unique_fields)
    except json.JSONDecodeError as exc:
        raise LiveCodeError(f"{MANIFEST} line {exc.lineno} is not JSON syntax. "
                            "Write it like examples/hello/demo.yaml.") from exc
    except (RecursionError, ValueError) as exc:
        # ValueError: Python limits the digits it converts to an integer.
        raise LiveCodeError(f"{MANIFEST} is nested too deeply or has a number that is too long. "
                            "Write it like examples/hello/demo.yaml.") from exc
    if isinstance(data, dict) and (type(data.get("schema_version")) is not int
                                   or data["schema_version"] != SCHEMA_VERSION):
        raise LiveCodeError(f'{MANIFEST} needs "schema_version": {SCHEMA_VERSION}. '
                            "Update the skill if the demo uses a newer one.")
    fields = fields_of(data, MANIFEST, {"schema_version", "reset", "steps"},
                       {"requires", "env", "setup", "timeout_seconds"})
    raw_steps = fields["steps"]
    if not isinstance(raw_steps, list) or not 1 <= len(raw_steps) <= MAX_STEPS:
        raise LiveCodeError(f"{MANIFEST} steps must list 1 to {MAX_STEPS} steps.")
    steps = [parse_step(raw, number) for number, raw in enumerate(raw_steps, 1)]
    if len({s.name for s in steps}) != len(steps):
        raise LiveCodeError(f"{MANIFEST} repeats a step name. Give each step its own name.")
    timeout = fields.get("timeout_seconds", DEFAULT_TIMEOUT)
    if type(timeout) is not int or not 1 <= timeout <= MAX_TIMEOUT:
        raise LiveCodeError(f"{MANIFEST} timeout_seconds must be a whole number from 1 to {MAX_TIMEOUT}.")
    return Demo(
        requires=names_of(fields.get("requires", []), f"{MANIFEST} requires", COMMAND_NAME),
        env=names_of(fields.get("env", []), f"{MANIFEST} env", ENV_NAME),
        setup=text_of(fields["setup"], f"{MANIFEST} setup") if "setup" in fields else None,
        reset=text_of(fields["reset"], f"{MANIFEST} reset"), timeout=timeout, steps=steps)


def find_step(demo: Demo, wanted: str) -> Step:
    for step in demo.steps:
        if wanted in (step.name, str(step.number)):
            return step
    raise LiveCodeError("No such step. Choose from: " + ", ".join(f"{s.number} {s.name}" for s in demo.steps) + ".")


def git(*args: str, cwd: Path, stdin: str = "") -> str:
    env = dict(command_env(cwd), GIT_OPTIONAL_LOCKS="0", GIT_TERMINAL_PROMPT="0", GIT_NO_LAZY_FETCH="1",
               GIT_LFS_SKIP_SMUDGE="1")
    try:
        done = subprocess.run(
            ["git", "-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false", "-c", "gc.auto=0",
             "-c", "maintenance.auto=false", "-c", "protocol.allow=never", "-c", "protocol.file.allow=always",
             "-c", "submodule.recurse=false", "-c", "advice.detachedHead=false", *args],
            cwd=cwd, env=env, input=stdin, capture_output=True, text=True, encoding="utf-8",
            errors="surrogateescape", timeout=GIT_TIMEOUT)
    except FileNotFoundError as exc:
        raise LiveCodeError("Git was not found. Install Git and run again.") from exc
    except subprocess.TimeoutExpired as exc:
        raise LiveCodeError(f"git {args[0]} took longer than {GIT_TIMEOUT} s. Check the repository's disk.") from exc
    if done.returncode:
        detail = (done.stderr.strip().splitlines() or ["no message"])[-1]
        raise LiveCodeError(f"git {args[0]} failed: {detail}")
    return done.stdout


def locate(folder: str) -> Source:
    path = Path(folder)
    if not path.is_dir():
        raise LiveCodeError("DEMO_DIR must be a local folder. Clone a remote demo and review it first.")
    top = git("rev-parse", "--show-toplevel", cwd=path).removesuffix("\n")
    prefix = git("rev-parse", "--show-prefix", cwd=path).removesuffix("\n")
    return Source(Path(top).resolve(), prefix, git("rev-parse", "--verify", "HEAD^{commit}", cwd=path).strip())


def committed_manifest(source: Source, commit: str) -> str:
    name = source.prefix + MANIFEST
    if not git("ls-tree", "--full-tree", "--name-only", commit, "--", name, cwd=source.top):
        raise LiveCodeError(f"No committed {MANIFEST} in DEMO_DIR. Commit one, or rehearse the README "
                            "commands from a file outside the project with --manifest FILE.")
    return git("cat-file", "blob", f"{commit}:{name}", cwd=source.top)


def check_step_commits(source: Source, base: str, steps: list[Step]) -> None:
    known = set(git("rev-list", base, cwd=source.top).split()) if any(s.commit for s in steps) else set()
    for step in steps:
        if step.commit and step.commit not in known:
            raise LiveCodeError(f"{step.label} must use a commit from the history of {base[:12]}.")


def check_out(source: Source, base: str, workspace: Path) -> None:
    objects = git("rev-parse", "--show-object-format", cwd=source.top).strip()
    git("init", "-q", "--template=", f"--object-format={objects}", cwd=workspace)
    git("fetch", "-q", "--no-tags", "--update-shallow", str(source.top), base, cwd=workspace)
    git("checkout", "-q", "--detach", base, cwd=workspace)


def saved_checkpoints(source: Source) -> list[Checkpoint]:
    listing = git("for-each-ref", "--format=%(refname) %(objectname)", f"{source.refs}/", cwd=source.top)
    saved = []
    for line in listing.splitlines():
        ref, commit = line.split(" ")
        number, _, name = ref.rpartition("/")[2].partition("-")
        if number.isdecimal() and STEP_NAME.fullmatch(name):
            saved.append(Checkpoint(ref, int(number), name, commit))
    return sorted(saved, key=lambda c: c.number)


def save_checkpoint(source: Source, step: Step) -> tuple[str, list[Checkpoint]]:
    """Point the step's ref at the verified commit. Returns the ref and what it replaced."""
    ref = f"{source.refs}/{step.number}-{step.name}"
    old = [c for c in saved_checkpoints(source) if c.number == step.number or c.name == step.name]
    changes = [f"delete {c.ref} {c.commit}" for c in old if c.ref != ref]
    current = next((c.commit for c in old if c.ref == ref), "0" * len(source.head))
    changes.append(f"update {ref} {source.head} {current}")
    git("update-ref", "--stdin", cwd=source.top, stdin="\n".join(["start", *changes, "commit", ""]))
    return ref, [c for c in old if c.ref != ref or c.commit != source.head]


def command_env(cwd: Path) -> dict[str, str]:
    """The presenter's environment, without a Git repository override or uv's own Python."""
    env = {k: v for k, v in os.environ.items() if k not in GIT_LOCAL_ENV}
    first, _, rest = env.get("PATH", "").partition(os.pathsep)
    # uv puts its interpreter first on PATH, which would change the demo's python3.
    if "UV" in env and rest and Path(first).resolve() == Path(sys.executable).resolve().parent:
        env["PATH"] = rest
    env["PWD"] = str(cwd)
    return env


def scan(stream: IO[bytes], wanted: bytes, found: threading.Event) -> None:
    """Drain a command's output, keeping only enough to match text split across reads."""
    tail = b""
    while chunk := os.read(stream.fileno(), READ_BYTES):
        if not wanted or found.is_set():
            continue
        tail += chunk
        if wanted in tail:
            found.set()
        tail = tail[-len(wanted):]


def signal_group(proc: subprocess.Popen[bytes], sig: int) -> bool:
    """Signal the command's process group. Returns False when no running process is left in it."""
    try:
        os.killpg(proc.pid, sig)
    except (ProcessLookupError, PermissionError):
        # macOS reports EPERM when only finished processes remain in the group.
        return False
    return True


def stop_group(proc: subprocess.Popen[bytes]) -> None:
    """Give the whole group up to STOP_GRACE to finish after SIGTERM, then kill what is left."""
    running = True
    try:
        running = signal_group(proc, signal.SIGTERM)
        give_up = time.monotonic() + STOP_GRACE
        while running and time.monotonic() < give_up:
            time.sleep(STOP_POLL)
            # Linux counts a finished shell as part of the group until it is reaped.
            proc.poll()
            running = signal_group(proc, 0)
    finally:
        # Also reached when the presenter interrupts the grace period.
        if running:
            signal_group(proc, signal.SIGKILL)
    try:
        proc.wait(timeout=STOP_GRACE)
    except subprocess.TimeoutExpired:
        print(f"live-code: process {proc.pid} did not stop. Stop it by hand.", file=sys.stderr)


def run_command(label: str, command: str, cwd: Path, limit: int, expect: str = "") -> tuple[Report, str | None]:
    """Run one command. Returns its measured record and a failure message without its output."""
    if not cwd.is_dir():
        return {"status": "failed"}, f"{label} has no demo folder at its commit"
    found = threading.Event()
    started = time.monotonic()
    proc = subprocess.Popen(["/bin/sh", "-c", command], cwd=cwd, env=command_env(cwd), stdin=subprocess.DEVNULL,
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    assert proc.stdout is not None
    reader = threading.Thread(target=scan, args=(proc.stdout, expect.encode(), found), daemon=True)
    timed_out = False
    try:
        reader.start()
        proc.wait(timeout=limit)
    except subprocess.TimeoutExpired:
        timed_out = True
    finally:
        seconds = round(time.monotonic() - started, 2)
        stop_group(proc)
    reader.join(STOP_GRACE)
    if not reader.is_alive():
        proc.stdout.close()
    if timed_out:
        return {"status": "timed-out", "seconds": seconds}, f"{label} was stopped after {limit} s"
    if proc.returncode:
        return ({"status": "failed", "seconds": seconds, "exit_code": proc.returncode},
                f"{label} exited {proc.returncode}")
    if expect and not found.is_set():
        return {"status": "unexpected-output", "seconds": seconds}, f"{label} finished without its expected text"
    return {"status": "passed", "seconds": seconds}, None


class Replay:
    """One demo in one workspace. The caller owns the workspace folder."""

    def __init__(self, source: Source, demo: Demo, base: str, workspace: Path) -> None:
        self.demo, self.base, self.workspace = demo, base, workspace
        self.folder = workspace / source.prefix
        self.needs_reset = False

    def _switch(self, commit: str, label: str) -> str | None:
        try:
            git("checkout", "-q", "--detach", commit, cwd=self.workspace)
        except LiveCodeError:
            return f"{label} could not switch to its commit. Have earlier steps change only ignored files"
        return None

    def play(self, last: int) -> tuple[Report | None, list[Report], str | None]:
        """Run setup and steps 1 to last. Returns both records and the first failure."""
        startup, records = None, [
            Report(number=s.number, name=s.name, status="not-run") for s in self.demo.steps[:last]]
        if problem := self._switch(self.base, "Setup"):
            return startup, records, problem
        self.needs_reset = True
        if self.demo.setup:
            startup, problem = run_command("Setup", self.demo.setup, self.folder, self.demo.timeout)
            if problem:
                return startup, records, problem
        for step, record in zip(self.demo.steps[:last], records):
            if step.commit and (problem := self._switch(step.commit, step.label)):
                record["status"] = "failed"
                return startup, records, problem
            result, problem = run_command(step.label, step.run, self.folder, self.demo.timeout, step.expect)
            record.update(result)
            if problem:
                return startup, records, problem
        return startup, records, None

    def reset(self) -> tuple[Report, str | None]:
        self.needs_reset = False
        if problem := self._switch(self.base, "Reset"):
            return Report(status="failed"), problem
        return run_command("Reset", self.demo.reset, self.folder, self.demo.timeout)


@contextmanager
def temporary_replay(source: Source, demo: Demo, keep: bool = False) -> Iterator[Replay]:
    """Reset a run that stopped early, then remove its workspace unless asked to keep it."""
    parent = Path(tempfile.gettempdir()).resolve()
    require_outside(source, parent)
    workspace = Path(tempfile.mkdtemp(prefix="live-code-", dir=parent))
    try:
        check_out(source, source.head, workspace)
        replay = Replay(source, demo, source.head, workspace)
        try:
            yield replay
        finally:
            if replay.needs_reset:
                _, problem = replay.reset()
                if problem:
                    print(f"live-code: {problem}. Reset shared resources by hand.", file=sys.stderr)
    finally:
        if not keep:
            try:
                shutil.rmtree(workspace)
            except OSError:
                print(f"live-code: remove {workspace} by hand.", file=sys.stderr)


def require_outside(source: Source, folder: Path) -> None:
    if folder.resolve().is_relative_to(source.top):
        raise LiveCodeError("The workspace must be outside the source repository. Choose another folder or TMPDIR.")


def check_needs(demo: Demo) -> tuple[list[Report], str | None]:
    path = command_env(Path.cwd()).get("PATH")
    checks = [Report(kind="command", name=n, found=shutil.which(n, path=path) is not None) for n in demo.requires]
    checks += [Report(kind="environment", name=n, found=bool(os.environ.get(n))) for n in demo.env]
    missing = [f"{c['name']} ({c['kind']})" for c in checks if not c["found"]]
    return checks, f"Missing {', '.join(missing)}. Nothing ran" if missing else None


def preview(demo: Demo, last: int, resets: bool) -> list[Report]:
    commands = [Report(when="setup", run=demo.setup)] if demo.setup else []
    for step in demo.steps[:last]:
        commands.append(Report(when=f"step {step.number} ({step.name})", run=step.run))
        if step.commit:
            commands[-1]["commit"] = step.commit
    return commands + ([Report(when="reset", run=demo.reset)] if resets else [])


def confirmation(source: Source, action: str, commit: str, step: Step, manifest: str) -> str:
    """Identify what a preview listed. The commit covers every committed file the commands use."""
    listed = json.dumps([action, commit, source.prefix, step.number, manifest])
    return hashlib.sha256(listed.encode()).hexdigest()


def seconds_of(record: Report | None) -> float:
    value = record.get("seconds", 0.0) if record else 0.0
    return value if isinstance(value, float) else 0.0


def rehearse(source: Source, demo: Demo, slot: float | None, keep: bool, report: Report) -> str | None:
    changed = git("status", "--porcelain", "--untracked-files=all", cwd=source.top)
    report["uncommitted_files_left_out"] = len(changed.splitlines())
    last = len(demo.steps)
    with temporary_replay(source, demo, keep) as replay:
        if keep:
            report.update(workspace=str(replay.workspace), demo_folder=str(replay.folder))
        startup, steps, problem = replay.play(last)
        report.update(startup=startup, steps=steps)
        if problem:
            return problem
        timed = [Report(name="setup", seconds=seconds_of(startup))] if startup else []
        timed += [Report(name=s["name"], seconds=seconds_of(s)) for s in steps]
        measured = round(sum(seconds_of(t) for t in timed), 2)
        report.update(measured_seconds=measured, slowest=max(timed, key=seconds_of))
        report["reset"], problem = replay.reset()
        if problem:
            return problem
        startup, steps, problem = replay.play(last)
        again = Report(status="failed" if problem else "passed",
                       seconds=round(sum(map(seconds_of, [startup, *steps])), 2))
        report["replay_after_reset"] = again
        if problem:
            return f"{problem} after reset. Check that reset removes all demo state"
        _, problem = replay.reset()
        if problem:
            return f"{problem} the second time"
    if slot is not None:
        report.update(slot_seconds=slot * 60, margin_seconds=round(slot * 60 - measured, 2))
    return None


def checkpoint(source: Source, demo: Demo, step: Step, report: Report) -> str | None:
    with temporary_replay(source, demo) as replay:
        _, report["steps"], problem = replay.play(step.number)
        if not problem:
            _, problem = replay.reset()
    if problem:
        return f"{problem}. The checkpoint was not saved"
    report["ref"], replaced = save_checkpoint(source, step)
    report["replaced"] = [Report(number=c.number, name=c.name, commit=c.commit) for c in replaced]
    return None


def rescue_folder(source: Source, step: Step, into: str | None) -> Path:
    base = source.top.with_name(f"{source.top.name}-rescue-{step.name}")
    choices = [Path(into).absolute()] if into else [
        base, *(base.with_name(f"{base.name}-{n}") for n in range(2, 100))]
    for folder in choices:
        require_outside(source, folder)
        try:
            folder.mkdir(mode=0o700)
            return folder.resolve()
        except FileExistsError:
            continue
        except OSError as exc:
            raise LiveCodeError(f"Cannot create {folder}: {exc.strerror}. Choose one with --into DIR.") from exc
    raise LiveCodeError(f"{choices[-1]} already exists. Choose a new folder with --into DIR.")


def rescue(source: Source, demo: Demo, saved: Checkpoint, into: str | None, report: Report) -> str | None:
    step = demo.steps[saved.number - 1]
    workspace = rescue_folder(source, step, into)
    try:
        check_out(source, saved.commit, workspace)
    except LiveCodeError:
        shutil.rmtree(workspace)
        raise
    replay = Replay(source, demo, saved.commit, workspace)
    report.update(workspace=str(workspace), demo_folder=str(replay.folder))
    _, report["steps"], problem = replay.play(step.number)
    if problem:
        return f"{problem}. The new folder is not ready"
    following = demo.steps[step.number:step.number + 1]
    report["continue_with"] = Report(number=following[0].number, name=following[0].name) if following else None
    return None


def find_checkpoint(source: Source, wanted: str) -> Checkpoint:
    saved = saved_checkpoints(source)
    for item in saved:
        if wanted in (item.name, str(item.number)):
            return item
    ready = ", ".join(f"{c.number} {c.name}" for c in saved) or "none"
    raise LiveCodeError(f"No such checkpoint. Ready: {ready}. Prepare one with the checkpoint action.")


def act(args: argparse.Namespace, report: Report) -> int:
    source = locate(args.demo_dir)
    base, saved = source.head, None
    if args.action == "rescue":
        saved = find_checkpoint(source, args.step)
        base = saved.commit
    if args.action == "rehearse" and args.manifest:
        try:
            manifest = Path(args.manifest).read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError) as exc:
            raise LiveCodeError("Cannot read the --manifest file. Check its path and encoding.") from exc
    else:
        manifest = committed_manifest(source, base)
    demo = parse_demo(manifest)
    step = demo.steps[-1] if args.action == "rehearse" else find_step(demo, saved.name if saved else args.step)
    if saved and step.number != saved.number:
        raise LiveCodeError("This checkpoint does not match its commit. Prepare it again.")
    check_step_commits(source, base, demo.steps[:step.number])
    report["commit"] = base
    if args.action != "rehearse":
        report.update(number=step.number, name=step.name)
    confirm = confirmation(source, args.action, base, step, manifest)
    if args.confirm and args.confirm != confirm:
        raise LiveCodeError("This is not what the preview listed. Nothing ran. Preview it again and confirm the result.")
    if not (args.trust or args.confirm):
        report.update(status="preview", confirm=confirm, commands=preview(demo, step.number, saved is None))
        print("live-code: nothing ran. Review the commands, then repeat with --confirm and the confirm value, "
              "or with --trust to run the demo as it is then.", file=sys.stderr)
        return 3
    report["checks"], problem = check_needs(demo)
    hint = "Install or set what is missing" if problem else "Run the command off-screen to see its output"
    if not problem:
        if args.action == "rehearse":
            problem = rehearse(source, demo, args.slot_minutes, args.keep, report)
        elif saved:
            problem = rescue(source, demo, saved, args.into, report)
        else:
            problem = checkpoint(source, demo, step, report)
    if problem:
        report.update(status="failed", error=f"{problem}.")
        print(f"live-code: {problem}. {hint}.", file=sys.stderr)
        return 1
    report["status"] = "passed" if args.action == "rehearse" else "ready"
    return 0


def minutes(text: str) -> float:
    value = float(text)
    if not (math.isfinite(value * 60) and value > 0):
        raise ValueError
    return value


def parse_args(argv: list[str]) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Replay a trusted, committed demo in a fresh local workspace.")
    actions = parser.add_subparsers(dest="action", required=True)
    for name in ("rehearse", "checkpoint", "rescue"):
        action = actions.add_parser(name)
        action.add_argument("demo_dir", metavar="DEMO_DIR")
        if name != "rehearse":
            action.add_argument("step", metavar="STEP", help="step name or number")
        run = action.add_mutually_exclusive_group()
        run.add_argument("--confirm", metavar="VALUE", help="run as you what a preview listed, if nothing changed")
        run.add_argument("--trust", action="store_true", help="run the demo's current commands as you")
        if name == "rehearse":
            action.add_argument("--manifest", metavar="FILE", help=f"use this file instead of a committed {MANIFEST}")
            action.add_argument("--slot-minutes", type=minutes, metavar="N")
            action.add_argument("--keep", action="store_true", help="keep the workspace")
        if name == "rescue":
            action.add_argument("--into", metavar="DIR", help="new folder to create")
    return parser.parse_args(argv)


def interrupt(_signum: int, _frame: FrameType | None) -> None:
    raise KeyboardInterrupt


def main(argv: list[str]) -> int:
    args = parse_args(argv)
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, interrupt)
    report = Report(action=args.action, status="error")
    try:
        code = act(args, report)
    except LiveCodeError as exc:
        report.update(error=str(exc))
        print(f"live-code: {exc}", file=sys.stderr)
        code = 2
    except KeyboardInterrupt:
        report.update(status="interrupted")
        print("live-code: interrupted. Run it again for a complete result.", file=sys.stderr)
        code = 130
    print(json.dumps(report, indent=2))
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
