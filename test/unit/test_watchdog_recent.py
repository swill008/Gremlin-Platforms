# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Not responding dump ends with the recent events and the last known
window state (01 S113, S177); stall begin/end go to the window events."""

from __future__ import annotations

import sys

sys.path.append(".")

import time
from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import clock, trace, watchdog


@pytest.fixture(autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    yield qt_app.app()


def _freeze(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A freeze of 10 s of clock time with no beats; stops once logged."""
    value = [1000.0]
    monkeypatch.setattr(clock, "monotonic", lambda: value[0])
    dog = watchdog.Watchdog(threshold_s=0.4)
    dog.start()
    try:
        value[0] += 10.0
        end = time.monotonic() + 10.0
        while "Not responding for" not in caplog.text:
            assert time.monotonic() < end, "no dump"
            time.sleep(0.01)
    finally:
        dog.stop()


def test_a_freeze_dump_includes_the_recent_events(
    caplog: pytest.LogCaptureFixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    trace.recent("Main window", "tray: entered (minimize)")
    notes: list[tuple[str, str]] = []
    from gremlin import window_state

    monkeypatch.setattr(
        window_state, "last_known", lambda: {"visible": True, "state": "Minimized"}
    )
    monkeypatch.setattr(
        window_state, "note", lambda c, t, ring=True: notes.append((c, t))
    )
    _freeze(monkeypatch, caplog)
    text = caplog.text
    assert "Recent events:" in text
    assert "tray: entered (minimize)" in text
    assert "Last known window state:" in text
    assert "state: Minimized" in text
    assert any("stall began" in t for _c, t in notes)


def test_the_stall_texts_are_trace_events_while_timing_is_on(
    caplog: pytest.LogCaptureFixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    events: list[str] = []
    monkeypatch.setattr(trace, "timing_on", lambda: True)
    monkeypatch.setattr(trace, "event", events.append)
    _freeze(monkeypatch, caplog)
    assert any(e.startswith("Not responding for") for e in events)
