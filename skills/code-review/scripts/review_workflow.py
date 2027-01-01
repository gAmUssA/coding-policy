#!/usr/bin/env python3
"""Prepare and select findings for code-review. Python 3.11+, standard library.

plan [LEVEL] [TARGET] [FLAGS] reads Git metadata, the trusted root REVIEW.md
and the first 8 KiB of eligible local files to detect binary data.
select reads a JSON object from stdin. It can build a GitHub COMMENT payload.
Both emit one JSON object to stdout. No network, writes, model calls or posting.
Exit 0 on success, 1 for unavailable evidence or invalid data, 2 for usage.
Adapted from Eric Amodio's code-review skill. See ../NOTICE.md.
"""

import argparse
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

CAPS = {"low": 4, "medium": 10, "high": 10, "xhigh": 15, "max": 15}
CATEGORIES = ("security", "correctness", "review-md", "altitude", "efficiency",
              "simplification", "reuse", "conventions")
SEVERITIES = ("important", "pre_existing", "nit")
PROTECTED = {"security", "review-md"}
RULE_BUDGET = 150 * 1024
INCLUDE_LIMIT = 8
GROUP_SIZE = 15
NOISE_DIRS = {"vendor", "third_party", "node_modules", "dist", "build", "__pycache__", ".next"}
NOISE_NAMES = {"package-lock.json", "pnpm-lock.yaml", "bun.lockb", "go.sum", "cargo.lock"}
NOISE_SUFFIXES = (".lock", ".min.js", ".min.css", ".snap", ".pb.go", "_pb2.py", "_pb2_grpc.py",
                  ".generated.ts", ".generated.js", ".generated.py", ".generated.go", ".gen.go",
                  ".gen.ts", ".jpg", ".jpeg", ".png", ".ico", ".gif", ".webp", ".pdf", ".gz",
                  ".zip", ".tar", ".pyc", ".wasm", ".jar", ".so", ".dll", ".woff", ".woff2",
                  ".exe", ".db", ".sqlite", ".mp3", ".mp4", ".mov", ".wav", ".bin")


def git(*args: str, optional: bool = False) -> bytes:
    env = dict(os.environ, GIT_OPTIONAL_LOCKS="0", GIT_NO_LAZY_FETCH="1", GIT_NO_REPLACE_OBJECTS="1")
    proc = subprocess.run(["git", "-c", "core.fsmonitor=false", *args], env=env, capture_output=True,
                          stdin=subprocess.DEVNULL, timeout=60, check=False)
    if proc.returncode:
        if optional and proc.returncode == 1:
            return b""
        raise ValueError(f"git {args[0]} failed. Check the repository, revision and available history.")
    return proc.stdout


def revision(ref: str) -> str:
    if not ref or ref.startswith("-") or ":" in ref:
        return ""
    return git("rev-parse", "--verify", "--quiet", "--end-of-options", ref + "^{commit}",
               optional=True).decode().strip()


def base_of(left: str, right: str) -> str:
    if not left or not right:
        raise ValueError("Missing revision. Resolve both ends or supply a direct file target.")
    return git("merge-base", left, right).decode().strip()


def safe_path(raw: str) -> str:
    path = PurePosixPath(raw)
    if (not raw or path.is_absolute() or ".." in path.parts or ".git" in path.parts
            or "\\" in raw or any(ord(ch) < 32 for ch in raw)):
        raise ValueError("Use a repository-relative path without traversal or control characters.")
    return str(path)


def denied(path: str, blocked: list[str]) -> bool:
    name = PurePosixPath(path).name.lower()
    return (name in {".env", ".netrc", ".npmrc", ".pypirc", ".git-credentials",
                     "id_rsa", "id_ed25519", "credentials.json"}
            or name.startswith(".env.") and name != ".env.example"
            or name.endswith((".pem", ".key", ".p12", ".keystore"))
            or any(d == "." or path == d or path.startswith(d + "/") for d in blocked))


def noise(path: str) -> bool:
    p = PurePosixPath(path.lower())
    return bool(NOISE_DIRS.intersection(p.parts[:-1]) or p.name in NOISE_NAMES
                or p.name.endswith(NOISE_SUFFIXES))


