# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

import copy
import enum
import logging
import math
from collections.abc import Iterable
from typing import (
    TYPE_CHECKING,
    Any,
    List,
    NamedTuple,
    Optional,
    cast,
    override,
)
from xml.etree import ElementTree

from PySide6 import (
    QtCore,
    QtQml,
)

from gremlin import (
    input_thread,
    references,
    spline,
    trace,
    util,
)
from gremlin.axis_shaping import deadzone
from gremlin.base_classes import (
    AbstractActionData,
    AbstractFunctor,
    UserFeedback,
    Value,
)
from gremlin.edits import note_edit
from gremlin.error import (
    GremlinError,
    ProfileError,
)
from gremlin.profile import Library
from gremlin.types import (
    ActionProperty,
    Event,
    InputType,
    Point2D,
    PropertyType,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    import gremlin.ui.type_aliases as ta
    from gremlin.ui.profile import InputItemBindingModel


QML_IMPORT_NAME = "Gremlin.ActionPlugins"
QML_IMPORT_MAJOR_VERSION = 1


class DeadzoneIndex(enum.Enum):
    """Index of a specific deadzone marker in the deadzone list in
    ResponseCurveData."""

    LOW = 0
    CENTER_LOW = 1
    CENTER_HIGH = 2
    HIGH = 3


class ResponseCurveFunctor(AbstractFunctor):
    """Implements the function executed for the response curve at runtime."""

    def __init__(self, action: ResponseCurveData) -> None:
        super().__init__(action)

    @override
    def __call__(
        self,
        event: Event,
        value: Value,
        properties: List[ActionProperty] = [],
    ) -> None:
        value.current = response_value(self.data, value.current)  # type: ignore[arg-type]


def response_value(data: ResponseCurveData, value: float) -> float:
    """The axis value after a Response Curve: its deadzone, then its curve.
    The functor and the Sensitivity window's Advanced curve (05 S155,
    S160) both use this."""
    dz_value = deadzone(
        value,
        data.deadzone[DeadzoneIndex.LOW.value],
        data.deadzone[DeadzoneIndex.CENTER_LOW.value],
        data.deadzone[DeadzoneIndex.CENTER_HIGH.value],
        data.deadzone[DeadzoneIndex.HIGH.value],
    )
    return data.curve(dz_value)


def curve_copy(data: ResponseCurveData) -> ResponseCurveData:
    """A new Response Curve (own id) with the same deadzone and curve, sharing
    nothing with data."""
    new = ResponseCurveData(InputType.JoystickAxis)
    new.deadzone = list(data.deadzone)
    new.curve = copy.deepcopy(data.curve)
    return new


@QtQml.QmlElement
class Deadzone(QtCore.QObject):
    changed = QtCore.Signal()
    lowModified = QtCore.Signal(float)
    centerLowModified = QtCore.Signal(float)
    centerHighModified = QtCore.Signal(float)
    highModified = QtCore.Signal(float)

    def __init__(self, data: ResponseCurveData, parent: ta.OQO = None) -> None:
        super().__init__(parent)

        self._data = data

    def _get_value(self, index: DeadzoneIndex) -> float:
        return self._data.deadzone[index.value]

    def _set_value(self, index: DeadzoneIndex, value: float) -> None:
        lookup = {
            DeadzoneIndex.LOW: self.lowModified,
            DeadzoneIndex.CENTER_LOW: self.centerLowModified,
            DeadzoneIndex.CENTER_HIGH: self.centerHighModified,
            DeadzoneIndex.HIGH: self.highModified,
        }
        if value != self._data.deadzone[index.value]:
            self._data.deadzone[index.value] = value
            note_edit()
            lookup[index].emit(value)

    low = QtCore.Property(
        float,
        fget=lambda cls: Deadzone._get_value(cls, DeadzoneIndex.LOW),
        fset=lambda cls, value: Deadzone._set_value(cls, DeadzoneIndex.LOW, value),
        notify=lowModified,
    )

    centerLow = QtCore.Property(
        float,
        fget=lambda cls: Deadzone._get_value(cls, DeadzoneIndex.CENTER_LOW),
        fset=lambda cls, value: Deadzone._set_value(
            cls, DeadzoneIndex.CENTER_LOW, value
        ),
        notify=centerLowModified,
    )

    centerHigh = QtCore.Property(
        float,
        fget=lambda cls: Deadzone._get_value(cls, DeadzoneIndex.CENTER_HIGH),
        fset=lambda cls, value: Deadzone._set_value(
            cls, DeadzoneIndex.CENTER_HIGH, value
        ),
        notify=centerHighModified,
    )

    high = QtCore.Property(
        float,
        fget=lambda cls: Deadzone._get_value(cls, DeadzoneIndex.HIGH),
        fset=lambda cls, value: Deadzone._set_value(cls, DeadzoneIndex.HIGH, value),
        notify=highModified,
    )


class ControlPoint(QtCore.QObject):
    changed = QtCore.Signal()

    def __init__(
        self,
        center: Optional[QtCore.QPointF] = None,
        handle_left: Optional[QtCore.QPointF] = None,
        handle_right: Optional[QtCore.QPointF] = None,
        parent: Optional[QtCore.QObject] = None,
    ) -> None:
        super().__init__(parent)
        self._center = center
        self._handle_left = handle_left
        self._handle_right = handle_right

    def set_points(
        self,
        center: Optional[QtCore.QPointF],
        handle_left: Optional[QtCore.QPointF] = None,
        handle_right: Optional[QtCore.QPointF] = None,
    ) -> None:
        """Moves the point and its handles; changed only when they differ."""
        new = (center, handle_left, handle_right)
        if new != (self._center, self._handle_left, self._handle_right):
            self._center, self._handle_left, self._handle_right = new
            self.changed.emit()

    @QtCore.Property(QtCore.QPointF, notify=changed)
    def center(self) -> QtCore.QPointF:
        return self._center

    @QtCore.Property(QtCore.QPointF, notify=changed)
    def handleLeft(self) -> QtCore.QPointF | None:
        return self._handle_left

    @QtCore.Property(QtCore.QPointF, notify=changed)
    def handleRight(self) -> QtCore.QPointF | None:
        return self._handle_right

    @QtCore.Property(bool, notify=changed)
    def hasHandles(self) -> bool:
        return self._handle_left is not None or self._handle_right is not None

    @QtCore.Property(bool, notify=changed)
    def hasLeft(self) -> bool:
        return self._handle_left is not None

    @QtCore.Property(bool, notify=changed)
    def hasRight(self) -> bool:
        return self._handle_right is not None


def _curve_points(curve: spline.AbstractCurve) -> list[tuple[float, float]]:
    """The curve's points, without Bezier handles."""
    points = []
    for cp in curve.control_points():
        center = getattr(cp, "center", cp)
        points.append((center.x, center.y))
    return sorted(points)


def converted_curve(
    curve: spline.AbstractCurve, curve_type: type[spline.AbstractCurve]
) -> spline.AbstractCurve:
    """A curve of curve_type through the same points (Symmetric kept).

    A Bezier curve gets smooth handles along the slope at each point
    (spline.bezier_through), so the shape keeps its curve and a straight
    line stays straight.
    """
    points = _curve_points(curve)
    if len(points) < 2:
        new = curve_type()
    elif curve_type is spline.CubicBezierSpline:
        new = spline.bezier_through(points)
    else:
        new = curve_type(points)
    new.is_symmetric = curve.is_symmetric
    return new


# The default shape of every Curve type (user 2026-12-06, D-05-DEFAULT-SHAPE):
# the gentle S y = 0.5 x + 0.5 x^3. The Bezier slopes (2.0, 0.5, 2.0) are the
# S's own slope at x = -1, 0 and 1, so all three types draw the same curve.
_DEFAULT_S_POINTS = [
    (-1.0, -1.0),
    (-0.5, -0.3125),
    (0.0, 0.0),
    (0.5, 0.3125),
    (1.0, 1.0),
]
_DEFAULT_BEZIER_POINTS = [(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)]
_DEFAULT_BEZIER_SLOPES = [2.0, 0.5, 2.0]


def default_curve(curve_type: type[spline.AbstractCurve]) -> spline.AbstractCurve:
    """The default shape of a Curve type: a gentle S, in the type's own style.

    Picking a type in the editor loads this in place of the shaped curve.
    The caller keeps the Symmetric flag.
    """
    if curve_type is spline.CubicBezierSpline:
        return spline.bezier_through(_DEFAULT_BEZIER_POINTS, _DEFAULT_BEZIER_SLOPES)
    return curve_type(list(_DEFAULT_S_POINTS))


def _middle_index(curve: spline.AbstractCurve) -> int:
    """The index of the control point nearest the middle (x = 0)."""
    xs = [x for x, _ in _curve_points(curve)]
    return min(range(len(xs)), key=lambda i: abs(xs[i]))


# (center, left handle, right handle) of one control point.
_PointValues = tuple[QtCore.QPointF, Optional[QtCore.QPointF], Optional[QtCore.QPointF]]


# Closest two points may come along x (a Bezier segment of no width has no
# slope to read).
_MIN_GAP = 1e-3

# Shift + drag scaling: the smallest factor (1 %), and the smallest |y| at
# the press that can be scaled from (about 0: a plain drag instead).
_SCALE_MIN = 0.01
_SCALE_MIN_START = 1e-3


class _Scale(NamedTuple):
    """A Shift + drag: the dragged item's y at the press, every y of the
    curve at the press (in _curve_ys order) and the factor now."""

    start_y: float
    ys: list[float]
    factor: float


def _curve_ys(curve: spline.AbstractCurve) -> list[Point2D]:
    """Every point of the curve that has a y to scale: each point's center
    and a Bezier point's handles, in a fixed order."""
    found: list[Point2D] = []
    for cp in curve.control_points():
        if isinstance(cp, spline.CubicBezierSpline.ControlPoint):
            for p in (cp.center, cp.handle_left, cp.handle_right):
                if p is not None:
                    found.append(p)
        else:
            found.append(cp)
    return found


_CURVE_NAMES = {
    spline.PiecewiseLinear: "Piecewise Linear",
    spline.CubicSpline: "Cubic Spline",
    spline.CubicBezierSpline: "Cubic Bezier Spline",
}


def _trace(text: str) -> None:
    """A WINDOW trace line for the editor; only while the Window row is on."""
    if trace.window_on():
        trace.window("Response Curve", text)


def _center(point: Point2D | spline.CubicBezierSpline.ControlPoint) -> Point2D:
    """A point's place: a Bezier point's center, else the point itself."""
    if isinstance(point, spline.CubicBezierSpline.ControlPoint):
        assert point.center is not None
        return point.center
    return point


def _same_device(a: object, b: object) -> bool:
    if a == b:
        return True
    return str(a).strip("{}").lower() == str(b).strip("{}").lower()


class _DetachedBinding(QtCore.QObject):
    """Stands in for the binding of a Response Curve that is in no profile
    (the Sensitivity window's private copy, 05 S155)."""

    behaviorChanged = QtCore.Signal()
    behavior_type = InputType.JoystickAxis


class ResponseCurveModel(ActionModel):
    changed = QtCore.Signal()
    deadzoneChanged = QtCore.Signal()
    curveChanged = QtCore.Signal()
    controlPointChanged = QtCore.Signal()
    selectedPointChanged = QtCore.Signal()
    # A detached editor's data changed (or may have): its owner reads it.
    edited = QtCore.Signal()
    # Live dot and drawing options (05 S155): shown only, never an edit.
    liveChanged = QtCore.Signal()
    liveInUseChanged = QtCore.Signal()
    curveColorChanged = QtCore.Signal()
    extraCurvesChanged = QtCore.Signal()
    showUnchangedChanged = QtCore.Signal()
    display_only_signals = frozenset(
        {
            "liveChanged",
            "liveInUseChanged",
            "curveColorChanged",
            "extraCurvesChanged",
            "showUnchangedChanged",
        }
    )

    @classmethod
    def detached(
        cls, data: ResponseCurveData, parent: QtCore.QObject
    ) -> ResponseCurveModel:
        """The same editor on data that is in no profile: no binding, and
        edits don't tell the program a profile action changed; edited
        says so to the owner instead."""
        binding: Any = _DetachedBinding(parent)
        index = SequenceIndex(None, None, 0)
        return cls(data, binding, index, index, parent)

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)

        self.widget_size = 400
        self._selected_point = 0
        # Reused on every read of controlPoints / deadzone (QML reads them
        # often); new objects each time piled up until the model went away.
        self._control_points: List[ControlPoint] = []
        # The curve the cached points were made for: a new curve (type
        # change, undo, restore) gets new objects, so QML makes new dots.
        self._points_curve: Any = None
        # (kind, index) of a drag in progress, traced when it ends.
        self._dragging: tuple[str, int] | None = None
        # A Shift + drag in progress: the curve's y values at the press.
        self._scale: _Scale | None = None
        self._deadzone: Optional[Deadzone] = None
        self._detached = isinstance(binding_model, _DetachedBinding)
        self._live = math.nan
        self._live_pending: float | None = None
        self._live_in_use = True
        self._curve_color = ""
        self._extra_curves: list = []
        self._show_unchanged = False
        self._feed: Any = None
        # Kept edits (contract round 5): each Curve type's last curve while
        # this editor exists (copies; never saved, the data holds only the
        # selected curve).
        self._kept: dict[type, spline.AbstractCurve] = {}
        # Live dot: at most one repaint per 33 ms (as the row's green bar).
        self._live_timer = QtCore.QTimer(self)
        self._live_timer.setInterval(33)
        self._live_timer.setSingleShot(True)
        self._live_timer.timeout.connect(self._flush_live)
        # Output follows edits of the curve and the deadzone.
        self.curveChanged.connect(self.liveChanged)
        self.controlPointChanged.connect(self.liveChanged)
        # TODO: Find a better way, likely have the data class store symmetry
        #   mode information.
        # self._set_is_symmetric(True)

    @property
    def _curve(self) -> spline.AbstractCurve:
        return cast(ResponseCurveData, self._data).curve

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile(
                "core_plugins:response_curve/ResponseCurveAction.qml"
            ).fileName()
        )

    def _action_behavior(self) -> str:
        if self._detached:
            return "axis"
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    @QtCore.Slot()
    def _action_edited(self) -> None:
        if self._detached:
            self.edited.emit()
        else:
            super()._action_edited()

    def dispose(self) -> None:
        self._disconnect_feed()
        super().dispose()

    # Live dot (05 S155). Attached: the binding's own axis from the claimed
    # input module feed, from the first read (the editor is shown) until
    # dispose. Detached: the owner calls setLive.

    def _connect_feed(self) -> None:
        if self._feed is not None or self._detached:
            return
        item = getattr(
            getattr(self._binding_model, "input_item_binding", None),
            "input_item",
            None,
        )
        if item is None or item.input_type != InputType.JoystickAxis:
            return
        try:
            from gremlin.modules.runtime import InputModuleRuntime

            feed: Any = InputModuleRuntime()
            # Emitted on the input thread: queued to this main-thread object.
            feed.event.connect(
                self._on_event,
                QtCore.Qt.ConnectionType.AutoConnection
                if input_thread.is_inline()
                else QtCore.Qt.ConnectionType.QueuedConnection,
            )
            self._feed = feed
        except Exception:  # noqa: BLE001 - no input feed (tests)
            logging.getLogger("system").debug("Response Curve: no live input feed")

    def _disconnect_feed(self) -> None:
        feed, self._feed = self._feed, None
        if feed is None:
            return
        try:
            feed.event.disconnect(self._on_event)
        except (RuntimeError, TypeError):
            pass

    @QtCore.Slot(object)
    def _on_event(self, event: Event) -> None:
        if event is None or getattr(event, "synthetic", False):
            return
        if event.event_type != InputType.JoystickAxis:
            return
        item = self._binding_model.input_item_binding.input_item
        if event.identifier != item.input_id:
            return
        if not _same_device(event.device_guid, item.device_id):
            return
        try:
            value = float(event.value)  # type: ignore[arg-type]
        except (TypeError, ValueError):
            return
        self._live_pending = value
        if not self._live_timer.isActive():
            self._live_timer.start()

    @QtCore.Slot()
    def _flush_live(self) -> None:
        if self._live_pending is None:
            return
        value, self._live_pending = self._live_pending, None
        self.setLive(value)

    @QtCore.Slot(float)
    def setLive(self, value: float) -> None:
        """The stick value (-1..1); NaN for none."""
        value = float(value)
        if not math.isnan(value):
            value = max(-1.0, min(1.0, value))
        if value == self._live or (math.isnan(value) and math.isnan(self._live)):
            return
        self._live = value
        self.liveChanged.emit()

    def _get_live_value(self) -> float:
        self._connect_feed()
        return self._live

    def _get_live_output(self) -> float:
        if math.isnan(self._live):
            return math.nan
        data = cast(ResponseCurveData, self._data)
        return response_value(data, self._live)

    @QtCore.Slot(bool)
    def setLiveInUse(self, value: bool) -> None:
        """False: the dot is hollow (its curve is not the one in use)."""
        if bool(value) != self._live_in_use:
            self._live_in_use = bool(value)
            self.liveInUseChanged.emit()

    @QtCore.Slot(str)
    def setCurveColor(self, value: str) -> None:
        """The curve line's colour; "" for the editor's own grey."""
        if value != self._curve_color:
            self._curve_color = value
            self.curveColorChanged.emit()

    @QtCore.Slot(list)
    def setExtraCurves(self, value: list) -> None:
        """Curves drawn faint, not editable:
        [{"points": [[x, y], ...], "color": str}, ...]."""
        value = list(value)
        if value != self._extra_curves:
            self._extra_curves = value
            self.extraCurvesChanged.emit()

    @QtCore.Slot(bool)
    def setShowUnchanged(self, value: bool) -> None:
        """Draw the dashed Unchanged (output = stick) line."""
        if bool(value) != self._show_unchanged:
            self._show_unchanged = bool(value)
            self.showUnchangedChanged.emit()

    liveValue = QtCore.Property(
        float, fget=_get_live_value, fset=setLive, notify=liveChanged
    )
    liveOutput = QtCore.Property(float, fget=_get_live_output, notify=liveChanged)
    liveInUse = QtCore.Property(
        bool,
        fget=lambda self: self._live_in_use,
        fset=setLiveInUse,
        notify=liveInUseChanged,
    )
    curveColor = QtCore.Property(
        str,
        fget=lambda self: self._curve_color,
        fset=setCurveColor,
        notify=curveColorChanged,
    )
    extraCurves = QtCore.Property(
        list,
        fget=lambda self: self._extra_curves,
        fset=setExtraCurves,
        notify=extraCurvesChanged,
    )
    showUnchanged = QtCore.Property(
        bool,
        fget=lambda self: self._show_unchanged,
        fset=setShowUnchanged,
        notify=showUnchangedChanged,
    )

    @QtCore.Property(Deadzone, notify=deadzoneChanged)
    def deadzone(self) -> Deadzone:
        if self._deadzone is None:
            self._deadzone = Deadzone(self._data, self)
            for notice in (
                self._deadzone.lowModified,
                self._deadzone.centerLowModified,
                self._deadzone.centerHighModified,
                self._deadzone.highModified,
            ):
                notice.connect(self.liveChanged)
            if self._detached:
                for notice in (
                    self._deadzone.lowModified,
                    self._deadzone.centerLowModified,
                    self._deadzone.centerHighModified,
                    self._deadzone.highModified,
                ):
                    notice.connect(self.edited)
        return self._deadzone

    @QtCore.Property(QtCore.QPointF, notify=selectedPointChanged)
    def selectedPointCoord(self) -> QtCore.QPointF:
        point = self._data.curve.control_points()[self._selected_point]
        if type(self._data.curve) in [spline.PiecewiseLinear, spline.CubicSpline]:
            return QtCore.QPointF(point.x, point.y)
        elif isinstance(self._data.curve, spline.CubicBezierSpline):
            return QtCore.QPointF(point.center.x, point.center.y)
        else:
            raise GremlinError(
                f"Invalid curve type encountered {str(type(self._data.curve))}"
            )

    @QtCore.Slot(float, float)
    def addControlPoint(self, x: float, y: float) -> None:
        self._data.curve.add_control_point(x, y)
        _trace(f"point added at ({x:.3f}, {y:.3f})")
        self.controlPointChanged.emit()
        self.curveChanged.emit()
        self.selectedPointChanged.emit()

    @QtCore.Slot(int)
    def removeControlPoint(self, idx: int) -> None:
        count = len(self._curve.control_points())
        self._data.curve.remove_control_point(idx)
        if len(self._curve.control_points()) != count:
            _trace(f"point {idx} deleted")
        self._set_selected_point(0)
        self.redrawElements()

    @QtCore.Slot(float, float, int, bool)
    def setControlPoint(
        self, x: float, y: float, idx: int, is_drag_event: bool
    ) -> None:
        if isinstance(self._curve, spline.CubicBezierSpline):
            # A Bezier point is moved by its center, handles with it.
            self.setControlHandle(x, y, idx, "center", is_drag_event)
            return
        moved = self._allowed_move(x, y, idx)
        if moved is None:
            return
        x, y = moved
        self._data.curve.set_control_point(x, y, idx)
        self._note_drag("point", idx, is_drag_event)
        self.curveChanged.emit()
        self.selectedPointChanged.emit()
        if not is_drag_event:
            self.controlPointChanged.emit()

    @QtCore.Slot(float, float, int, str, bool)
    def setControlHandle(
        self, x: float, y: float, idx: int, handle: str, is_drag_event: bool
    ) -> None:
        points = self._data.curve.control_points()
        if not 0 <= idx < len(points):
            return
        control = points[idx]
        if handle == "center":
            moved = self._allowed_move(x, y, idx)
            if moved is None:
                return
            x, y = moved
            dx = x - control.center.x
            dy = y - control.center.y
            self._move_control_center(control, dx, dy)
            if self._data.curve.is_symmetric:
                self._move_control_center(points[len(points) - idx - 1], -dx, -dy)
            self.selectedPointChanged.emit()
            if not is_drag_event:
                self.controlPointChanged.emit()
        if handle == "left" and control.handle_left:
            dx = x - control.handle_left.x
            dy = y - control.handle_left.y
            self._move_control_handle(control.handle_left, dx, dy)
            if self._data.curve.is_symmetric:
                self._move_control_handle(
                    points[len(points) - idx - 1].handle_right, -dx, -dy
                )
        elif handle == "right" and control.handle_right:
            dx = x - control.handle_right.x
            dy = y - control.handle_right.y
            self._move_control_handle(control.handle_right, dx, dy)
            if self._data.curve.is_symmetric:
                self._move_control_handle(
                    points[len(points) - idx - 1].handle_left, -dx, -dy
                )
        self._data.curve.fit()
        self._note_drag(
            "point" if handle == "center" else f"{handle} handle", idx, is_drag_event
        )
        self.curveChanged.emit()

    def _allowed_move(self, x: float, y: float, idx: int) -> tuple[float, float] | None:
        """(x, y) for point idx as the editor allows it, or None for no move.

        End points stay at x = -1 / +1, a point stays between its neighbours,
        and the middle point of a symmetric curve with an odd count stays put
        (as a drag on the grid does)."""
        points = self._curve.control_points()
        n = len(points)
        if not 0 <= idx < n:
            return None
        x = util.clamp(float(x), -1.0, 1.0)
        y = util.clamp(float(y), -1.0, 1.0)
        if self._curve.is_symmetric and n % 2 and idx == n // 2:
            return None
        if idx == 0:
            x = -1.0
        elif idx == n - 1:
            x = 1.0
        else:
            low = _center(points[idx - 1]).x + _MIN_GAP
            high = _center(points[idx + 1]).x - _MIN_GAP
            if self._curve.is_symmetric and idx != n - 1 - idx:
                # The mirror point moves to -x: keep it between its own.
                mirror = n - 1 - idx
                if 0 < mirror < n - 1:
                    low = max(low, -(_center(points[mirror + 1]).x - _MIN_GAP))
                    high = min(high, -(_center(points[mirror - 1]).x + _MIN_GAP))
            if low > high:
                x = _center(points[idx]).x
            else:
                x = util.clamp(x, low, high)
        return x, y

    def _note_drag(self, kind: str, idx: int, is_drag_event: bool) -> None:
        """Remembers a drag for its end trace; a one-off move traces now."""
        if is_drag_event:
            self._dragging = (kind, idx)
        else:
            self._trace_moved(kind, idx)

    def _trace_moved(self, kind: str, idx: int) -> None:
        if not trace.window_on():
            return
        points = self._curve.control_points()
        if not 0 <= idx < len(points):
            return
        cp = points[idx]
        at = _center(cp)
        if isinstance(cp, spline.CubicBezierSpline.ControlPoint):
            if kind == "left handle":
                at = cp.handle_left or at
            elif kind == "right handle":
                at = cp.handle_right or at
        _trace(f"{kind} {idx} moved to ({at.x:.3f}, {at.y:.3f})")

    @QtCore.Slot(float, float)
    def updateSelectedPoint(self, x: float, y: float) -> None:
        if type(self._data.curve) in [spline.PiecewiseLinear, spline.CubicSpline]:
            self.setControlPoint(x, y, self._selected_point, False)
        elif isinstance(self._data.curve, spline.CubicBezierSpline):
            self.setControlHandle(x, y, self._selected_point, "center", False)

    @QtCore.Slot(int)
    def setWidgetSize(self, size: int) -> None:
        self.widget_size = size
        self.curveChanged.emit()
        self.controlPointChanged.emit()

    @QtCore.Slot()
    def invertCurve(self) -> None:
        self._data.curve.invert()
        _trace("Invert Curve")
        self.curveChanged.emit()
        self.controlPointChanged.emit()
        self.selectedPointChanged.emit()

    @QtCore.Slot()
    def resetToDefault(self) -> None:
        """The curve type's default shape (the gentle S); Symmetric kept,
        the deadzone untouched (contract round 3, 2-Advanced)."""
        data = cast(ResponseCurveData, self._data)
        curve = default_curve(type(data.curve))
        curve.is_symmetric = data.curve.is_symmetric
        data.curve = curve
        # The kept copy goes too: back on this type later gives the default.
        self._kept.pop(type(curve), None)
        _trace("reset to default")
        self._selected_point = _middle_index(curve)
        self.selectedPointChanged.emit()
        self.curveChanged.emit()
        self.controlPointChanged.emit()

    @QtCore.Slot(float, float)
    def traceMissedPress(self, x: float, y: float) -> None:
        """A press on the grid that hit no point or handle: where it was and
        the nearest point or handle (WINDOW trace only)."""
        if not trace.window_on():
            return
        best: tuple[float, str, int, QtCore.QPointF] | None = None
        for i, values in enumerate(self._curve_point_values()):
            for kind, at in zip(("point", "left handle", "right handle"), values):
                if at is None:
                    continue
                d = math.hypot(at.x() - x, at.y() - y)
                if best is None or d < best[0]:
                    best = (d, kind, i, at)
        text = f"press missed at ({x:.3f}, {y:.3f})"
        if best is not None:
            d, kind, i, at = best
            px = d * self.widget_size / 2.0
            text += f"; nearest {kind} {i} at ({at.x():.3f}, {at.y():.3f}), {px:.0f} px"
        _trace(text)

    @QtCore.Slot(int, str, result=bool)
    def beginScale(self, idx: int, kind: str) -> bool:
        """Shift + drag on point idx ("center") or its "left" / "right"
        handle: the whole curve will scale toward y = 0 (contract round 4,
        item 2). False (a plain drag then) when that item's y is about 0."""
        self._scale = None
        points = self._curve.control_points()
        if not 0 <= idx < len(points):
            return False
        cp = points[idx]
        at = _center(cp)
        if isinstance(cp, spline.CubicBezierSpline.ControlPoint):
            if kind == "left" and cp.handle_left is not None:
                at = cp.handle_left
            elif kind == "right" and cp.handle_right is not None:
                at = cp.handle_right
        if abs(at.y) < _SCALE_MIN_START:
            return False
        ys = [p.y for p in _curve_ys(self._curve)]
        self._scale = _Scale(at.y, ys, 1.0)
        return True

    @QtCore.Slot(float)
    def scaleTo(self, y: float) -> None:
        """The dragged item is now at y: every y (points and Bezier handles)
        becomes its value at the press times y / its y at the press, kept
        within 1 % and what keeps all inside -1..1."""
        scale = self._scale
        if scale is None:
            return
        factor = float(y) / scale.start_y
        largest = max((abs(v) for v in scale.ys), default=0.0)
        # Up to what keeps every y inside -1..1 (never below 1: a handle
        # already outside only stops the curve growing).
        high = max(1.0, 1.0 / largest) if largest > 0.0 else 1.0
        factor = util.clamp(factor, _SCALE_MIN, high)
        for p, v in zip(_curve_ys(self._curve), scale.ys):
            p.y = v * factor
        self._scale = _Scale(scale.start_y, scale.ys, factor)
        self._data.curve.fit()
        # The dots follow their values (no controlPointChanged: that rebuilds
        # the dots under the held mouse).
        self._get_control_points()
        self.curveChanged.emit()
        self.selectedPointChanged.emit()

    @QtCore.Slot()
    def redrawElements(self) -> None:
        # Called on a point's or handle's release: a drag has ended.
        scale, self._scale = self._scale, None
        if scale is not None and scale.factor != 1.0:
            _trace(f"scaled to {scale.factor * 100:.0f} %")
        dragging, self._dragging = self._dragging, None
        if dragging is not None:
            self._trace_moved(*dragging)
        self.changed.emit()
        self.curveChanged.emit()
        self.controlPointChanged.emit()

    def _move_control_center(
        self, control: spline.CubicBezierSpline.ControlPoint, dx: float, dy: float
    ) -> None:
        """Modifies a control point and it's handles based on a delta movement.

        Args:
            control: the control point to modify
            dx: change in x direction
            dy: change in y direction
        """
        # Move the handles such that they retain their relative position to
        # the center control
        if control.handle_left:
            control.handle_left.x += dx
            control.handle_left.y += dy
        if control.handle_right:
            control.handle_right.x += dx
            control.handle_right.y += dy
        control.center.x += dx
        control.center.y += dy

    def _move_control_handle(
        self, handle: QtCore.QPointF, dx: float, dy: float
    ) -> None:
        """Modifies a control handle based on a delta movement.

        Args:
            handle: point representing the control handle
            dx: change in x direction
            dy: change in y direction
        """
        handle.x += dx
        handle.y += dy

    def _get_line_points(self) -> List[QtCore.QPointF]:
        points = []
        scaling_factor = self.widget_size / 2.0
        for i in range(-100, 101):
            points.append(
                QtCore.QPointF(
                    (i / 100.0 + 1) * scaling_factor,
                    self.widget_size
                    - (self._data.curve(i / 100.0) + 1) * scaling_factor,
                )
            )
        return points

    def _curve_point_values(self) -> list[_PointValues]:
        """(center, left handle, right handle) of each point of the curve."""
        if type(self._data.curve) in [spline.PiecewiseLinear, spline.CubicSpline]:
            return [
                (QtCore.QPointF(p.x, p.y), None, None)
                for p in self._data.curve.control_points()
            ]
        elif isinstance(self._data.curve, spline.CubicBezierSpline):
            values = []
            for p in self._data.curve.control_points():
                center = QtCore.QPointF(p.center.x, p.center.y)
                left = None
                if p.handle_left is not None:
                    left = QtCore.QPointF(p.handle_left.x, p.handle_left.y)
                right = None
                if p.handle_right is not None:
                    right = QtCore.QPointF(p.handle_right.x, p.handle_right.y)
                values.append((center, left, right))
            return values
        else:
            raise GremlinError(
                f"Invalid curve type encountered {str(type(self._data.curve))}"
            )

    def _get_control_points(self) -> List[ControlPoint]:
        # The same objects, moved to the curve's values on every read (a
        # point's changed fires only when its values differ); more are made
        # only when the curve has more points than ever before. Spare ones
        # stay (owned by this model) rather than being deleted under a QML
        # delegate that may still show them.
        # Every read, not only after controlPointChanged: QML reads on that
        # signal before any Python slot runs, so a "stale" flag set by a slot
        # left the dots one change behind (a new point had no dot, a drag's
        # release read the values from its press).
        if self._points_curve is not self._curve:
            # A new curve: new objects (old ones stay owned by this model).
            self._control_points = []
            self._points_curve = self._curve
        values = self._curve_point_values()
        while len(self._control_points) < len(values):
            self._control_points.append(ControlPoint(parent=self))
        for point, (center, left, right) in zip(self._control_points, values):
            point.set_points(center, left, right)
        return self._control_points[: len(values)]

    def _get_is_symmetric(self) -> bool:
        return self._data.curve.is_symmetric

    def _set_is_symmetric(self, is_symmetric: bool) -> None:
        if self._data.curve.is_symmetric != is_symmetric:
            self._data.curve.is_symmetric = is_symmetric
            _trace(f"Symmetric {'on' if is_symmetric else 'off'}")
            self.curveChanged.emit()
            self.controlPointChanged.emit()
            self.selectedPointChanged.emit()
            self.changed.emit()

    def _get_curve_type(self) -> str:
        return _CURVE_NAMES[type(self._curve)]

    def _set_curve_type(self, value: str) -> None:
        lookup = {
            "Piecewise Linear": spline.PiecewiseLinear,
            "Cubic Spline": spline.CubicSpline,
            "Cubic Bezier Spline": spline.CubicBezierSpline,
        }
        curve_type = lookup[value]
        if curve_type is not type(self._data.curve):
            old = _CURVE_NAMES[type(self._curve)]
            data = cast(ResponseCurveData, self._data)
            current = data.curve
            self._kept[type(current)] = copy.deepcopy(current)
            kept = self._kept.get(curve_type)
            if kept is not None:
                # A kept curve keeps its own Symmetric.
                data.curve = copy.deepcopy(kept)
            else:
                data.curve = default_curve(curve_type)
                data.curve.is_symmetric = current.is_symmetric
            _trace(f"curve type {old} -> {value}")
            self._set_selected_point(_middle_index(self._data.curve))
            self.curveChanged.emit()
            self.controlPointChanged.emit()

    def keptCurves(self) -> dict[str, spline.AbstractCurve]:
        """Copies of every Curve type's kept curve by type name, the
        current curve included (for an Undo snapshot)."""
        kept = {_CURVE_NAMES[t]: copy.deepcopy(c) for t, c in self._kept.items()}
        kept[_CURVE_NAMES[type(self._curve)]] = copy.deepcopy(self._curve)
        return kept

    def restoreKept(self, kept: dict[str, spline.AbstractCurve]) -> None:
        """Replaces the kept curves with copies of kept (from keptCurves).

        The current curve is not touched: the owner restores the data's
        curve itself. An entry for the current type is stored too but never
        read, as leaving that type stores the current curve over it.
        """
        by_name = {name: t for t, name in _CURVE_NAMES.items()}
        self._kept = {by_name[n]: copy.deepcopy(c) for n, c in kept.items()}

    def _get_selected_point(self) -> int:
        return self._selected_point

    def _set_selected_point(self, index: int) -> None:
        if self._selected_point != index:
            self._selected_point = index
            self.selectedPointChanged.emit()

    linePoints = QtCore.Property(list, fget=_get_line_points, notify=curveChanged)

    controlPoints = QtCore.Property(
        list, fget=_get_control_points, notify=controlPointChanged
    )

    isSymmetric = QtCore.Property(
        bool, fget=_get_is_symmetric, fset=_set_is_symmetric, notify=changed
    )

    curveType = QtCore.Property(
        str, fget=_get_curve_type, fset=_set_curve_type, notify=curveChanged
    )

    selectedPoint = QtCore.Property(
        int,
        fget=_get_selected_point,
        fset=_set_selected_point,
        notify=selectedPointChanged,
    )


