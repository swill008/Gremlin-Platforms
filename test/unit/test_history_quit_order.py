# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""History keeps the order of what is queued when flush() (at quit, close())
runs beside the writer thread (AUD-THREADS-06, GL-187): the writer never
holds an item it has taken while flush() writes later ones first."""

from __future__ import annotations

import json
import time
from collections.abc import Iterator
from pathlib import Path

import pytest

from gremlin import history


@pytest.fixture
def store(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Iterator[Path]:
    folder = tmp_path / "history"
    monkeypatch.setattr(history, "folder", lambda: folder)
    monkeypatch.setattr(history, "_pruned", True)
    yield folder
    history.flush()


def _wait(done: object, seconds: float) -> None:
    deadline = time.monotonic() + seconds
    while not done() and time.monotonic() < deadline:  # type: ignore[operator]
        time.sleep(0.01)


def test_flush_beside_the_writer_keeps_the_order(store: Path) -> None:
    """flush() on this thread while the writer writes the same queue: each
    entry is written once, in the order recorded."""
    ids = [history.record("settings", f"E{i}", {}, i, None) for i in range(200)]
    history.flush()
    _wait(lambda: not history.writer_running(), 5)
    lines = (store / "settings.jsonl").read_text(encoding="utf-8").splitlines()
    assert [json.loads(line)["id"] for line in lines] == ids
