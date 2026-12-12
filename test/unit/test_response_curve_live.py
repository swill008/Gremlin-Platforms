# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Response Curve editor: the live dot's value and output, and the drawing
options its owner sets (colour, extra curves, Unchanged line).

Attached (action editor): the value follows the binding's own axis from the
claimed feed, at most ~30 updates a second. Detached (the Sensitivity
window's copy): the owner sets it, no feed of its own. Neither is an edit.

Spec: 05 S155.
"""

from __future__ import annotations

import math
import time
import uuid
from collections.abc import Callable, Iterator
from types import SimpleNamespace
from typing import Any

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore

from action_plugins.response_curve import (
    ResponseCurveData,
    response_value,
)
from action_plugins.response_curve.model import ResponseCurveModel
from gremlin import input_thread, spline
from gremlin.types import Event, InputType
from gremlin.ui.action_model import SequenceIndex

STICK = uuid.UUID("12345678-1234-1234-1234-123456789abc")
OTHER = uuid.UUID("87654321-4321-4321-4321-cba987654321")

_APPS: list[QtCore.QCoreApplication] = []


@pytest.fixture(scope="module", autouse=True)
def _app() -> Iterator[QtCore.QCoreApplication]:
    app = qt_app.app()
    _APPS.append(app)
    yield app


@pytest.fixture(autouse=True)
def _inline() -> Iterator[None]:
    was = input_thread.is_inline()
    input_thread.set_inline(True)
    yield
    input_thread.set_inline(was)


class _Feed(QtCore.QObject):
    event = QtCore.Signal(Event)
    key_event = QtCore.Signal(Event)


@pytest.fixture
def feed(monkeypatch: pytest.MonkeyPatch) -> _Feed:
    import gremlin.modules.runtime as runtime

    fake = _Feed()
    monkeypatch.setattr(runtime, "InputModuleRuntime", lambda: fake)
    return fake


class _Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()
    behavior_type = InputType.JoystickAxis

    def __init__(self, input_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__()
        self.input_item_binding = SimpleNamespace(
            input_item=SimpleNamespace(
                device_id=STICK, input_type=input_type, input_id=2
            )
        )


def _data() -> ResponseCurveData:
    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = spline.PiecewiseLinear([(-1, -1), (-0.2, -0.6), (0.5, 0.1), (1, 1)])
    data.deadzone = [-0.9, -0.1, 0.05, 0.95]
    return data


def _attached(
    data: ResponseCurveData, input_type: InputType = InputType.JoystickAxis
) -> tuple[ResponseCurveModel, QtCore.QObject]:
    owner = QtCore.QObject()
    binding: Any = _Binding(input_type)
    binding.setParent(owner)
    index = SequenceIndex(None, None, 0)
    return ResponseCurveModel(data, binding, index, index, owner), owner


def _axis(axis: int, value: float, device: uuid.UUID = STICK) -> Event:
    return Event(InputType.JoystickAxis, axis, device, "Default", value=value)  # type: ignore[arg-type]


def _wait(check: Callable[[], bool], limit: float = 1.0) -> bool:
    deadline = time.monotonic() + limit
    while time.monotonic() < deadline:
        QtCore.QCoreApplication.processEvents()
        if check():
            return True
        time.sleep(0.005)
    return check()


def _counter(sig: QtCore.SignalInstance) -> list[int]:
    hits: list[int] = []
    sig.connect(lambda *_: hits.append(1))
    return hits


# Detached: the owner sets the value.


def test_detached_defaults() -> None:
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(_data(), owner)
    assert math.isnan(editor.liveValue)
    assert math.isnan(editor.liveOutput)
    assert editor.liveInUse is True
    assert editor.curveColor == ""
    assert editor.extraCurves == []
    assert editor.showUnchanged is False


def test_detached_set_live_gives_value_and_output() -> None:
    data = _data()
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(data, owner)
    changed = _counter(editor.liveChanged)
    editor.setLive(0.3)
    assert editor.liveValue == pytest.approx(0.3)
    assert editor.liveOutput == pytest.approx(response_value(data, 0.3))
    assert changed
    editor.setLive(2.0)
    assert editor.liveValue == pytest.approx(1.0)
    editor.setLive(math.nan)
    assert math.isnan(editor.liveValue)
    assert math.isnan(editor.liveOutput)


def test_output_follows_curve_and_deadzone_edits() -> None:
    data = _data()
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(data, owner)
    editor.setLive(0.5)
    before = editor.liveOutput
    changed = _counter(editor.liveChanged)
    editor.setControlPoint(0.5, 0.4, 2, True)
    assert editor.liveOutput == pytest.approx(response_value(data, 0.5))
    assert editor.liveOutput != pytest.approx(before)
    assert changed
    changed.clear()
    editor.deadzone.high = 0.4
    assert editor.liveOutput == pytest.approx(response_value(data, 0.5))
    assert changed


def test_detached_has_no_feed(feed: _Feed) -> None:
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(_data(), owner)
    _ = editor.liveValue
    feed.event.emit(_axis(2, 0.7))
    _wait(lambda: False, 0.08)
    assert math.isnan(editor.liveValue)


def test_owner_setters() -> None:
    owner = QtCore.QObject()
    editor = ResponseCurveModel.detached(_data(), owner)
    in_use = _counter(editor.liveInUseChanged)
    color = _counter(editor.curveColorChanged)
    extra = _counter(editor.extraCurvesChanged)
    unchanged = _counter(editor.showUnchangedChanged)
    editor.setLiveInUse(False)
    editor.setLiveInUse(False)
    editor.setCurveColor("#3e65ff")
    curves = [{"points": [[-1.0, -1.0], [1.0, 1.0]], "color": "#ff9800"}]
    editor.setExtraCurves(curves)
    editor.setShowUnchanged(True)
    assert editor.liveInUse is False
    assert editor.curveColor == "#3e65ff"
    assert editor.extraCurves == curves
    assert editor.showUnchanged is True
    assert in_use == [1]
    assert color == [1]
    assert extra == [1]
    assert unchanged == [1]


def test_live_and_drawing_options_are_not_edits() -> None:
    from gremlin.signal import signal

    told: list[int] = []

    def tell() -> None:
        told.append(1)

    signal.actionsChanged.connect(tell)
    try:
        data = _data()
        owner = QtCore.QObject()
        editor = ResponseCurveModel.detached(data, owner)
        edited = _counter(editor.edited)
        editor.setLive(0.2)
        editor.setLiveInUse(False)
        editor.setCurveColor("#3e65ff")
        editor.setExtraCurves([{"points": [[0.0, 0.0]], "color": "#000000"}])
        editor.setShowUnchanged(True)
        attached, _owner = _attached(_data())
        attached.setLive(0.4)
        attached.setLiveInUse(False)
        attached.setCurveColor("#3e65ff")
        attached.setExtraCurves([{"points": [[0.0, 0.0]], "color": "#000000"}])
        attached.setShowUnchanged(True)
        QtCore.QCoreApplication.processEvents()
    finally:
        signal.actionsChanged.disconnect(tell)
    assert edited == []
    assert told == []
    # Saved data untouched.
    assert data.deadzone == [-0.9, -0.1, 0.05, 0.95]


# Attached: the binding's own axis from the claimed feed.


def test_attached_follows_its_own_axis(feed: _Feed) -> None:
    data = _data()
    editor, _owner = _attached(data)
    assert math.isnan(editor.liveValue)  # The editor reads it: feed on.
    feed.event.emit(_axis(2, 0.6))
    assert _wait(lambda: not math.isnan(editor.liveValue))
    assert editor.liveValue == pytest.approx(0.6)
    assert editor.liveOutput == pytest.approx(response_value(data, 0.6))


def test_attached_ignores_other_inputs(feed: _Feed) -> None:
    editor, _owner = _attached(_data())
    _ = editor.liveValue
    feed.event.emit(_axis(1, 0.6))
    feed.event.emit(_axis(2, 0.6, OTHER))
    feed.event.emit(
        Event(InputType.JoystickButton, 2, STICK, "Default", is_pressed=True)
    )
    synthetic = Event(
        InputType.JoystickAxis,
        2,
        STICK,
        "Default",
        value=0.6,
        synthetic=True,  # type: ignore[arg-type]
    )
    feed.event.emit(synthetic)
    _wait(lambda: False, 0.08)
    assert math.isnan(editor.liveValue)


def test_attached_is_throttled(feed: _Feed) -> None:
    editor, _owner = _attached(_data())
    _ = editor.liveValue
    changed = _counter(editor.liveChanged)
    for i in range(50):
        feed.event.emit(_axis(2, i / 100))
    assert _wait(lambda: editor.liveValue == pytest.approx(0.49))
    assert len(changed) <= 2


def test_attached_on_a_non_axis_input_has_no_feed(feed: _Feed) -> None:
    editor, _owner = _attached(_data(), InputType.JoystickButton)
    _ = editor.liveValue
    feed.event.emit(_axis(2, 0.6))
    _wait(lambda: False, 0.08)
    assert math.isnan(editor.liveValue)


def test_dispose_stops_the_feed(feed: _Feed) -> None:
    editor, _owner = _attached(_data())
    _ = editor.liveValue
    editor.dispose()
    feed.event.emit(_axis(2, 0.6))
    _wait(lambda: False, 0.08)
    assert math.isnan(editor.liveValue)
