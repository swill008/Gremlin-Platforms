# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden file for the order in which `gremlin.signal` calls its slots
(Rust port stage J1, group B: the notice hub). test/golden_files/notice_order.json
holds, for each of the 27 topics and for mixed, nested, raising and removed
subscribers, what ran at once, what ran after the main thread's events, and on
which thread, as PySide6 does it today. The Rust hub's tests read the same file.

A change to an order, a thread or a moment fails here. Update the file only when
the change is on purpose:

    poetry run python test/golden_files/make_notice_order.py

The generator runs in a child process (it makes a Qt application and a signal
object, and a pytest process must not make a second kind of application).
"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import pytest

_ROOT = Path(__file__).resolve().parents[2]
_GOLDEN = _ROOT / "test" / "golden_files" / "notice_order.json"


@pytest.fixture(scope="module")
def today(tmp_path_factory: pytest.TempPathFactory) -> dict:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)

    out = tmp_path_factory.mktemp("notice_order") / "notice_order.json"
    done = proc_tree.run(
        [
            sys.executable,
            str(_ROOT / "test" / "golden_files" / "make_notice_order.py"),
            str(out),
        ],
        cwd=_ROOT,
        env={**os.environ, "QT_QPA_PLATFORM": "offscreen"},
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=90,
    )
    assert done.returncode == 0, done.stdout + done.stderr
    return json.loads(out.read_text(encoding="utf-8"))


def _diffs(a: object, b: object, path: str = "") -> list[str]:
    if isinstance(a, dict) and isinstance(b, dict):
        found: list[str] = []
        for key in sorted(set(a) | set(b)):
            where = f"{path}.{key}" if path else key
            if key not in b:
                found.append(f"{where}: in the golden file, gone today")
            elif key not in a:
                found.append(f"{where}: new today, not in the golden file")
            else:
                found += _diffs(a[key], b[key], where)
        return found
    return [] if a == b else [f"{path}: golden {a!r}, today {b!r}"]


def test_the_golden_file_matches_pysides_delivery_today(today: dict) -> None:
    golden = json.loads(_GOLDEN.read_text(encoding="utf-8"))
    assert _diffs(golden, today) == []


def test_every_topic_is_recorded_with_the_two_threads(today: dict) -> None:
    topics = today["topics"]
    assert len(topics) == 27
    for name, runs in topics.items():
        # Three Auto subscribers, in subscription order, on the main thread.
        assert [r[0] for r in runs["main"]["at_once"]] == ["A", "B", "C"], name
        assert runs["main"]["after_loop"] == [], name
        assert runs["worker"]["at_once"] == [], name
        assert [r[0] for r in runs["worker"]["after_loop"]] == ["A", "B", "C"], name
        assert {r[1] for r in runs["worker"]["after_loop"]} == {"main"}, name


def test_a_queued_notice_posted_before_a_removal_still_arrives(today: dict) -> None:
    removal = today["removal"]
    assert removal["removed_after_post"] == [["removed-after-post", "main", []]]
    assert removal["added_after_post"] == []
