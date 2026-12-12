# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Response Curve: one value function (deadzone, then curve) used by the
functor and by the Sensitivity window's Advanced curve; a private copy of its
data; and its editor model working on that copy with no binding, without
telling the program a profile action changed.

Spec: 05 S155, S160.
"""

from __future__ import annotations

from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from action_plugins.response_curve import (
    ResponseCurveData,
    ResponseCurveFunctor,
    curve_copy,
    response_value,
)
from action_plugins.response_curve.model import ResponseCurveModel
from gremlin import spline
from gremlin.base_classes import Value
from gremlin.types import Event, InputType

_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


def _data() -> ResponseCurveData:
    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = spline.PiecewiseLinear([(-1, -1), (-0.2, -0.6), (0.5, 0.1), (1, 1)])
    data.deadzone = [-0.9, -0.1, 0.05, 0.95]
    return data


@pytest.mark.parametrize("x", [-1.0, -0.95, -0.5, -0.05, 0.0, 0.03, 0.3, 0.8, 1.0])
def test_the_functor_and_the_shared_function_agree(x: float) -> None:
    data = _data()
    value = Value(x)
    event = Event(InputType.JoystickAxis, 1, None, "Default", value=x)  # type: ignore[arg-type]
    ResponseCurveFunctor(data)(event, value)
    assert value.current == pytest.approx(response_value(data, x))


def test_the_shared_function_is_deadzone_then_curve() -> None:
    data = _data()
    # Inside the center deadzone: the curve at 0.
    assert response_value(data, 0.0) == pytest.approx(data.curve(0.0))
    assert response_value(data, 1.0) == pytest.approx(1.0)


def test_a_copy_is_independent() -> None:
    data = _data()
    copy = curve_copy(data)
    assert copy is not data
    assert copy.deadzone == data.deadzone
    assert type(copy.curve) is type(data.curve)
    for x in (-1.0, -0.3, 0.2, 0.9):
        assert response_value(copy, x) == pytest.approx(response_value(data, x))
    copy.curve.set_control_point(0.5, 0.4, 2)
    copy.deadzone[0] = -0.5
    assert data.deadzone[0] == -0.9
    assert data.curve.control_points()[2].y == pytest.approx(0.1)


def test_the_editor_works_on_a_detached_copy() -> None:
    from gremlin.signal import signal

    told: list[int] = []

    def tell() -> None:
        told.append(1)

    signal.actionsChanged.connect(tell)
    data = _data()
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(data, owner)
    assert editor.parent() is owner
    edited: list[int] = []
    editor.edited.connect(lambda: edited.append(1))
    editor.setControlPoint(0.5, 0.3, 2, False)
    assert data.curve.control_points()[2].y == pytest.approx(0.3)
    editor.curveType = "Cubic Spline"
    assert isinstance(data.curve, spline.CubicSpline)
    editor.deadzone.low = -0.8
    assert data.deadzone[0] == pytest.approx(-0.8)
    assert editor.linePoints
    assert editor.qmlPath.endswith("ResponseCurveAction.qml")
    assert edited
    QtCore.QCoreApplication.processEvents()
    signal.actionsChanged.disconnect(tell)
    # Not a profile action: the program is not told an action changed.
    assert told == []
