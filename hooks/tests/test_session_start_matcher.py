"""Which session sources reach the manifest's SessionStart entries, per agent.

`ACCEPTED` is a contract recorded from `tessl hook run` 0.128.0: each source was
piped to each agent's hook, and the ones it did not reject as invalid are listed.
Re-record it when the pinned behavior changes. Matcher selection mirrors an
agent's exact-match alternation list; Gemini's and Cursor's own matcher handling
was not observed.
"""

import json
import re
import unittest
from pathlib import Path
from typing import cast

ROOT = Path(__file__).resolve().parents[2]
SOURCES = ("startup", "resume", "clear", "new", "compact", "fork")
ACCEPTED = {
    "claude-code": {"startup", "resume", "clear", "new"},
    "codex": {"startup", "resume", "clear", "compact"},
    "gemini": set(SOURCES),
    "cursor": set(SOURCES),
}


Groups = list[dict[str, object]]


def selects(matcher: str | None, source: str) -> bool:
    if matcher is None or matcher in ("", "*"):
        return True
    if re.fullmatch(r"[A-Za-z0-9_|]+", matcher):
        return source in matcher.split("|")
    return re.search(matcher, source) is not None


def routed(groups: Groups) -> set[str]:
    """The sources that run at least one of `groups`."""
    return {s for s in SOURCES if any(selects(cast("str | None", g.get("matcher")), s) for g in groups)}


class SessionStartRouting(unittest.TestCase):
    portable: Groups
    native: Groups

    def setUp(self) -> None:
        manifest = json.loads((ROOT / ".tessl-plugin/plugin.json").read_text())
        self.portable = cast("Groups", manifest["hooks"]["SessionStart"])
        self.native = cast("Groups", manifest["nativeHooks"]["claude-code"]["SessionStart"])

    def test_no_agent_is_handed_a_source_tessl_rejects(self) -> None:
        for agent, accepted in ACCEPTED.items():
            with self.subTest(agent=agent):
                self.assertEqual(routed(self.portable) - accepted, set())

    def test_portable_hook_runs_on_these_sources(self) -> None:
        self.assertEqual(routed(self.portable), {"startup", "resume", "clear"})

    def test_claude_code_keeps_every_source_through_its_native_entry(self) -> None:
        self.assertEqual(routed(self.native), set(SOURCES))

    def test_the_unmatched_declaration_reached_rejected_sources(self) -> None:
        self.assertEqual(routed([{}]) - ACCEPTED["claude-code"], {"compact", "fork"})
        self.assertEqual(routed([{}]) - ACCEPTED["codex"], {"new", "fork"})


if __name__ == "__main__":
    unittest.main()