class ResponseCurveData(AbstractActionData):
    """Model of a description action."""

    version = 1
    name = "Response Curve"
    tag = "response-curve"
    icon = "\uf18c"

    functor = ResponseCurveFunctor
    model = ResponseCurveModel

    properties = (ActionProperty.ActivateDisabled,)
    input_types = (InputType.JoystickAxis,)

    @override
    def changes_axis_value(self) -> bool:
        # Passes on the value through its curve and deadzone.
        return True

    def __init__(self, behavior_type: InputType = InputType.JoystickAxis) -> None:
        super().__init__(behavior_type)

        # Model variables
        self.deadzone = [-1.0, 0.0, 0.0, 1.0]
        self.curve = spline.PiecewiseLinear()

    @override
    def references(self) -> Iterable[references.Reference]:
        # Shapes the axis value: it points at nothing.
        return ()

    @override
    def _from_xml(self, node: ElementTree.Element, library: Library) -> None:
        lookup = {
            "PiecewiseLinear": spline.PiecewiseLinear,
            "CubicSpline": spline.CubicSpline,
            "CubicBezierSpline": spline.CubicBezierSpline,
        }

        self._id = util.read_action_id(node)

        # Read deadzone values.
        dz_node = node.find("deadzone")
        if dz_node is None:
            raise ProfileError("Missing deadzone node")
        self.deadzone = [
            util.read_property(dz_node, "low", PropertyType.Float),
            util.read_property(dz_node, "center-low", PropertyType.Float),
            util.read_property(dz_node, "center-high", PropertyType.Float),
            util.read_property(dz_node, "high", PropertyType.Float),
        ]

        # Create curve using XML values.
        cp_node = node.find("control-points")
        if cp_node is None:
            raise ProfileError("Missing control-points node")
        points = util.read_properties(cp_node, "point", PropertyType.Point2D)
        self.curve = lookup[
            util.read_property(node, "curve-type", PropertyType.String)
        ]([[p.x, p.y] for p in points])
        self.curve.is_symmetric = util.read_property(
            node, "symmetric", PropertyType.Bool, False
        )

    @override
    def _to_xml(self) -> ElementTree.Element:
        lookup = {
            spline.PiecewiseLinear: "PiecewiseLinear",
            spline.CubicSpline: "CubicSpline",
            spline.CubicBezierSpline: "CubicBezierSpline",
        }

        node = util.create_action_node(ResponseCurveData.tag, self._id)
        node.append(
            util.create_node_from_data(
                "deadzone",
                [
                    ("low", self.deadzone[DeadzoneIndex.LOW.value], PropertyType.Float),
                    (
                        "center-low",
                        self.deadzone[DeadzoneIndex.CENTER_LOW.value],
                        PropertyType.Float,
                    ),
                    (
                        "center-high",
                        self.deadzone[DeadzoneIndex.CENTER_HIGH.value],
                        PropertyType.Float,
                    ),
                    (
                        "high",
                        self.deadzone[DeadzoneIndex.HIGH.value],
                        PropertyType.Float,
                    ),
                ],
            )
        )

        points = []
        match type(self.curve):
            case spline.PiecewiseLinear | spline.CubicSpline:
                points = self.curve.control_points()
            case spline.CubicBezierSpline:
                for cp in self.curve.control_points():
                    if cp.handle_left:
                        points.append(cp.handle_left)
                    points.append(cp.center)
                    if cp.handle_right:
                        points.append(cp.handle_right)

        node.append(
            util.create_node_from_data(
                "control-points", [("point", cp, PropertyType.Point2D) for cp in points]
            )
        )
        node.append(
            util.create_property_node(
                "curve-type", lookup[type(self.curve)], PropertyType.String
            )
        )
        node.append(
            util.create_property_node(
                "symmetric", bool(self.curve.is_symmetric), PropertyType.Bool
            )
        )

        return node

    @override
    def user_feedback(self) -> list[UserFeedback]:
        return []

    @override
    def _valid_selectors(self) -> list[str]:
        return []

    @override
    def _get_container(self, selector: str) -> List[AbstractActionData]:
        raise GremlinError(f"{self.name}: has no containers")

    @override
    def _handle_behavior_change(
        self, old_behavior: InputType, new_behavior: InputType
    ) -> None:
        pass


create = ResponseCurveData
