# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Response Curve editor on the profile's Python data (H24 part b):
edits are written back before any signal goes out, a call made from a
signal handler sees them, the edit count moves exactly as the Python model's
did (no double count of an EditNoted assignment), and a curve someone else
put into the data is taken in without an edit of the editor's own."""

from __future__ import annotations

import pytest
from PySide6 import QtCore

from action_plugins.response_curve import ResponseCurveData
from action_plugins.response_curve.model import ResponseCurveModel
from gremlin import edits, spline
from gremlin.types import InputType


@pytest.fixture
def editor() -> tuple:
    owner = QtCore.QObject()
    data = ResponseCurveData(InputType.JoystickAxis)
    return ResponseCurveModel.detached(data, owner), data, owner


def _ys(data: ResponseCurveData) -> list[float]:
    return [p.y for p in data.curve.control_points()]


def test_the_data_is_written_before_the_signals(editor: tuple) -> None:
    model, data, _owner = editor
    seen: list[list[float]] = []
    model.curveChanged.connect(lambda: seen.append(_ys(data)))
    model.setControlPoint(1.0, 0.5, 1, False)
    assert seen and seen[0] == pytest.approx([-1.0, 0.5])


def test_a_call_from_a_signal_handler_sees_the_first_change(editor: tuple) -> None:
    model, data, _owner = editor
    done: list[int] = []

    def again() -> None:
        # Re-entered while the first call's signals are going out.
        if not done:
            done.append(1)
            model.setControlPoint(-1.0, -0.5, 0, False)

    model.controlPointChanged.connect(again)
    model.setControlPoint(1.0, 0.5, 1, False)
    assert _ys(data) == pytest.approx([-0.5, 0.5])
    assert [p.center.y() for p in model.controlPoints] == pytest.approx([-0.5, 0.5])


def test_the_edit_count_moves_as_the_python_model_moved_it(editor: tuple) -> None:
    model, data, _owner = editor
    start = edits.edit_count()
    model.setControlPoint(1.0, 0.5, 1, False)  # the curve object changed in place
    assert edits.edit_count() == start
    model.deadzone.low = -0.9  # note_edit()
    assert edits.edit_count() == start + 1
    assert data.deadzone[0] == pytest.approx(-0.9)
    model.resetToDefault()  # data.curve = another object: EditNoted, once
    assert edits.edit_count() == start + 2


def test_a_curve_put_into_the_data_is_taken_in_without_an_edit(editor: tuple) -> None:
    model, data, _owner = editor
    first = model.controlPoints
    start = edits.edit_count()
    data.curve = spline.CubicSpline([(-1.0, 0.0), (0.0, 0.2), (1.0, 0.4)])
    after = edits.edit_count()
    assert after == start + 1  # the owner's own assignment
    assert model.curveType == "Cubic Spline"
    points = model.controlPoints
    assert [p.center.y() for p in points] == pytest.approx([0.0, 0.2, 0.4])
    # Another curve object: new dot objects, as Python's `is not` test gave.
    assert points[0].qobject is not first[0].qobject
    assert edits.edit_count() == after


def test_kept_curves_round_trip_through_the_sensitivity_window_form(
    editor: tuple,
) -> None:
    model, data, _owner = editor
    model.curveType = "Cubic Spline"
    model.setControlPoint(1.0, 0.25, len(_ys(data)) - 1, False)
    shaped = _ys(data)
    kept = model.keptCurves()
    assert set(kept) == {"Piecewise Linear", "Cubic Spline"}
    assert isinstance(kept["Cubic Spline"], spline.CubicSpline)
    assert kept["Cubic Spline"] is not data.curve
    model.restoreKept(kept)
    model.curveType = "Piecewise Linear"
    model.curveType = "Cubic Spline"
    assert _ys(data) == pytest.approx(shaped)
    assert shaped[-1] == pytest.approx(0.25)
    with pytest.raises(KeyError):
        model.restoreKept({"Nope": data.curve})
