# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Rust Response Curve editor against the frozen Python model
(native/crates/ui/src/action_editors/testdata/frozen_response_curve_model.py)
where they could part: a detached editor's actionLabel (Python raised after
the signals) and a Bezier curve whose fit failed (Python kept the old lookup
and its dots kept following the control points)."""

from __future__ import annotations

import importlib.util
import logging
from pathlib import Path
from types import ModuleType

import pytest
from PySide6 import QtCore

from action_plugins.response_curve import ResponseCurveData
from action_plugins.response_curve.model import ResponseCurveModel
from gremlin import spline
from gremlin.error import GremlinError
from gremlin.types import InputType

_FROZEN = (
    Path(__file__).resolve().parents[2]
    / "native/crates/ui/src/action_editors/testdata/frozen_response_curve_model.py"
)


@pytest.fixture(scope="module")
def frozen() -> ModuleType:
    spec = importlib.util.spec_from_file_location("frozen_rc_parity", _FROZEN)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def _bezier() -> ResponseCurveData:
    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = spline.CubicBezierSpline()
    return data


def _dots(points: list) -> list:
    def xy(p: object) -> tuple:
        assert isinstance(p, QtCore.QPointF)
        return (round(p.x(), 9), round(p.y(), 9))

    return [
        (
            xy(p.center),
            xy(p.handleLeft) if p.hasLeft else None,
            xy(p.handleRight) if p.hasRight else None,
        )
        for p in points
    ]


def _line(points: list) -> list:
    return [(round(p.x(), 9), round(p.y(), 9)) for p in points]


def test_detached_label_raises_as_python_after_the_signals(
    frozen: ModuleType, caplog: pytest.LogCaptureFixture
) -> None:
    owner = QtCore.QObject()
    py_data = ResponseCurveData(InputType.JoystickAxis)
    py_model = frozen.ResponseCurveModel.detached(py_data, owner)
    py_seen: list[str] = []
    py_model.edited.connect(lambda: py_seen.append("edited"))
    py_model.actionChanged.connect(lambda: py_seen.append("actionChanged"))
    with pytest.raises(AttributeError) as raised:
        py_model.actionLabel = "Mine"

    rs_data = ResponseCurveData(InputType.JoystickAxis)
    rs_model = ResponseCurveModel.detached(rs_data, owner)
    rs_seen: list[str] = []
    rs_model.edited.connect(lambda: rs_seen.append("edited"))
    rs_model.actionChanged.connect(lambda: rs_seen.append("actionChanged"))
    with caplog.at_level(logging.ERROR, logger="system"):
        rs_model.actionLabel = "Mine"

    assert rs_data.action_label == py_data.action_label == "Mine"
    assert rs_seen == py_seen == ["edited", "actionChanged"]
    assert f"actionLabel raised: AttributeError: {raised.value}" in caplog.messages


def test_a_failed_bezier_fit_reads_as_python(frozen: ModuleType) -> None:
    owner = QtCore.QObject()
    py_data, rs_data = _bezier(), _bezier()
    py_model = frozen.ResponseCurveModel.detached(py_data, owner)
    rs_model = ResponseCurveModel.detached(rs_data, owner)
    assert _dots(rs_model.controlPoints) == _dots(py_model.controlPoints)

    # A knot on top of the end point: the end is no longer last, the fit fails.
    with pytest.raises(GremlinError):
        py_model.addControlPoint(1.0, 0.9)
    rs_model.addControlPoint(1.0, 0.9)

    assert _dots(rs_model.controlPoints) == _dots(py_model.controlPoints)
    assert _line(rs_model.linePoints) == _line(py_model.linePoints)
    py_model.setLive(0.97)
    rs_model.setLive(0.97)
    assert rs_model.liveOutput == pytest.approx(py_model.liveOutput, abs=0)
    for x in (-0.5, 0.2, 0.96, 1.0):
        assert rs_data.curve(x) == py_data.curve(x)

    # A new editor on data left like this (the binding page makes editors
    # anew) reads the lookup the curve object holds, as Python's did.
    py_again = frozen.ResponseCurveModel.detached(py_data, owner)
    rs_again = ResponseCurveModel.detached(rs_data, owner)
    assert _dots(rs_again.controlPoints) == _dots(py_again.controlPoints)
    assert _line(rs_again.linePoints) == _line(py_again.linePoints)


def _knots(curve: spline.AbstractCurve) -> list:
    """A Bezier curve's knots as numbers; a NaN reads as the text "nan"."""

    def num(v: float) -> object:
        return "nan" if v != v else v  # noqa: PLR0124 - the NaN test

    def xy(p: object) -> object:
        return None if p is None else (num(p.x), num(p.y))  # type: ignore[attr-defined]

    return [
        (xy(cp.center), xy(cp.handle_left), xy(cp.handle_right))
        for cp in curve.control_points()  # type: ignore[attr-defined]
    ]


@pytest.mark.parametrize(
    "points",
    [
        [(-1.0, -1.0), (-0.5, -0.9), (0.5, 0.3), (1.0, 1.0)],
        [(-1.0, -1.0), (-0.5, float("nan")), (0.5, 0.3), (1.0, 1.0)],
    ],
)
def test_kept_curves_read_as_python_with_none_handles_and_nan(
    frozen: ModuleType, points: list
) -> None:
    from action_plugins.response_curve.model import kept_curves

    owner = QtCore.QObject()
    py_data, rs_data = _bezier(), _bezier()
    py_data.curve = spline.CubicBezierSpline(list(points))
    rs_data.curve = spline.CubicBezierSpline(list(points))
    py_model = frozen.ResponseCurveModel.detached(py_data, owner)
    rs_model = ResponseCurveModel.detached(rs_data, owner)
    py_kept = py_model.keptCurves()
    rs_kept = kept_curves(rs_model)
    assert list(rs_kept) == list(py_kept)
    for name, curve in py_kept.items():
        assert _knots(rs_kept[name]) == _knots(curve)
