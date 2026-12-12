# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Sensitivity window's and the Response Curve editor's WINDOW lines
reach trace.log (spec 05 S173, 01 S176): tracing is switched on the way the
program does it (trace.set_enabled + the Window row), the real models' slots
run, and the lines are read back from trace.file_path()."""

from __future__ import annotations

import logging
import pathlib
from collections.abc import Iterator

import pytest
from rust_response_curve import editor as _ed  # pyright: ignore[reportMissingImports]

from gremlin import trace, util

# The Sensitivity window tests' fixtures (Qt app, input gate, page).
from test.unit.test_sensitivity_window_model import (  # noqa: F401
    X,
    _app,
    _window,
    gate,
)
from test.unit.test_sensitivity_window_model import page as page  # noqa: E402


@pytest.fixture
def traced(tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[None]:
    monkeypatch.setattr(util, "logs_dir", lambda: tmp_path / "logs")
    trace._reset_for_tests()
    trace.set_window(True)
    trace.set_enabled(True)
    yield
    trace._reset_for_tests()


def _file_lines() -> list[str]:
    for handler in logging.getLogger("trace").handlers:
        handler.flush()
    path = trace.file_path()
    text = path.read_text(encoding="utf-8") if path.exists() else ""
    return [line for line in text.splitlines() if "  WINDOW  " in line]


def test_sensitivity_window_slots_write_window_lines(
    page: tuple,  # noqa: F811
    traced: None,
) -> None:
    layout, _profile = page
    window = _window(layout, X)
    window.traceTab("precision")
    window.setKind("normal", "advanced")
    window.traceCancel()
    lines = [line for line in _file_lines() if "  Sensitivity  WINDOW  " in line]
    texts = [line.split("  WINDOW  ", 1)[1] for line in lines]
    assert any(text.startswith("opened: ") for text in texts), lines
    assert "Editing: precision" in texts, lines
    assert "normal curve: Advanced" in texts, lines
    assert "Cancel" in texts, lines


def test_response_curve_editor_in_the_window_writes_window_lines(
    page: tuple,  # noqa: F811
    traced: None,
) -> None:
    layout, _profile = page
    window = _window(layout, X)
    window.setKind("normal", "advanced")
    # The Rust editor behind the QObject the property gives.
    editor = _ed(window.normalCurveEditor)
    assert editor is not None
    editor.addControlPoint(0.25, 0.1)
    editor.invertCurve()
    lines = [line for line in _file_lines() if "  Response Curve  WINDOW  " in line]
    texts = [line.split("  WINDOW  ", 1)[1] for line in lines]
    assert "point added at (0.250, 0.100)" in texts, lines
    assert "Invert Curve" in texts, lines


def test_no_window_lines_while_tracing_is_off(
    page: tuple,  # noqa: F811
    traced: None,
) -> None:
    """A window opened, or changed, before Tracing is switched on writes
    nothing for that time: lines start only from when it is on."""
    layout, _profile = page
    trace.set_enabled(False)
    window = _window(layout, X)
    window.setShape("one-end")
    trace.set_enabled(True)
    window.traceTab("precision")
    texts = [
        line.split("  WINDOW  ", 1)[1]
        for line in _file_lines()
        if "  Sensitivity  WINDOW  " in line
    ]
    assert texts == ["Editing: precision"], texts
