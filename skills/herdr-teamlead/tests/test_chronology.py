"""Event ordering preserves audit identity and refuses uncertain chronology."""

import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if ROOT not in sys.path:
    sys.path.insert(0, ROOT)

import copy
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

from teamlead import state
from teamlead.chronology import assignment_after, latest_assignment, timestamp
from teamlead.errors import UsageError


class ChronologyTests(unittest.TestCase):
    def row(self, at, **extra):
        return {"at": at, "agent": "worker", "task": "task", "role": "developer", "status": "applied", **extra}

    def test_event_time_and_timezone_choose_original_row_without_mutation(self):
        history = [self.row("2026-02-03T10:00:00Z"), self.row("2026-02-03T10:30:00+01:00")]
        original = copy.deepcopy(history)
        latest = latest_assignment(history, agent="worker")
        self.assertIsNotNone(latest)
        assert latest is not None
        self.assertEqual(latest[0], 0)
        self.assertIs(latest[1], history[0])
        self.assertEqual(history, original)
        self.assertTrue(assignment_after(history, 0, 1))
        self.assertFalse(assignment_after(history, 1, 0))

    def test_filters_exclude_unrelated_unknown_chronology(self):
        history = [self.row("2026-02-03T10:00:00Z"), self.row(None, task="other", agent="other")]
        self.assertEqual(latest_assignment(history, task="task", agent="worker", role="developer", status="applied"), (0, history[0]))
        self.assertIsNone(latest_assignment(history, role="judge"))
        self.assertIsNone(latest_assignment([]))

    def test_missing_invalid_naive_or_tied_latest_chronology_refuses(self):
        for at in (None, "", "invalid", "2026-02-03T10:00:00", "2026-02-03T11:00:00+01:00"):
            history = [self.row("2026-02-03T10:00:00Z"), self.row(at)]
            with self.subTest(at=at), self.assertRaises(UsageError):
                latest_assignment(history)
        with self.assertRaisesRegex(UsageError, "tied"):
            assignment_after([self.row("2026-02-03T10:00:00Z")] * 2, 1, 0)

    def test_older_ties_do_not_obscure_a_proven_latest_event(self):
        history = [self.row("2026-02-03T09:00:00Z"), self.row("2026-02-03T09:00:00Z"), self.row("2026-02-03T10:00:00Z")]
        self.assertEqual(latest_assignment(history), (2, history[2]))

    def test_before_selects_event_predecessor_including_later_append(self):
        history = [self.row("2026-02-03T10:00:00Z", role="release"), self.row("2026-02-03T09:00:00Z"), self.row("2026-02-03T11:00:00Z")]
        self.assertEqual(latest_assignment(history, role="developer", before=0), (1, history[1]))
        history.append(self.row("2026-02-03T10:00:00Z"))
        with self.assertRaisesRegex(UsageError, "tied"):
            latest_assignment(history, role="developer", before=0)

    def test_timestamp_requires_the_canonical_t_separator(self):
        # New operator input stays strict. A value already stored in the
        # ledger is read by latest_assignment, covered separately.
        for bad in ("2026-10-14x12:00:00+00:00", "2026-10-14 12:00:00+00:00",
                    "2026-10-14t12:00:00Z",
                    "2026-10-14-120000-0400", "20261014W120000-0400", "202610141120000-0400"):
            with self.subTest(at=bad), self.assertRaises(UsageError):
                timestamp(bad, "Assignment chronology")

    def test_a_stored_space_separator_assignment_still_loads(self):
        space = "2026-10-14 12:00:00+00:00"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "state.json"
            ledger = state.empty_state()
            state.add_assignment(ledger, space, "developer", "dev", task="t1")
            state.save_state(path, ledger)
            loaded, usable = state.load_state_checked(path)
            self.assertTrue(usable)
            self.assertEqual(loaded["assignments"][0]["at"], space)
            self.assertEqual(path.read_text(encoding="utf-8").count(space), 1)
            self.assertEqual(latest_assignment(loaded["assignments"]), (0, loaded["assignments"][0]))
        with self.assertRaisesRegex(UsageError, r"must use a T between the date and the time, for example 2026-10-14T12:00:00Z"):
            timestamp(space, "Assignment chronology")
        with self.assertRaisesRegex(UsageError, "needs an explicit timezone"):
            timestamp("2026-10-14T12:00:00", "Assignment chronology")
        accepted = {
            "2026-10-14T12:00:00+00:00": datetime(2026, 10, 14, 12, 0, tzinfo=timezone.utc),
            "2026-10-14T12:00:00Z": datetime(2026, 10, 14, 12, 0, tzinfo=timezone.utc),
            "20261014T120000Z": datetime(2026, 10, 14, 12, 0, tzinfo=timezone.utc),
            "2026W423T120000Z": datetime(2026, 10, 14, 12, 0, tzinfo=timezone.utc),
            "2026-W42-3T12:00:00Z": datetime(2026, 10, 14, 12, 0, tzinfo=timezone.utc),
            "2026W42T120000Z": datetime(2026, 10, 12, 12, 0, tzinfo=timezone.utc),
            "2026-W42T12:00:00Z": datetime(2026, 10, 12, 12, 0, tzinfo=timezone.utc),
            "2026-10-14T12:00:00.5-04:00": datetime(2026, 10, 14, 12, 0, 0, 500000, tzinfo=timezone(timedelta(hours=-4))),
        }
        for at, expected in accepted.items():
            with self.subTest(at=at):
                history = [self.row(at)]
                self.assertEqual(latest_assignment(history), (0, history[0]))
                self.assertEqual(timestamp(at, "Assignment chronology"), expected)
        tied = [self.row("2026-10-14T12:00:00+00:00"), self.row("2026-10-14T12:00:00Z")]
        with self.assertRaisesRegex(UsageError, "tied"):
            latest_assignment(tied)


if __name__ == "__main__":
    unittest.main()
