# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Trace tab's Window and Timing rows (01 S146, S149, S176, S179): the
Window row sits with HidHide and Screen Saver Mode, the Timing row after the
OSC rows; their ticks are saved through trace.set_window / set_timing; the
Points filter lists WINDOW and TIMING beside Screen Saver Mode."""

from __future__ import annotations

import pathlib
from collections.abc import Iterator

import pytest
import rust_live_log  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from gremlin import trace, util


@pytest.fixture(autouse=True)
def _fresh(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[None]:
    monkeypatch.setattr(util, "logs_dir", lambda: tmp_path / "logs")
    trace._reset_for_tests()
    yield
    trace.set_window(False)
    trace.set_timing(False)
    trace._reset_for_tests()


def _tab(monkeypatch: pytest.MonkeyPatch) -> rust_live_log.Model:
    """The Rust TraceView with no devices connected."""
    return rust_live_log.Model(
        "TraceView", trace_backend={"connected_devices": lambda: []}
    )


def _row(tab: rust_live_log.Model, kind: str) -> dict:
    return next(r for r in tab.rows("tree") if r["rowKind"] == kind)


def test_rows_are_where_the_spec_puts_them(
    qapp: QtCore.QCoreApplication, monkeypatch: pytest.MonkeyPatch
) -> None:
    tab = _tab(monkeypatch)
    kinds = [r["rowKind"] for r in tab.rows("tree")]
    assert kinds.index("hidhide") < kinds.index("window") < kinds.index("osc")
    assert "screen-saver" in kinds
    # Timing is after the last OSC area row.
    last_area = max(i for i, k in enumerate(kinds) if k == "osc-area")
    assert kinds.index("timing") > last_area
    assert str(_row(tab, "window")["rowText"]).startswith("Window")
    assert str(_row(tab, "timing")["rowText"]).startswith("Timing")


def test_ticks_call_trace_and_are_saved(
    qapp: QtCore.QCoreApplication, monkeypatch: pytest.MonkeyPatch
) -> None:
    from gremlin import config

    tab = _tab(monkeypatch)
    assert _row(tab, "window")["check"] == 0 and _row(tab, "timing")["check"] == 0
    tab.setWindow(True)
    tab.setTiming(True)
    assert trace.window_ticked() and trace.timing_ticked()
    assert _row(tab, "window")["check"] == 2 and _row(tab, "timing")["check"] == 2
    cfg = config.Configuration()
    assert cfg.value("debug", "trace", "window") == "on"
    assert cfg.value("debug", "trace", "timing") == "on"
    tab.setWindow(False)
    tab.setTiming(False)
    assert not trace.window_ticked() and not trace.timing_ticked()
    assert _row(tab, "window")["check"] == 0 and _row(tab, "timing")["check"] == 0


def test_points_filter_lists_window_and_timing(
    qapp: QtCore.QCoreApplication, monkeypatch: pytest.MonkeyPatch
) -> None:
    tab = _tab(monkeypatch)
    names = list(tab.property("pointNames"))  # type: ignore[call-overload]
    assert "Window" in names and "Timing" in names and "Screen Saver Mode" in names
    trace.set_enabled(True)
    trace.event("Profile Start")
    trace.set_window(True)
    trace.window("Main window", "hidden")
    tab.refresh()
    for name in names:
        tab.setPoint(name, name == "Window")
    assert {r["point"] for r in tab.rows("lines")} == {trace.WINDOW}