def remote_target(word: str) -> dict | None:
    match = re.fullmatch(r"([#!]?)([1-9][0-9]*)", word)
    if match:
        return {"kind": "gitlab" if match[1] == "!" else "github", "number": int(match[2])}
    gh = re.fullmatch(r"https://github\.com/([\w.-]+/[\w.-]+)/pull/([1-9][0-9]*)/?", word, re.ASCII)
    gl = re.fullmatch(r"https://gitlab\.com/((?:[\w.-]+/)+[\w.-]+)/-/merge_requests/([1-9][0-9]*)/?",
                      word, re.ASCII)
    url = gh or gl
    if url and not {".", ".."}.intersection(url[1].split("/")):
        return {"kind": "github" if gh else "gitlab", "project": url[1], "number": int(url[2])}
    if "://" in word:
        raise ValueError("Unrecognized review URL. Use a canonical GitHub PR or GitLab MR URL.")
    return None


def guidance(default: str, paths: list[str], blocked: list[str], warnings: list[str]) -> dict:
    """Return pinned blob IDs. Only the root is opened to resolve sibling includes."""
    if not default:
        warnings.append("Default branch unknown. No REVIEW.md instructions applied.")
        return {}
    folders = {str(parent / "REVIEW.md") for p in paths for parent in PurePosixPath(p).parents}
    rules = {}
    candidates = sorted((folders | {"REVIEW.md"}) - set(blocked))
    for start in range(0, len(candidates), 128):
        names = [n for n in candidates[start:start + 128] if not denied(n, blocked)]
        if not names:
            continue
        rules.update(blobs(default, names, warnings))
    includes = {}
    if "REVIEW.md" in rules:
        oid, used = rules["REVIEW.md"]
        try:
            lines = git("cat-file", "blob", oid).decode().splitlines()
        except UnicodeDecodeError:
            warnings.append("Ignored a root REVIEW.md that is not UTF-8.")
            del rules["REVIEW.md"]
            lines = []
        for line in lines:
            match = re.fullmatch(r"@([a-zA-Z0-9_.-]+)", line.strip())
            if not match or match[1] in (".", "..", ".git", "REVIEW.md") or match[1] in includes:
                continue
            name = match[1]
            if len(includes) >= INCLUDE_LIMIT or used >= RULE_BUDGET:
                warnings.append("REVIEW.md include budget reached.")
                break
            item = None if denied(name, blocked) else blobs(default, [name], warnings).get(name)
            if not item or used + item[1] > RULE_BUDGET:
                warnings.append("Skipped an unavailable, denied or oversized REVIEW.md include.")
                continue
            includes[name] = item[0]
            used += item[1]
    return {"default_sha": default, "rules": {n: entry[0] for n, entry in rules.items()},
            "includes": includes}


def blobs(commit: str, names: list[str], warnings: list[str]) -> dict[str, tuple[str, int]]:
    result = {}
    entries = git("ls-tree", "-zl", commit, "--", *[":(literal)" + n for n in names])
    for entry in entries.split(b"\0"):
        if not entry:
            continue
        meta, raw = entry.split(b"\t", 1)
        mode, kind, oid, size = meta.split()
        if kind != b"blob" or mode not in (b"100644", b"100755") or int(size) > RULE_BUDGET:
            warnings.append("Skipped a symlink, non-file or oversized review rule.")
        else:
            result[raw.decode()] = oid.decode(), int(size)
    return result


