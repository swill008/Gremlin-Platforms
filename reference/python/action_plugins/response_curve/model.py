# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Response Curve's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`ResponseCurveModel`, `Deadzone` and the dot
objects in the Rust UI module, H24 part b); the rules are in
native/crates/ui/src/action_editors/response_curve.rs. This keeps the data's
side: reading the action's curve and deadzone for the model, writing its
changes back, and the live dot's input feed."""

from __future__ import annotations

import logging
from typing import TYPE_CHECKING, Any, cast

from PySide6 import QtCore

from action_plugins.response_curve import ResponseCurveData
from gremlin import input_thread, rust_ui, spline
from gremlin.types import Event, InputType, Point2D
from gremlin.ui import rust_action_editors
from gremlin.ui.action_model import SequenceIndex

if TYPE_CHECKING:
    from gremlin.ui.rust_action_editors import RustEditor, _Record


_CURVE_NAMES = {
    spline.PiecewiseLinear: "Piecewise Linear",
    spline.CubicSpline: "Cubic Spline",
    spline.CubicBezierSpline: "Cubic Bezier Spline",
}
_CURVE_CLASSES = {name: cls for cls, name in _CURVE_NAMES.items()}


class _DetachedBinding(QtCore.QObject):
    """Stands in for the binding of a Response Curve that is in no profile
    (the Sensitivity window's private copy, 05 S155)."""

    behaviorChanged = QtCore.Signal()
    behavior_type = InputType.JoystickAxis


def _same_device(a: object, b: object) -> bool:
    if a == b:
        return True
    return str(a).strip("{}").lower() == str(b).strip("{}").lower()


def _xy(point: object) -> list:
    assert isinstance(point, Point2D)
    return [point.x, point.y]


def _curve_state(curve: spline.AbstractCurve, with_lookup: bool = False) -> dict:
    """The curve as the Rust editor reads it: its points as they are (and a
    Bezier curve's lookup when asked)."""
    state: dict[str, Any] = {
        "kind": _CURVE_NAMES[type(curve)],
        "symmetric": bool(curve.is_symmetric),
    }
    if isinstance(curve, spline.CubicBezierSpline):
        state["knots"] = [
            [
                _xy(cp.center),
                None if cp.handle_left is None else _xy(cp.handle_left),
                None if cp.handle_right is None else _xy(cp.handle_right),
            ]
            for cp in curve.control_points()
        ]
        if with_lookup:
            # The lookup the object holds: after a failed fit it is the old one,
            # and evaluation reads it (as Python's __call__ does).
            lookup = curve._lookup  # noqa: SLF001
            state["lookup"] = [[_xy(p) for _t, p in segment] for segment in lookup]
    else:
        state["points"] = [_xy(p) for p in curve.control_points()]
    return state


def _num(value: float | None) -> float:
    """A coordinate from the Rust editor: a NaN crosses as JSON null."""
    return float("nan") if value is None else value


def _point(values: list | None) -> Point2D | None:
    return None if values is None else Point2D(_num(values[0]), _num(values[1]))


def curve_of(state: dict) -> spline.AbstractCurve:
    """A new curve object holding the state's points (from keptCurves)."""
    curve = _CURVE_CLASSES[state["kind"]]()
    _fill(curve, state)
    return curve


def _fill(curve: spline.AbstractCurve, state: dict) -> None:
    """Puts the Rust editor's points into the curve object, as Python's own
    edits of it left it: the same object, its lookup rebuilt only when it
    can be (a failed fit kept the old one)."""
    curve._is_symmetric = bool(state["symmetric"])  # noqa: SLF001
    if isinstance(curve, spline.CubicBezierSpline):
        controls = [
            spline.CubicBezierSpline.ControlPoint(
                _point(center), _point(left), _point(right)
            )
            for center, left, right in state["knots"]
        ]
        curve._control_points = controls  # noqa: SLF001
        if state.get("fits", True):
            curve.fit()
    else:
        assert isinstance(curve, (spline.PiecewiseLinear, spline.CubicSpline))
        curve.points = [Point2D(_num(x), _num(y)) for x, y in state["points"]]
        curve.fit()


def _data(rec: _Record) -> ResponseCurveData:
    data = rec.data
    assert isinstance(data, ResponseCurveData)
    return data


def _snapshot(data: ResponseCurveData) -> tuple:
    """The data as the editor last saw it: the curve object, its points, the
    deadzone and the lookup list object (a fit makes a new one)."""
    curve = data.curve
    lookup = getattr(curve, "_lookup", None)
    return (curve, _curve_state(curve), list(data.deadzone), lookup)


def _rc_state(rec: _Record) -> dict | None:
    """The data for the editor: None when it is as the editor last saw it;
    `new_object` when the data holds another curve object."""
    data = _data(rec)
    snap = rec.extra.get("snap")
    now = _snapshot(data)
    if (
        isinstance(snap, tuple)
        and snap[0] is now[0]
        and snap[1] == now[1]
        and snap[2] == now[2]
        and snap[3] is now[3]
    ):
        return None
    rec.extra["snap"] = now
    return {
        "curve": _curve_state(now[0], with_lookup=True),
        "deadzone": now[2],
        "new_object": not isinstance(snap, tuple) or snap[0] is not now[0],
        "detached": isinstance(rec.binding, _DetachedBinding),
    }


