# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Response Curve action editor's live dot end to end (05 S155, S160;
round 3 contract J and N, user 2026-12-06 answer 4).

A Response Curve saved on a stick axis is opened as the Device Bindings
page opens it (InputItemBindingModel over the profile's binding). The
stick moves on the driver side: dill events -> EventListener -> claim
gate -> the input modules' claimed feed (InputModuleRuntime().event) ->
the editor's liveValue / liveOutput. An axis not ticked in Module Setup
is not heard: no live value. Run off and on. Expected values are the
curve written out in test_sensitivity_window_e2e (bent()), not the
program's own function.

Everything waits with a limit.
"""

from __future__ import annotations

import math
from typing import Any

import pytest
from PySide6 import QtCore

from gremlin.modules import runtime
from gremlin.types import InputType
from test.unit import test_sensitivity_window_e2e as _base
from test.unit.test_sensitivity_window_e2e import (
    _CLAIMED,
    A_X,
    A_Y,
    Rig,
    _dill,
    _gate,
    _item,
    _pump,
    bent,
    make_advanced,
    stick_value,
    tags,
)

# The window e2e rig: the same stick, profile, claims and recorded vJoy.
rig = _base.rig


def _save_response_curve(rig: Rig, axis: int) -> None:
    """A bent Response Curve before the axis's Map to vJoy (saved through
    the Sensitivity window, Advanced, Precision off)."""
    win = rig.open(axis)
    make_advanced(win, "normal")
    assert win.save()
    QtCore.QCoreApplication.processEvents()
    assert tags(axis) == ["response-curve", "map-to-vjoy"]
    rig.open(A_Y if axis != A_Y else A_X)  # the window moves off the axis


def action_editor(axis: int) -> Any:  # noqa: ANN401
    """The Response Curve's editor model as the Device Bindings page makes
    it (attached: its binding is the profile's)."""
    from gremlin.ui.profile import InputItemBindingModel
    from gremlin.ui.rust_action_editors import RustEditor

    item = _item(axis)
    binding = item.action_sequences[0]
    model = InputItemBindingModel(binding)
    editors = [
        m
        for m in model._action_models.values()
        if isinstance(m, RustEditor) and m.action_data.tag == "response-curve"
    ]
    assert len(editors) == 1, "one Response Curve on the axis"
    editor: Any = editors[0]
    editor._test_binding_model = model  # keep the binding model alive
    # Shown: the editor's QML reads the dot's properties as it opens.
    assert math.isnan(editor.liveValue)
    QtCore.QCoreApplication.processEvents()
    return editor


def move(axis: int, raw: int) -> float:
    from gremlin import event_handler

    event_handler.EventListener()._joystick_event_handler(_dill(1, axis, raw))
    _pump(lambda: False, 0.05)
    return stick_value(axis)


def follows(editor: Any, x: float) -> bool:  # noqa: ANN401
    return _pump(
        lambda: (
            editor.liveValue == pytest.approx(x, abs=1e-9)
            and editor.liveOutput == pytest.approx(bent(x), abs=1e-6)
        ),
        1.0,
    )


def _state(editor: Any) -> str:  # noqa: ANN401
    return f"liveValue={editor.liveValue} liveOutput={editor.liveOutput}"


def _none(editor: Any) -> bool:  # noqa: ANN401
    return math.isnan(editor.liveValue) and math.isnan(editor.liveOutput)


def test_defaults_of_the_attached_editor(rig: Rig) -> None:
    """Before the stick moves: no live value, in use, the editor's own
    grey, no extra curves, no Unchanged line (the action editor looks as
    before apart from the dot)."""
    _save_response_curve(rig, A_X)
    editor = action_editor(A_X)
    assert _none(editor), _state(editor)
    assert editor.liveInUse is True
    assert editor.curveColor == ""
    assert list(editor.extraCurves) == []
    assert editor.showUnchanged is False


def test_claimed_axis_live_dot_run_off(rig: Rig) -> None:
    """Run off: the editor follows its own axis from the claimed feed;
    another axis's moves don't move it. Nothing reaches vJoy."""
    _save_response_curve(rig, A_X)
    editor = action_editor(A_X)
    x = move(A_X, int(0.5 * 32767))
    assert follows(editor, x), _state(editor)
    x2 = move(A_X, int(-0.7 * 32767))
    assert follows(editor, x2), _state(editor)

    move(A_Y, int(0.9 * 32767))  # another claimed axis
    _pump(lambda: False, 0.2)
    assert editor.liveValue == pytest.approx(x2, abs=1e-9), "followed another axis"
    assert rig.writes.items == [], "the live dot wrote to vJoy"
    assert tags(A_X) == ["response-curve", "map-to-vjoy"]


def test_claimed_axis_live_dot_run_on(rig: Rig) -> None:
    """Run on: the dot's output is what vJoy gets for the stick."""
    _save_response_curve(rig, A_X)
    editor = action_editor(A_X)
    rig.run()
    sent = rig.move(A_X, int(0.5 * 32767), A_X)
    x = stick_value(A_X)
    assert sent == pytest.approx(bent(x), abs=1e-6)
    assert follows(editor, x), _state(editor)
    assert editor.liveOutput == pytest.approx(sent, abs=1e-6)
    sent = rig.move(A_X, int(0.2 * 32767), A_X)
    assert follows(editor, stick_value(A_X)), _state(editor)
    assert editor.liveOutput == pytest.approx(sent, abs=1e-6)


@pytest.mark.parametrize("running", [False, True], ids=["run_off", "run_on"])
def test_unclaimed_axis_shows_no_live_value(
    rig: Rig, monkeypatch: pytest.MonkeyPatch, running: bool
) -> None:
    """02 S43: an axis not ticked in Module Setup is not heard: the editor
    shows no live value however the stick moves."""
    _save_response_curve(rig, A_X)
    claimed = _CLAIMED - {("axis", A_X)}

    def gate(guid: object, event_type: object, hid: object, **_: object) -> bool:
        if event_type == InputType.JoystickAxis:
            return ("axis", int(hid)) in claimed  # type: ignore[call-overload]
        return _gate(guid, event_type, hid)

    monkeypatch.setattr(runtime, "should_forward", gate)
    editor = action_editor(A_X)
    if running:
        rig.run()
    for part in (0.5, -0.4, 0.9):
        move(A_X, int(part * 32767))
    _pump(lambda: False, 0.3)
    assert _none(editor), f"an unclaimed axis showed a live value: {_state(editor)}"


def test_detached_editor_has_no_feed_of_its_own(rig: Rig) -> None:
    """The Sensitivity window's own editor (detached) moves only by
    setLive; switched off the window's flush, the stick doesn't move it."""
    from action_plugins.response_curve import ResponseCurveData
    from action_plugins.response_curve.model import ResponseCurveModel

    owner = QtCore.QObject()
    data = ResponseCurveData(InputType.JoystickAxis)
    editor = ResponseCurveModel.detached(data, owner)
    assert _none(editor)
    move(A_X, int(0.5 * 32767))
    _pump(lambda: False, 0.2)
    assert _none(editor), "a detached editor listened to the feed"
    editor.setLive(0.25)
    QtCore.QCoreApplication.processEvents()
    assert editor.liveValue == pytest.approx(0.25)
    assert editor.liveOutput == pytest.approx(0.25, abs=1e-6)  # default y = x
    editor.setLive(math.nan)
    QtCore.QCoreApplication.processEvents()
    assert _none(editor)