def local_target(target: str, default: str, blocked: list[str], warnings: list[str]) -> tuple[dict, set[str]]:
    path = safe_path(target) if target else ""
    if path and denied(path, blocked):
        raise ValueError("Target is outside the permitted review scope.")
    if path and Path(path).exists():
        return {"kind": "path", "path": path}, set()
    if ".." in target:
        match = re.fullmatch(r"(.+?)(\.{2,3})(.+)", target)
        if not match:
            raise ValueError("Supply both ends of the range.")
        left, right = revision(match[1]), revision(match[3])
        if not left or not right:
            raise ValueError("A range endpoint is missing. Check the requested history.")
        return {"kind": "range", "base": base_of(left, right) if match[2] == "..." else left,
                "head": right}, set()
    head = revision(target or "HEAD")
    if not target and not head and git("symbolic-ref", "--quiet", "HEAD", optional=True):
        paths = git("ls-files", "--cached", "--others", "--exclude-standard", "-z")
        return {"kind": "worktree", "base": None, "head": None}, set(filter(None, paths.decode().split("\0")))
    if not head:
        raise ValueError("Cannot resolve the target. Check the ref, path and available history.")
    branch = target and (target.startswith("refs/") or any(
        revision(f"refs/{ns}/{target}") for ns in ("heads", "remotes", "tags")
    ))
    if target and not branch:
        parent = revision(head + "^1")
        if not parent and git("rev-parse", "--is-shallow-repository").strip() == b"true":
            raise ValueError("Cannot verify first parent in shallow history. Fetch the missing history.")
        return {"kind": "commit", "base": parent or None, "head": head}, set()
    if not default:
        for name in ("refs/remotes/origin/main", "refs/remotes/origin/master", "refs/heads/main", "refs/heads/master"):
            default = revision(name)
            if default:
                warnings.append(f"Using {name} as the diff base fallback.")
                break
    if not target and not default:
        default = revision("HEAD^1") or head
        warnings.append("No known default. Limited review to the last available change and local edits.")
    base = base_of(default, head)
    if target:
        return {"kind": "branch", "base": base, "head": head}, set()
    paths = git("ls-files", "--others", "--exclude-standard", "-z").decode().split("\0")
    return {"kind": "worktree", "base": base, "head": head}, set(filter(None, paths))


def inventory(scope: dict, new: set[str], blocked: list[str]) -> tuple[list[str], int]:
    kind = scope["kind"]
    exclude = [":(exclude,literal)" + item for item in blocked]
    if kind == "worktree" and scope["head"] is None:
        data = b""
    elif kind == "path":
        data = git("ls-files", "--cached", "--others", "--exclude-standard", "-z",
                   "--", ":(literal)" + scope["path"], *exclude)
    else:
        flags = ["--no-ext-diff", "--no-textconv", "--no-renames", "--name-only", "-z"]
        if scope["base"] is None:
            data = git("diff-tree", "--root", "-r", "--no-commit-id", *flags, scope["head"], "--", *exclude)
        else:
            refs = [scope["base"]] if kind == "worktree" else [scope["base"], scope["head"]]
            data = git("diff", *flags, *refs, "--", *exclude)
    files = []
    skipped = 0
    for raw in sorted(set(filter(None, data.decode().split("\0"))) | new):
        path = safe_path(raw)
        if denied(path, blocked) or (noise(path) and path != scope.get("path")):
            skipped += 1
            continue
        if kind in ("path", "worktree"):
            local = Path(path)
            if (any(p.is_symlink() for p in reversed(local.parents)) or local.is_symlink()
                    or (kind == "path" or local.exists()) and not local.is_file()):
                skipped += 1
                continue
            if local.is_file():
                with local.open("rb") as stream:
                    if b"\0" in stream.read(8192):
                        skipped += 1
                        continue
        files.append(path)
    return files, skipped


def maximum(value, level: str, warnings: list[str]) -> int | None:
    if value == "all":
        return None
    if value is not None and value != "default":
        if re.fullmatch(r"[1-9][0-9]*", str(value)):
            return int(value)
        warnings.append("Invalid maximum. Using the effort default.")
    return CAPS[level]