def _rc_write(rec: _Record, state: dict, replace: bool) -> None:
    """The editor's changes into the data: the deadzone in place (the
    editor's note_edit counts it), a new curve object by assignment (which
    counts the edit, as Python's own did), else the same object changed."""
    data = _data(rec)
    for i, value in enumerate(state["deadzone"]):
        if data.deadzone[i] != value:
            data.deadzone[i] = value
    if replace:
        curve = _CURVE_CLASSES[state["curve"]["kind"]]()
        _fill(curve, state["curve"])
        data.curve = curve
    else:
        _fill(data.curve, state["curve"])
    rec.extra["snap"] = _snapshot(data)


def _qml_path(_rec: _Record) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:response_curve/ResponseCurveAction.qml").fileName()
    )


def _behavior(rec: _Record) -> str:
    if isinstance(rec.binding, _DetachedBinding):
        return "axis"
    parent = rec.binding.get_action_model_by_sidx(rec.parent_index.index)
    return str(parent.actionBehavior)


# ---- the live dot's input feed (05 S155) ----------------------------------


def _connect_feed(rec: _Record) -> None:
    """Attached: the binding's own axis from the claimed input module feed,
    from the first read (the editor is shown) until dispose."""
    if rec.extra.get("feed") is not None or isinstance(rec.binding, _DetachedBinding):
        return
    item = getattr(
        getattr(rec.binding, "input_item_binding", None), "input_item", None
    )
    if item is None or item.input_type != InputType.JoystickAxis:
        return
    try:
        from gremlin.modules.runtime import InputModuleRuntime

        feed: Any = InputModuleRuntime()
        handler = _FeedHandler(rec)
        # Emitted on the input thread: queued to this main-thread object.
        feed.event.connect(
            handler.on_event,
            QtCore.Qt.ConnectionType.AutoConnection
            if input_thread.is_inline()
            else QtCore.Qt.ConnectionType.QueuedConnection,
        )
        rec.extra["feed"] = (feed, handler)
    except Exception:  # noqa: BLE001 - no input feed (tests)
        logging.getLogger("system").debug("Response Curve: no live input feed")


class _FeedHandler(QtCore.QObject):
    """`_on_event` on the main thread: this input's axis values to the
    editor's live dot (the Rust model's 33 ms timer sends at most one
    repaint per period)."""

    def __init__(self, rec: _Record) -> None:
        super().__init__(rec.qobject)
        self._rec = rec
        self._handle = rec.handle

    @QtCore.Slot(object)
    def on_event(self, event: Event) -> None:
        if event is None or getattr(event, "synthetic", False):
            return
        if event.event_type != InputType.JoystickAxis:
            return
        item = self._rec.binding.input_item_binding.input_item
        if event.identifier != item.input_id:
            return
        if not _same_device(event.device_guid, item.device_id):
            return
        try:
            value = float(event.value)  # type: ignore[arg-type]
        except (TypeError, ValueError):
            return
        # TEMP (TMP-6): removed at J3 (the switch); Python editor model over Rust
        rust_ui.load().rc_live_event(self._handle, value)


def _dispose(rec: _Record) -> None:
    found = rec.extra.pop("feed", None)
    if found is None:
        return
    feed, handler = cast(tuple, found)
    try:
        feed.event.disconnect(handler.on_event)
    except (RuntimeError, TypeError):
        pass


rust_action_editors.register_tag(
    "response-curve",
    {
        "qml_path": _qml_path,
        "behavior": _behavior,
        "rc_state": _rc_state,
        "rc_write": _rc_write,
        "rc_connect_feed": _connect_feed,
        "dispose": _dispose,
        "detached": lambda rec: isinstance(rec.binding, _DetachedBinding),
    },
)


class _ResponseCurveEditor(rust_action_editors.RustModel):
    """`model` of Response Curve: the Rust editor, attached or detached."""

    def detached(
        self, data: ResponseCurveData, parent: QtCore.QObject
    ) -> RustEditor:
        """The same editor on data that is in no profile: no binding, and
        edits don't tell the program a profile action changed; edited
        says so to the owner instead."""
        binding: Any = _DetachedBinding(parent)
        index = SequenceIndex(None, None, 0)
        return self(data, binding, index, index, parent)


def kept_curves(editor: RustEditor) -> dict[str, spline.AbstractCurve]:
    """`keptCurves()`: copies of every Curve type's kept curve by type name,
    the current curve included (for an Undo snapshot)."""
    pairs = rust_ui.load().rc_kept_curves(editor.handle)
    return {name: curve_of(state) for name, state in pairs}


def restore_kept(editor: RustEditor, kept: dict[str, spline.AbstractCurve]) -> None:
    """`restoreKept(kept)`: replaces the kept curves with copies of kept
    (from keptCurves); the current curve is not touched."""
    pairs = [(name, _curve_state(curve)) for name, curve in kept.items()]
    rust_ui.load().rc_restore_kept(editor.handle, pairs)


rust_action_editors.register_methods(
    "response-curve", {"keptCurves": kept_curves, "restoreKept": restore_kept}
)

ResponseCurveModel = _ResponseCurveEditor("response-curve", "ResponseCurveModel")

model = ResponseCurveModel
