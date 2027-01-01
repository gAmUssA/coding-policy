"""Pure finding selection and GitHub draft formatting for the code-review CLI.

Adapted from Eric Amodio's code-review skill. See ../NOTICE.md.
"""

from pathlib import PurePosixPath
import re

CAPS = {"low": 4, "medium": 10, "high": 10, "xhigh": 15, "max": 15}
CATEGORIES = ("security", "correctness", "review-md", "altitude", "efficiency",
              "simplification", "reuse", "conventions")
SEVERITIES = ("important", "pre_existing", "nit")
PROTECTED = {"security", "review-md"}


def safe_path(raw: str) -> str:
    path = PurePosixPath(raw)
    if (not raw or path.is_absolute() or ".." in path.parts or ".git" in path.parts
            or "\\" in raw or any(ord(ch) < 32 for ch in raw)):
        raise ValueError("Use a repository-relative path without traversal or control characters.")
    return str(path)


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