def plan(options: argparse.Namespace) -> dict:
    warnings: list[str] = []
    blocked = [safe_path(item) for item in options.deny]
    level = target = ""
    for word in options.words:
        lower = word.lower()
        effort = next((name for name in CAPS if len(lower) >= 3 and name.startswith(lower)), "")
        if lower == "ultra":
            effort = "max"
        if effort and not (Path(word).exists() or (Path(".git").exists() and revision(word))):
            if level:
                raise ValueError("Choose one effort.")
            level = effort
            if lower == "ultra":
                warnings.append("Using local max effort for ultra.")
        elif target or not word:
            raise ValueError("Choose one target.")
        else:
            target = word
    level = level or "medium"
    if options.post or options.no_post:
        warnings.append("Cloud posting flags ignored. Only --comment requests publication.")
    result = {"level": level, "max_findings": maximum(options.max_findings, level, warnings),
              "include_nits": level == "max" or options.include_nits,
              "include_pre_existing": level == "max" or options.include_pre_existing,
              "fix_requested": options.fix, "comment_requested": options.comment, "warnings": warnings}
    remote = remote_target(target)
    if remote:
        if target.isdecimal() and Path(".git").exists() and revision(target):
            raise ValueError(f"Ambiguous number. Use #{target} for the PR, a refs/heads/ or refs/tags/ "
                             "name for a branch or tag, or the full commit ID followed by ^0.")
        return {**result, "scope": remote, "has_diff": True}
    if git("rev-parse", "--show-prefix").strip():
        raise ValueError("Run plan from the repository root.")
    trusted = revision("refs/remotes/origin/HEAD")
    scope, new = local_target(target, trusted, blocked, warnings)
    paths, skipped = inventory(scope, new, blocked)
    has_diff = scope["kind"] != "path"
    rules = guidance(trusted, paths if has_diff else [], blocked, warnings)
    if blocked:
        warnings.append("Read restrictions apply to the whole review, including Git reads.")
    if not paths:
        warnings.append("No reviewable files in this scope.")
    return {**result, "scope": scope, "has_diff": has_diff, "guidance": rules,
            "groups": [paths[i:i + GROUP_SIZE] for i in range(0, len(paths), GROUP_SIZE)],
            "untracked": sorted(new.intersection(paths)), "skipped": skipped}


def anchor(patch: str, line: int, side: str) -> bool:
    """Check a single GitHub file patch. A truncated hunk must fall back to the body."""
    old = new = left = right = 0
    hit = False
    for text in patch.split("\n"):
        if text.startswith("@@ "):
            header = re.match(r"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@", text)
            if not header or left or right:
                return False
            old, left, new, right = (int(n) if n is not None else 1 for n in header.groups())
        elif text.startswith("\\"):
            continue
        elif text.startswith("-") and left:
            hit |= side == "LEFT" and old == line
            old += 1
            left -= 1
        elif text.startswith("+") and right:
            hit |= side == "RIGHT" and new == line
            new += 1
            right -= 1
        elif text.startswith(" ") and left and right:
            hit |= side == "RIGHT" and new == line
            old += 1
            new += 1
            left -= 1
            right -= 1
        elif text or left or right:
            return False
    return hit and not (left or right)


def rank(finding: dict) -> tuple:
    return (SEVERITIES.index(finding["severity"]), CATEGORIES.index(finding["category"]),
            finding["verdict"] != "CONFIRMED", finding["file"], finding["line"])


def finding(raw: dict, has_diff: bool) -> dict:
    item = {}
    for field in ("file", "summary", "trigger", "fix", "category", "severity", "verdict"):
        value = raw[field]
        if not isinstance(value, str) or not value.strip():
            raise ValueError(f"Missing finding {field}.")
        item[field] = value
    item["file"] = safe_path(item["file"])
    if item["file"] == "." or type(raw["line"]) is not int or raw["line"] < 1:
        raise ValueError("A finding needs a file and a positive line.")
    item["line"] = raw["line"]
    item["side"] = raw.get("side", "RIGHT")
    if (item["side"] not in ("LEFT", "RIGHT") or item["category"] not in CATEGORIES
            or item["severity"] not in SEVERITIES or item["verdict"] not in ("CONFIRMED", "PLAUSIBLE")):
        raise ValueError("Invalid finding classification.")
    if not has_diff and (item["severity"] == "pre_existing" or item["side"] == "LEFT"):
        raise ValueError("File audits have no prior side or pre-existing severity.")
    return item


def choose(items: list, settings: dict, warnings: list[str]) -> list[dict]:
    level = settings["level"]
    cap = settings["max_findings"]
    if level not in CAPS or (cap is not None and (type(cap) is not int or cap < 1)):
        raise ValueError("Invalid review settings.")
    for name in ("has_diff", "include_nits", "include_pre_existing", "comment_requested"):
        if type(settings[name]) is not bool:
            raise ValueError("Expected boolean plan flags.")
    unique = {}
    for raw in items:
        if not isinstance(raw, dict):
            raise ValueError("Invalid finding.")
        if raw.get("verdict") == "REFUTED":
            continue
        f = finding(raw, settings["has_diff"])
        if f["category"] not in PROTECTED and level != "max":
            if f["severity"] == "nit" and not settings["include_nits"]:
                continue
            if f["severity"] == "pre_existing" and not settings["include_pre_existing"]:
                continue
        key = (f["file"], f["line"], f["side"], f["category"], f["summary"], f["trigger"])
        if key not in unique or rank(f) < rank(unique[key]):
            unique[key] = f
    ranked = sorted(unique.values(), key=rank)
    if cap is None:
        return ranked
    keep = [f for f in ranked if f["category"] in PROTECTED]
    if len(keep) > cap:
        warnings.append("Required review and security findings exceed the cap.")
    others = [f for f in ranked if f["category"] not in PROTECTED]
    return sorted(keep + others[:max(0, cap - len(keep))], key=rank)


def github_review(head: str, shown: list[dict], patches: dict) -> dict:
    if not re.fullmatch(r"[0-9a-fA-F]{40}", head):
        raise ValueError("Use the reviewed GitHub head SHA.")
    inline, body = [], []
    for item in shown:
        path, line, side = item["file"], item["line"], item["side"]
        title = {"important": "Important", "nit": "Nit", "pre_existing": "Pre-existing"}[item["severity"]]
        if item["verdict"] == "PLAUSIBLE":
            title += " (plausible)"
        text = f"**{title}** {item['summary']} {item['trigger']} {item['fix']}"
        if anchor(patches.get(path, "") or "", line, side):
            inline.append({"path": path, "line": line, "side": side, "body": text})
        else:
            body.append(f"`{path}:{line}` {text}")
    return {"event": "COMMENT", "commit_id": head,
            "body": "\n\n".join(["## Code review", *body]), "comments": inline}


def select(data: dict) -> dict:
    settings, items = data["plan"], data["findings"]
    partial = data.get("partial", False)
    if not isinstance(settings, dict) or not isinstance(items, list) or type(partial) is not bool:
        raise ValueError("Expected a plan, findings list and optional partial flag.")
    warnings: list[str] = []
    shown = choose(items, settings, warnings)
    result = {"findings": shown, "partial": partial, "warnings": warnings}
    if (shown and not partial and settings["comment_requested"]
            and settings["scope"]["kind"] == "github" and "head" in data):
        patches = data.get("patches", {})
        if not isinstance(patches, dict) or any(p is not None and not isinstance(p, str) for p in patches.values()):
            raise ValueError("Expected a map from file names to GitHub patches.")
        result["github_review"] = github_review(data["head"], shown, patches)
    return result


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("action", choices=("plan", "select"))
    parser.add_argument("words", nargs="*", metavar="LEVEL_OR_TARGET")
    parser.add_argument("--deny", action="append", default=[], metavar="PATH")
    parser.add_argument("--max-findings", default="default")
    for flag in ("fix", "comment", "include-nits", "include-pre-existing", "post", "no-post"):
        parser.add_argument("--" + flag, action="store_true")
    options = parser.parse_intermixed_args()
    try:
        result = plan(options) if options.action == "plan" else select(json.load(sys.stdin))
        print(json.dumps(result, allow_nan=False))
    except KeyError as exc:
        print(f"code-review: missing field {exc}. Supply the plan and verified findings as JSON on stdin.",
              file=sys.stderr)
        return 1
    except (OSError, subprocess.TimeoutExpired, ValueError, TypeError) as exc:
        print(f"code-review: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
