# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""The Sensitivity window's model (05 S155-S160, S126, S127).

Opened on one axis row of the Device Bindings page. It reads the axis back
(its own pieces only, gremlin.sensitivity_shape, S157), lets the user set a
Normal curve and an optional Precision curve on a button or key, and Save
writes Axis Sensitivity (and, with Precision, a Condition) in front of the
axis's other actions through the page's model: one Undo step per axis
written (S127), refused while the profile runs."""

from __future__ import annotations

import copy
import logging
import math
import sys
import uuid
from collections.abc import Callable
from typing import Any

from PySide6 import QtCore

import dill
import gremlin.ui.type_aliases as ta
from gremlin import input_thread
from gremlin.axis_shaping import (
    GENTLE_ENDS,
    SHAPES,
    clamp_curvature,
    clamp_output_range,
    sensitivity,
)
from gremlin.sensitivity_shape import recognise
from gremlin.types import Event, InputType
from gremlin.ui.binding_catalog import editing_locked
from gremlin.ui.control_layout import parent_key, parse_parent

QML_IMPORT_NAME = "Gremlin.Device"
QML_IMPORT_MAJOR_VERSION = 1

# Points of each graph line, x from -1 to 1.
GRAPH_SAMPLES = 101

# Quick picks (S155): name -> (curvature, output range %).
QUICK_PICKS: dict[str, tuple[int, int]] = {
    "linear": (0, 100),
    "gentle": (40, 100),
    "very gentle": (80, 100),
    "half speed": (0, 50),
}

WORKS = ("held", "switched")
CURVES = ("normal", "precision")
# Curve kinds (S155): Basic is Axis Sensitivity, Advanced a Response Curve.
KINDS = ("basic", "advanced")

# Action labels the window writes; the Condition's names the trace line
# ("Precision on", S160).
NORMAL_LABEL = "Normal"
PRECISION_LABEL = "Precision"
CONDITION_LABEL = "Precision"

# Curve colours, as the QML draws them: Normal Style.accent, Precision
# Style.series[3] (S155).
NORMAL_COLOR = "#3e65ff"
PRECISION_COLOR = "#ff7f0e"
CURVE_COLORS = {"normal": NORMAL_COLOR, "precision": PRECISION_COLOR}

RUNNING = "Profile running: stop it to edit"
NO_BUTTON = "Press… to set the precision button."
PANE_OPEN = "Close the action editor on this axis first."
NO_AXIS = "This axis is not found."


def _samples(value: Callable[[float], float]) -> list[float]:
    last = GRAPH_SAMPLES - 1
    return [value(-1.0 + 2.0 * i / last) for i in range(GRAPH_SAMPLES)]


# Stick at (S155): parts of the travel the table shows.
STICK_AT = (0.25, 0.5, 0.75, 1.0)


def _percent(value: float) -> int:
    """Rounded half away from zero (12.5 -> 13)."""
    return int(math.copysign(math.floor(abs(value) * 100.0 + 0.5), value))


def _stick_at(value: Callable[[float], float], shape: str) -> list[int]:
    """Output % at 25/50/75/100 % of the travel: from the center, signed
    (Center); from the rest end, 0..100 (One end)."""
    values = []
    for part in STICK_AT:
        x = -1.0 + 2.0 * part if shape == "one-end" else part
        y = value(x)
        values.append(_percent((y + 1.0) / 2.0 if shape == "one-end" else y))
    return values


def _pick_name(values: tuple[int, int]) -> str:
    """The Quick pick with these values ("Very gentle"), else ""."""
    for name, pick in QUICK_PICKS.items():
        if pick == tuple(values):
            return name.capitalize()
    return ""


def _changers(action: object) -> list[str]:
    """Names of the actions in this tree that change the axis value, each
    declared by its plugin (changes_axis_value)."""
    names: list[str] = []
    try:
        if action.changes_axis_value():  # type: ignore[attr-defined]
            names.append(str(getattr(action, "name", "") or "Action"))
    except Exception:  # noqa: BLE001 - not an action
        return names
    try:
        kids, _containers = action.get_actions()  # type: ignore[attr-defined]
    except Exception:  # noqa: BLE001 - no children
        kids = []
    for kid in kids or []:
        names.extend(_changers(kid))
    return names


def _kind_of(action: object) -> str:
    """ "advanced" for a Response Curve in a slot, else "basic"."""
    tag = str(getattr(action, "tag", "") or "")
    return "advanced" if tag == "response-curve" else "basic"


class _Button:
    """The precision button: a stick button or a keyboard key."""

    def __init__(
        self,
        kind: str,
        device_uuid: uuid.UUID | None,
        input_id: int | None,
        key: Any = None,  # noqa: ANN401 - keyboard.Key
    ) -> None:
        self.kind = kind
        self.device_uuid = device_uuid
        self.input_id = input_id
        self.key = key

    def event(self, mode: str) -> Event:
        if self.kind == "key":
            return Event(
                InputType.Keyboard,
                (self.key.scan_code, self.key.is_extended),
                dill.UUID_Keyboard,
                mode,
            )
        assert self.device_uuid is not None and self.input_id is not None
        return Event(InputType.JoystickButton, self.input_id, self.device_uuid, mode)

    def condition(self, mode: str) -> Any:  # noqa: ANN401 - AbstractCondition
        from action_plugins.condition.condition import (
            JoystickCondition,
            KeyboardCondition,
        )

        cond = KeyboardCondition() if self.kind == "key" else JoystickCondition()
        cond.updateFromUserInput([self.event(mode)])
        return cond

    def name(self) -> str:
        try:
            states = self.condition("Default")._states
            return str(states[0].display_name()) if states else ""
        except Exception:  # noqa: BLE001 - a name only
            if self.kind == "key":
                return str(getattr(self.key, "name", "") or "Key")
            return f"Button {self.input_id}"

    def test(self, works: str) -> bool:
        """The button's state at Run (Pressed or Toggled on)."""
        from gremlin.modules import inputs

        if self.kind == "key":
            if works == "switched":
                fn = getattr(inputs, "key_switched_on", None)
                return bool(fn(self.key)) if fn is not None else False
            return inputs.key_pressed(self.key)
        if works == "switched":
            fn = getattr(inputs, "button_switched_on", None)
            return bool(fn(self.device_uuid, self.input_id)) if fn else False
        return inputs.button_pressed(self.device_uuid, int(self.input_id or 0))

    @classmethod
    def from_input(cls, found: dict) -> _Button:
        return cls(
            str(found["kind"]),
            found.get("device_uuid"),
            found.get("input_id"),
            found.get("key"),
        )


@ta.QmlElement
class SensitivityWindowModel(QtCore.QObject):
    """The Sensitivity window on one axis (05 S155-S160)."""

    changed = QtCore.Signal()
    runningChanged = QtCore.Signal()
    liveChanged = QtCore.Signal()
    layoutChanged = QtCore.Signal()
    captureChanged = QtCore.Signal()
    # Press… ended: True when a button or key was taken, False cancelled.
    captureDone = QtCore.Signal(bool)
    # After a Save or Remove (True) or a refused one (False).
    saved = QtCore.Signal(bool)

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._layout: Any = None
        self._key = ""
        self._title = "Sensitivity"
        self._reset_values()
        self._has = False
        self._left_out: list[str] = []
        self._also: list[dict] = []
        self._dirty = False
        self._running = editing_locked()
        self._pane_held: list[str] = []
        self._capturing = False
        self._live = math.nan
        self._live_pending: float | None = None
        self._precision_live = ""
        self._device_uuid: uuid.UUID | None = None
        self._axis_id = 0
        self._feed_on = False
        # Live dot: at most one repaint per 33 ms (as the row's green bar).
        self._live_timer = QtCore.QTimer(self)
        self._live_timer.setInterval(33)
        self._live_timer.setSingleShot(True)
        self._live_timer.timeout.connect(self._flush_live)
        # Precision on/off: the button's state (Run on, or While held).
        self._poll = QtCore.QTimer(self)
        self._poll.setInterval(100)
        self._poll.timeout.connect(self._poll_precision)
        backend = sys.modules.get("gremlin.ui.backend")
        owner = getattr(getattr(backend, "Backend", None), "instance", None)
        if owner is not None:
            owner.activityChanged.connect(self.refresh)
        # Advanced editors: live dot, curve in use, the other curve.
        self.changed.connect(self._feed_editors)
        self.liveChanged.connect(self._feed_live)
        # Run start and stop (as DeviceLiveState): running, canSave and the
        # Precision on/off poll follow them live (S155, S160). Emitted on
        # the input thread: queued to this main-thread object.
        from gremlin import code_runner

        queued = (
            QtCore.Qt.ConnectionType.AutoConnection
            if input_thread.is_inline()
            else QtCore.Qt.ConnectionType.QueuedConnection
        )
        control = code_runner.run_control()
        control.runStarted.connect(self._on_run_started, queued)
        control.runStopped.connect(self.refresh, queued)

    def _reset_values(self) -> None:
        self._shape = "center"
        self._gentle_end = "start"
        self._normal = (0, 100)
        self._precision_on = False
        self._precision = (0, 100)
        self._button: _Button | None = None
        self._works = "held"
        # Advanced curves: the window's private Response Curve data (in no
        # profile until Save) and its editor; Basic has neither.
        self._drop_editors()
        self._advanced: dict[str, Any] = {curve: None for curve in CURVES}
        self._editors: dict[str, Any] = {curve: None for curve in CURVES}
        self._seen: dict[str, bytes] = {}
        # Each Advanced curve as it started (Basic -> Advanced or open()):
        # Advanced -> Basic asks only when it differs (gripe 2).
        self._started: dict[str, bytes] = {}
        # Press on, press off with Run off: the window's own on/off (S160),
        # never saved, never the input cache's.
        self._preview_switched = False

    # The page's model.

    def _get_layout(self) -> QtCore.QObject | None:
        return self._layout

    def _set_layout(self, layout: QtCore.QObject | None) -> None:
        if layout is self._layout:
            return
        old = self._layout
        if old is not None:
            try:
                old.paneModelChanged.disconnect(self._on_pane_changed)
            except (RuntimeError, TypeError):
                pass
        self._layout = layout
        notice: Any = getattr(layout, "paneModelChanged", None)
        if notice is not None:
            notice.connect(self._on_pane_changed)
        self.layoutChanged.emit()

    layout = QtCore.Property(
        QtCore.QObject, fget=_get_layout, fset=_set_layout, notify=layoutChanged
    )

    def _profile(self) -> Any:  # noqa: ANN401 - Profile | None
        return self._layout._profile() if self._layout is not None else None

    def _mode(self) -> str:
        return str(getattr(self._layout, "_mode", "Default") or "Default")

    def _item(self, key: str) -> Any:  # noqa: ANN401 - LayoutItem | None
        if self._layout is None:
            return None
        return self._layout._item_for(key)

    def _real(self, key: str, create: bool = False) -> Any:  # noqa: ANN401
        profile = self._profile()
        item = self._item(key)
        if profile is None or item is None:
            return None
        return profile.get_input_item(
            self._layout._device_guid(),
            item.type,
            item.id,
            self._mode(),
            create_if_missing=create,
        )

    @staticmethod
    def _ours(real: Any) -> tuple[Any, dict | None]:  # noqa: ANN401
        """The binding holding the window's pieces (and what they are), else
        the first binding (the outputs) and None."""
        sequences = list(getattr(real, "action_sequences", None) or [])
        for binding in sequences:
            found = recognise(binding.root_action)
            if found is not None:
                return binding, found
        return (sequences[0] if sequences else None), None

    # Open: read the axis back (S157).

    @QtCore.Slot(str)
    def open(self, inputKey: str) -> None:  # noqa: N803 - QML name
        parsed = parse_parent(inputKey)
        self._end_capture(False)
        self._key = str(inputKey or "")
        self._reset_values()
        self._pane_held = []
        self._has = False
        self._left_out = []
        self._also = []
        self._dirty = False
        item = self._item(self._key)
        if parsed is None or item is None:
            self._title = "Sensitivity"
            self._sync_poll()
            self._emit_all()
            return
        self._axis_id = int(parsed[1])
        self._device_uuid = self._layout._device_guid()
        device = str(getattr(self._layout, "deviceName", "") or "")
        self._title = f"Sensitivity — {device} · {item.choice_label}"
        real = self._real(self._key)
        binding, found = self._ours(real)
        if found is not None:
            self._has = True
            normal = found["normal"]
            self._read_curve("normal", normal)
            if found["precision"] is not None:
                precision = found["precision"]
                self._precision_on = True
                self._read_curve("precision", precision)
                self._button = _Button.from_input(found["condition_input"])
                self._works = "switched" if found["test"] == "switched" else "held"
        self._left_out = self._left_out_names(real, binding, found)
        self._also = self._also_axes(found)
        self._connect_feed()
        self._live_pending = None
        self._live = self._cached_live()
        self.refresh()
        self._emit_all()

    def _read_curve(self, curve: str, action: Any) -> None:  # noqa: ANN401
        """One slot read back: Basic values, or a copy of the Response
        Curve to edit (S157)."""
        if _kind_of(action) == "advanced":
            from action_plugins.response_curve import curve_copy

            self._set_advanced(curve, curve_copy(action))
            return
        self._shape = action.shape
        self._gentle_end = action.gentle_end
        values = (action.curvature, action.output_range)
        if curve == "normal":
            self._normal = values
        else:
            self._precision = values

    @staticmethod
    def _other_actions(real: Any, binding: Any, found: dict | None) -> list:  # noqa: ANN401
        """The axis's actions that are not the window's pieces, in order."""
        actions: list = []
        for seq in list(getattr(real, "action_sequences", None) or []):
            if seq is binding:
                kids = (
                    found["others"] if found is not None else seq.root_action.children
                )
                actions.extend(kids)
            else:
                actions.append(seq.root_action)
        return actions

    @classmethod
    def _left_out_names(cls, real: Any, binding: Any, found: dict | None) -> list[str]:  # noqa: ANN401
        names: list[str] = []
        for action in cls._other_actions(real, binding, found):
            for name in _changers(action):
                if name not in names:
                    names.append(name)
        return names

    def _also_axes(self, found: dict | None) -> list[dict]:
        if self._layout is None:
            return []
        normal_id = found["normal"].id if found is not None else None
        rows = []
        for item in self._layout._store.ordered():
            if item.type != InputType.JoystickAxis:
                continue
            key = parent_key(item.type, item.id)
            if key == self._key:
                continue
            ticked = False
            if normal_id is not None:
                _b, other = self._ours(self._real(key))
                ticked = other is not None and other["normal"].id == normal_id
            rows.append({"key": key, "name": item.choice_label, "ticked": ticked})
        return rows

    def _emit_all(self) -> None:
        self.changed.emit()
        self.runningChanged.emit()
        self.liveChanged.emit()

    def _edit(self) -> None:
        self._dirty = True
        self.changed.emit()
        # Output now follows the unsaved values at once.
        self.liveChanged.emit()

    # Properties.

    @QtCore.Property(str, notify=changed)
    def title(self) -> str:
        return self._title

    @QtCore.Property(str, notify=changed)
    def inputKey(self) -> str:  # noqa: N802
        return self._key

    @QtCore.Property(bool, notify=runningChanged)
    def running(self) -> bool:
        return self._running

    def _get_shape(self) -> str:
        return self._shape

    @QtCore.Slot(str)
    def setShape(self, value: str) -> None:  # noqa: N802
        if value in SHAPES and value != self._shape:
            self._shape = value
            self._edit()

    shape = QtCore.Property(str, fget=_get_shape, fset=setShape, notify=changed)

    def _get_gentle_end(self) -> str:
        return self._gentle_end

    @QtCore.Slot(str)
    def setGentleEnd(self, value: str) -> None:  # noqa: N802
        if value in GENTLE_ENDS and value != self._gentle_end:
            self._gentle_end = value
            self._edit()

    gentleEnd = QtCore.Property(  # noqa: N815
        str, fget=_get_gentle_end, fset=setGentleEnd, notify=changed
    )

    def _get_normal_curvature(self) -> int:
        return self._normal[0]

    @QtCore.Slot(int)
    def setNormalCurvature(self, value: int) -> None:  # noqa: N802
        self._normal = (clamp_curvature(value), self._normal[1])
        # Always: a typed value set to its nearest end shows that end.
        self._edit()

    normalCurvature = QtCore.Property(  # noqa: N815
        int, fget=_get_normal_curvature, fset=setNormalCurvature, notify=changed
    )

    def _get_normal_output(self) -> int:
        return self._normal[1]

    @QtCore.Slot(int)
    def setNormalOutput(self, value: int) -> None:  # noqa: N802
        self._normal = (self._normal[0], clamp_output_range(value))
        self._edit()

    normalOutput = QtCore.Property(  # noqa: N815
        int, fget=_get_normal_output, fset=setNormalOutput, notify=changed
    )

    def _get_precision_on(self) -> bool:
        return self._precision_on

    @QtCore.Slot(bool)
    def setPrecisionOn(self, value: bool) -> None:  # noqa: N802
        if bool(value) != self._precision_on:
            self._precision_on = bool(value)
            self._edit()
            self._sync_poll()

    precisionOn = QtCore.Property(  # noqa: N815
        bool, fget=_get_precision_on, fset=setPrecisionOn, notify=changed
    )

    def _get_precision_curvature(self) -> int:
        return self._precision[0]

    @QtCore.Slot(int)
    def setPrecisionCurvature(self, value: int) -> None:  # noqa: N802
        self._precision = (clamp_curvature(value), self._precision[1])
        self._edit()

    precisionCurvature = QtCore.Property(  # noqa: N815
        int, fget=_get_precision_curvature, fset=setPrecisionCurvature, notify=changed
    )

    def _get_precision_output(self) -> int:
        return self._precision[1]

    @QtCore.Slot(int)
    def setPrecisionOutput(self, value: int) -> None:  # noqa: N802
        self._precision = (self._precision[0], clamp_output_range(value))
        self._edit()

    precisionOutput = QtCore.Property(  # noqa: N815
        int, fget=_get_precision_output, fset=setPrecisionOutput, notify=changed
    )

    def _get_works(self) -> str:
        return self._works

    @QtCore.Slot(str)
    def setWorks(self, value: str) -> None:  # noqa: N802
        if value in WORKS and value != self._works:
            self._works = value
            self._preview_switched = False
            self._edit()
            self._sync_poll()

    works = QtCore.Property(str, fget=_get_works, fset=setWorks, notify=changed)

    @QtCore.Property(str, notify=changed)
    def buttonText(self) -> str:  # noqa: N802
        return self._button.name() if self._button is not None else ""

    @QtCore.Property(list, notify=changed)
    def alsoAxes(self) -> list[dict]:  # noqa: N802
        return [dict(row) for row in self._also]

    @QtCore.Property(bool, notify=changed)
    def hasSensitivity(self) -> bool:  # noqa: N802
        return self._has

    @QtCore.Property(bool, notify=changed)
    def dirty(self) -> bool:
        return self._dirty

    @QtCore.Property(str, notify=changed)
    def precisionTip(self) -> str:  # noqa: N802
        """The Output now line's tooltip: the precision button and how it
        works (gripe 10), "" without Precision mode or a button."""
        if not self._precision_on or self._button is None:
            return ""
        how = "toggle" if self._works == "switched" else "hold"
        return f"Precision button: {self.buttonText} ({how})"

    @QtCore.Property(list, notify=changed)
    def graphNormal(self) -> list[float]:  # noqa: N802
        return _samples(self._curve_value("normal"))

    @QtCore.Property(list, notify=changed)
    def graphPrecision(self) -> list[float]:  # noqa: N802
        return _samples(self._curve_value("precision"))

    @QtCore.Property(list, notify=changed)
    def stickTable(self) -> list[dict]:  # noqa: N802
        """Output % at 25/50/75/100 % of the stick, per curve (S155)."""
        rows = [
            {
                "name": NORMAL_LABEL,
                "curve": "normal",
                "values": _stick_at(self._curve_value("normal"), self._shape),
            }
        ]
        if self._precision_on:
            rows.append(
                {
                    "name": PRECISION_LABEL,
                    "curve": "precision",
                    "values": _stick_at(self._curve_value("precision"), self._shape),
                }
            )
        return rows

    @QtCore.Property(str, notify=changed)
    def normalPick(self) -> str:  # noqa: N802
        return "" if self._advanced["normal"] is not None else _pick_name(self._normal)

    @QtCore.Property(str, notify=changed)
    def precisionPick(self) -> str:  # noqa: N802
        if self._advanced["precision"] is not None:
            return ""
        return _pick_name(self._precision)

    @QtCore.Property(list, notify=changed)
    def leftOut(self) -> list[str]:  # noqa: N802
        """The axis's other actions that change the value after the
        window's pieces (each declares changes_axis_value; S160)."""
        return list(self._left_out)

    @QtCore.Property(float, notify=liveChanged)
    def liveValue(self) -> float:  # noqa: N802
        return self._live

    @QtCore.Property(str, notify=liveChanged)
    def precisionLive(self) -> str:  # noqa: N802
        return self._precision_live

    @QtCore.Property(bool, notify=liveChanged)
    def previewing(self) -> bool:
        """Run off and Precision on/off shown: the window's preview."""
        return not self._running and self._precision_live != ""

    @QtCore.Property(float, notify=liveChanged)
    def outputNow(self) -> float:  # noqa: N802
        """The live value through the curve in use (unsaved values), NaN
        without a live value (S160)."""
        if math.isnan(self._live):
            return math.nan
        curve = "precision" if self._precision_live == "on" else "normal"
        return self._curve_value(curve)(self._live)

    def _curve_value(self, curve: str) -> Callable[[float], float]:
        """The curve's value function, as Run gives it: Axis Sensitivity
        (Basic) or the Response Curve's (Advanced)."""
        data = self._advanced[curve]
        if data is not None:
            from action_plugins.response_curve import response_value

            return lambda x: response_value(data, x)
        curvature, output = self._normal if curve == "normal" else self._precision
        shape, gentle_end = self._shape, self._gentle_end
        return lambda x: sensitivity(
            x,
            curvature=curvature,
            output_range=output,
            shape=shape,
            gentle_end=gentle_end,
        )

    # Basic / Advanced (S155).

    @QtCore.Property(str, notify=changed)
    def normalKind(self) -> str:  # noqa: N802
        return "advanced" if self._advanced["normal"] is not None else "basic"

    @QtCore.Property(str, notify=changed)
    def precisionKind(self) -> str:  # noqa: N802
        return "advanced" if self._advanced["precision"] is not None else "basic"

    @QtCore.Property(QtCore.QObject, notify=changed)
    def normalCurveEditor(self) -> QtCore.QObject | None:  # noqa: N802
        return self._editors["normal"]

    @QtCore.Property(QtCore.QObject, notify=changed)
    def precisionCurveEditor(self) -> QtCore.QObject | None:  # noqa: N802
        return self._editors["precision"]

    @QtCore.Slot(str, str, result=bool)
    def setKind(self, curve: str, kind: str) -> bool:  # noqa: N802
        """Basic -> Advanced: a private Response Curve through points of
        the Basic curve, deadzone default. Advanced -> Basic: drops it (the
        QML asks first) and keeps the tab's Basic values."""
        if curve not in CURVES or kind not in KINDS:
            return False
        advanced = self._advanced[curve] is not None
        if (kind == "advanced") == advanced:
            return True
        if kind == "advanced":
            from action_plugins.response_curve import ResponseCurveData
            from gremlin import spline
            from gremlin.axis_shaping import basic_to_points

            curvature, output = self._normal if curve == "normal" else self._precision
            data = ResponseCurveData(InputType.JoystickAxis)
            data.curve = spline.PiecewiseLinear(
                basic_to_points(
                    shape=self._shape,
                    gentle_end=self._gentle_end,
                    curvature=curvature,
                    output_range=output,
                )
            )
            self._set_advanced(curve, data)
        else:
            self._drop_editor(curve)
            self._advanced[curve] = None
        self._edit()
        return True

    def _set_advanced(self, curve: str, data: Any) -> None:  # noqa: ANN401
        """The private copy and its editor (the one Response Curve editor,
        detached from any binding)."""
        from action_plugins.response_curve import ResponseCurveModel

        self._drop_editor(curve)
        self._advanced[curve] = data
        editor = ResponseCurveModel.detached(data, self)
        self._editors[curve] = editor
        self._seen[curve] = self._fingerprint(data)
        self._started[curve] = self._seen[curve]
        editor.edited.connect(lambda: self._on_curve_edited(curve))
        editor.deadzone  # noqa: B018 - made now, so its edits are heard
        editor.setCurveColor(CURVE_COLORS[curve])
        editor.setShowUnchanged(True)

    @QtCore.Slot(str, result=bool)
    def advancedEdited(self, curve: str) -> bool:  # noqa: N802
        """True when the curve's private Response Curve differs from what
        it started as; Advanced -> Basic asks only then (gripe 2)."""
        data = self._advanced.get(curve) if curve in CURVES else None
        if data is None:
            return False
        return self._fingerprint(data) != self._started.get(curve)

    def _feed_editors(self) -> None:
        """Each Advanced editor shows the other curve faint when Precision
        mode is on, and the live dot (S155)."""
        editors: dict[str, Any] = getattr(self, "_editors", None) or {}
        last = GRAPH_SAMPLES - 1
        for curve, editor in editors.items():
            if editor is None:
                continue
            other = "normal" if curve == "precision" else "precision"
            extra: list[dict] = []
            if self._precision_on:
                values = _samples(self._curve_value(other))
                points = [[-1.0 + 2.0 * i / last, y] for i, y in enumerate(values)]
                extra.append({"points": points, "color": CURVE_COLORS[other]})
            editor.setExtraCurves(extra)
        self._feed_live()

    def _feed_live(self) -> None:
        """The stick on each Advanced editor: a filled dot on the curve in
        use, hollow on the other (S155, S160)."""
        editors: dict[str, Any] = getattr(self, "_editors", None) or {}
        in_use = "precision" if self._precision_live == "on" else "normal"
        for curve, editor in editors.items():
            if editor is None:
                continue
            editor.setLiveInUse(curve == in_use)
            editor.setLive(self._live)

    def _drop_editor(self, curve: str) -> None:
        editors: dict[str, Any] = getattr(self, "_editors", None) or {}
        editor = editors.get(curve)
        if editor is not None:
            editors[curve] = None
            editor.dispose()
            editor.deleteLater()

    def _drop_editors(self) -> None:
        for curve in CURVES:
            self._drop_editor(curve)

    @staticmethod
    def _fingerprint(data: Any) -> bytes:  # noqa: ANN401
        from xml.etree import ElementTree

        return ElementTree.tostring(data._to_xml())

    def _on_curve_edited(self, curve: str) -> None:
        """An edit in an Advanced editor: the window is changed and the
        graph, bars, Output now and Stick-at table follow. Signals that
        change nothing (the editor's size, a point selected) are not
        edits."""
        data = self._advanced.get(curve)
        if data is None:
            return
        now = self._fingerprint(data)
        if now == self._seen.get(curve):
            return
        self._seen[curve] = now
        self._edit()

    def _problem(self) -> str:
        if self._running:
            return RUNNING
        if self._item(self._key) is None:
            return NO_AXIS
        if self._pane_holds():
            return PANE_OPEN
        if self._precision_on:
            if self._button is None:
                return NO_BUTTON
        return ""

    @QtCore.Property(bool, notify=changed)
    def canSave(self) -> bool:  # noqa: N802
        return self._problem() == ""

    @QtCore.Property(str, notify=changed)
    def saveProblem(self) -> str:  # noqa: N802
        return self._problem()

    # Edits.

    @QtCore.Slot(str, str)
    def quickPick(self, curve: str, name: str) -> None:  # noqa: N802
        """Fills in the values of the curve it sits by (S155)."""
        values = QUICK_PICKS.get(str(name or "").strip().lower())
        if values is None:
            return
        if curve == "precision":
            self._precision = values
        elif curve == "normal":
            self._normal = values
        else:
            return
        self._edit()

    # Press…: the next claimed stick button or key (S155, S158).

    @QtCore.Property(bool, notify=captureChanged)
    def capturing(self) -> bool:
        return self._capturing

    def _queued(self) -> QtCore.Qt.ConnectionType:
        return (
            QtCore.Qt.ConnectionType.AutoConnection
            if input_thread.is_inline()
            else QtCore.Qt.ConnectionType.QueuedConnection
        )

    @QtCore.Slot()
    def startCapture(self) -> None:  # noqa: N802
        """Takes the next stick button or key press from the input modules'
        feed (claimed inputs only, as bindings get them; 02 S44), so a
        button not ticked in Module Setup is not heard. The window cancels
        it (cancelCapture) when Esc is held, through its own focus."""
        if self._capturing:
            return
        self._connect_feed()
        self._capturing = True
        self.captureChanged.emit()

    @QtCore.Slot()
    def cancelCapture(self) -> None:  # noqa: N802
        self._end_capture(False)

    def _end_capture(self, taken: bool) -> None:
        if not self._capturing:
            return
        self._capturing = False
        self.captureChanged.emit()
        self.captureDone.emit(taken)

    @staticmethod
    def _is_esc(event: Event) -> bool:
        from gremlin import keyboard

        try:
            return keyboard.key_from_code(*event.identifier) == keyboard.key_from_name(  # type: ignore[misc]
                "esc"
            )
        except Exception:  # noqa: BLE001 - not a key
            return False

    @QtCore.Slot(object)
    def _on_claimed_key(self, event: Event) -> None:
        if event is None or getattr(event, "synthetic", False):
            return
        if not self._capturing:
            self._on_button(event)
            return
        # Esc is the window's cancel key, never the button.
        if not event.is_pressed or self._is_esc(event):
            return
        self._take(event)

    def _take(self, event: Event) -> None:
        """Sets the precision button from a press and ends the capture."""
        from gremlin.keyboard import key_from_code

        if event.event_type == InputType.Keyboard:
            scan, extended = event.identifier  # type: ignore[misc]
            button = _Button("key", None, None, key_from_code(scan, extended))
        else:
            button = _Button("button", event.device_guid, int(event.identifier), None)  # type: ignore[arg-type]
        self._button = button
        self._preview_switched = False
        self._edit()
        self._sync_poll()
        self._end_capture(True)

    @QtCore.Slot(str, bool)
    def setAlsoAxis(self, key: str, ticked: bool) -> None:  # noqa: N802
        for row in self._also:
            if row["key"] == key and row["ticked"] != bool(ticked):
                row["ticked"] = bool(ticked)
                self._edit()

    @QtCore.Slot(bool, str)
    def _on_run_started(self, _ok: bool, _error: str) -> None:
        self.refresh()

    @QtCore.Slot()
    def refresh(self) -> None:
        """Reads the Run state again (Save off while it runs)."""
        running = editing_locked()
        if running != self._running:
            self._running = running
            if self._live_pending is None and self._item(self._key) is not None:
                seeded = self._cached_live()
                if not math.isnan(seeded):
                    self._live = seeded
            self.runningChanged.emit()
            self.changed.emit()
            self.liveChanged.emit()
        self._sync_poll()

    # Save and Remove (S156, S159).

    def _refuse(self) -> bool:
        problem = self._problem()
        if problem:
            logging.getLogger("system").info(f"Sensitivity: not saved: {problem}")
            self.saved.emit(False)
            return True
        return False

    def _pane_blocks(self, keys: list[str]) -> bool:
        """An open action pane on an axis written: closed when it has no
        changes, else the write waits and saveProblem says so until the
        pane closes (the QML closes panes first)."""
        layout = self._layout
        for key in keys:
            if layout._pane_on(key):
                if layout.paneDirty():
                    self._pane_held = [key]
                    logging.getLogger("system").info(
                        f"Sensitivity: not written: {PANE_OPEN}"
                    )
                    self.changed.emit()
                    return True
                layout.endPane()
        return False

    def _pane_holds(self) -> bool:
        """A refused write's pane is still open with changes."""
        layout = self._layout
        if not self._pane_held or layout is None:
            return False
        return any(
            layout._pane_on(key) and layout.paneDirty() for key in self._pane_held
        )

    @QtCore.Slot()
    def _on_pane_changed(self) -> None:
        if self._pane_held and not self._pane_holds():
            self._pane_held = []
            self.changed.emit()

    def _write(
        self, key: str, change: Callable[[Any, Any, list], None], label: str
    ) -> bool:
        """One Undo step on the page (S127): change(real, binding, others)
        rebuilds the binding's root children."""
        real = self._real(key, create=True)
        if real is None:
            return False
        profile = self._profile()

        def edit() -> None:
            binding, found = self._ours(real)
            if binding is None:
                binding = real.add_item_binding()
            root = binding.root_action
            old = []
            if found is not None:
                old = [found["condition"] or found["normal"]]
                others = list(found["others"])
            else:
                others = list(root.children)
            while root.children:
                root.remove_action(0, "children")
            change(real, binding, others)
            if not root.children:
                real.remove_item_binding(binding)
                profile.library.release([root])
            if old:
                profile.library.release(old)

        return self._layout._apply(lambda: self._links(real, edit), label)

    def _links(self, real: Any, edit: Callable[[], None]) -> list[dict]:  # noqa: ANN401
        layout = self._layout
        before = layout._snapshot(real)
        edit()
        return [
            {
                "op": "input",
                "key": layout._input_key(real),
                "before": before,
                "after": layout._snapshot(real),
            }
        ]

    def _new_piece(self, real: Any, curve: str, label: str) -> Any:  # noqa: ANN401
        """The slot's action: a Response Curve copied from the private data
        (Advanced) or Axis Sensitivity (Basic) (S156)."""
        data = self._advanced[curve]
        if data is None:
            values = self._normal if curve == "normal" else self._precision
            return self._new_sensitivity(real, values, label)
        action = self._profile().library.create(
            "Response Curve", InputType.JoystickAxis, item=real
        )
        action.deadzone = list(data.deadzone)
        action.curve = copy.deepcopy(data.curve)
        action.action_label = label
        return action

    def _new_sensitivity(self, real: Any, values: tuple[int, int], label: str) -> Any:  # noqa: ANN401
        action = self._profile().library.create(
            "Axis Sensitivity", InputType.JoystickAxis, item=real
        )
        action.shape = self._shape
        action.gentle_end = self._gentle_end
        action.curvature, action.output_range = values
        action.action_label = label
        return action

    @QtCore.Slot(result=bool)
    def save(self) -> bool:
        """Writes the axis and each ticked Also use for axis, one Undo step
        each (S156); the outputs stay after the pieces, in order."""
        self.refresh()
        if self._layout is None or self._refuse():
            return False
        keys = [self._key] + [r["key"] for r in self._also if r["ticked"]]
        keys = [key for key in keys if self._item(key) is not None]
        if self._pane_blocks(keys):
            self.saved.emit(False)
            return False
        shared: dict[str, Any] = {}

        def pieces(real: Any) -> dict[str, Any]:  # noqa: ANN401
            # Made once: every ticked axis gets the same actions (S156).
            if not shared:
                shared["normal"] = self._new_piece(real, "normal", NORMAL_LABEL)
                if self._precision_on:
                    shared["precision"] = self._new_piece(
                        real, "precision", PRECISION_LABEL
                    )
            return shared

        def change(real: Any, binding: Any, others: list) -> None:  # noqa: ANN401
            made = pieces(real)
            root = binding.root_action
            if self._precision_on and self._button is not None:
                condition = self._profile().library.create(
                    "Condition", InputType.JoystickAxis, item=real
                )
                condition.action_label = CONDITION_LABEL
                cond = self._button.condition(self._mode())
                comparator = cond._comparator
                comparator.is_pressed = True
                comparator.test = "switched" if self._works == "switched" else "pressed"
                condition.conditions.append(cond)
                condition.insert_action(made["precision"], "true")
                condition.insert_action(made["normal"], "false")
                root.insert_action(condition, "children")
            else:
                root.insert_action(made["normal"], "children")
            for action in others:
                root.insert_action(action, "children")

        done = True
        for key in keys:
            item = self._item(key)
            done = (
                self._write(key, change, f"Sensitivity of {item.choice_label}") and done
            )
        self._after(done)
        return done

    @QtCore.Slot(result=bool)
    def remove(self) -> bool:
        """Takes the window's pieces off the axis, keeps the rest (S159)."""
        self.refresh()
        if self._layout is None:
            return False
        if self._running or self._item(self._key) is None:
            self.saved.emit(False)
            return False
        if not self._has:
            return False
        if self._pane_blocks([self._key]):
            self.saved.emit(False)
            return False

        def change(real: Any, binding: Any, others: list) -> None:  # noqa: ANN401
            for action in others:
                binding.root_action.insert_action(action, "children")

        item = self._item(self._key)
        done = self._write(
            self._key, change, f"Remove sensitivity of {item.choice_label}"
        )
        self._after(done)
        return done

    def _after(self, done: bool) -> None:
        if done:
            # Read back what was written (ids, ticks, names).
            self.open(self._key)
        self.saved.emit(done)

    # Live dot: the input module feed, as the row's green bar (audit 05 §2).

    def _connect_feed(self) -> None:
        if self._feed_on:
            return
        try:
            from gremlin.modules.runtime import InputModuleRuntime

            runtime: Any = InputModuleRuntime()
            runtime.event.connect(self._on_event, self._queued())
            # Keys: Press… and the precision button's preview (S160).
            runtime.key_event.connect(self._on_claimed_key, self._queued())
            self._feed_on = True
        except Exception:  # noqa: BLE001 - no input feed (tests)
            logging.getLogger("system").debug("Sensitivity: no live input feed")

    def _cached_live(self) -> float:
        """The axis's last known value from the input cache, so the bars,
        dot and Output now show at once (gripe 1). NaN when the program
        never had a value from it or its input module does not claim it."""
        from gremlin import input_cache
        from gremlin.modules import inputs

        device = self._device_uuid
        if device is None:
            return math.nan
        try:
            from gremlin.modules.runtime import InputModuleRuntime

            if not InputModuleRuntime().allows(
                device, InputType.JoystickAxis, self._axis_id
            ):
                return math.nan
            cached = input_cache.Joystick.devices.get(device)
            if cached is None or not getattr(cached.axis(self._axis_id), "seen", False):
                return math.nan
            value = float(inputs.axis_value(device, self._axis_id))
        except Exception:  # noqa: BLE001 - no cache entry: no value
            return math.nan
        return max(-1.0, min(1.0, value))

    @QtCore.Slot(object)
    def _on_event(self, event: Event) -> None:
        if (
            self._capturing
            and event is not None
            and event.event_type == InputType.JoystickButton
            and event.is_pressed
            and not getattr(event, "synthetic", False)
        ):
            self._take(event)
            return
        if event is None or getattr(event, "synthetic", False):
            return
        if event.event_type == InputType.JoystickButton:
            self._on_button(event)
            return
        if event.event_type != InputType.JoystickAxis:
            return
        if self._device_uuid is None or event.device_guid != self._device_uuid:
            return
        if event.identifier != self._axis_id:
            return
        raw = event.value
        if raw is None:
            return
        try:
            value = float(raw)  # type: ignore[arg-type]
        except (TypeError, ValueError):
            return
        self._live_pending = max(-1.0, min(1.0, value))
        if not self._live_timer.isActive():
            self._live_timer.start()

    @QtCore.Slot()
    def _flush_live(self) -> None:
        if self._live_pending is None:
            return
        self._live = self._live_pending
        self._live_pending = None
        self.liveChanged.emit()

    def _is_button(self, event: Event) -> bool:
        """The event is the precision button's (claimed feed only)."""
        button = self._button
        if button is None:
            return False
        if button.kind == "key":
            return event.event_type == InputType.Keyboard and tuple(
                event.identifier  # type: ignore[arg-type]
            ) == (button.key.scan_code, button.key.is_extended)
        return (
            event.event_type == InputType.JoystickButton
            and event.device_guid == button.device_uuid
            and event.identifier == button.input_id
        )

    def _on_button(self, event: Event) -> None:
        """The precision button with Run off: a press flips the preview
        (Press on, press off); While held reads the button at once."""
        if not self._preview_wanted() or self._running or not self._is_button(event):
            return
        if self._works == "switched":
            if event.is_pressed:
                self._preview_switched = not self._preview_switched
                self._poll_precision()
        else:
            self._poll_precision()

    def _preview_wanted(self) -> bool:
        return (
            self._item(self._key) is not None
            and self._precision_on
            and self._button is not None
        )

    def _sync_poll(self) -> None:
        """Precision on/off is shown with an axis open, Precision mode on
        and a button set: Run on, the real state; Run off, the preview
        (S160). The poll reads the button while Run is on or While held."""
        want = self._preview_wanted()
        poll = want and (self._running or self._works == "held")
        if poll and not self._poll.isActive():
            self._poll.start()
        elif not poll and self._poll.isActive():
            self._poll.stop()
        if not want:
            self._set_precision_live("")
        else:
            self._poll_precision()

    def _set_precision_live(self, value: str) -> None:
        if value != self._precision_live:
            self._precision_live = value
            self.liveChanged.emit()

    @QtCore.Slot()
    def _poll_precision(self) -> None:
        if self._button is None:
            self._set_precision_live("")
            return
        if not self._running and self._works == "switched":
            self._set_precision_live("on" if self._preview_switched else "off")
            return
        try:
            # Run off, While held: the button as it is now (the input
            # cache and the keyboard hook work without Run).
            on = self._button.test(self._works if self._running else "held")
        except Exception:  # noqa: BLE001 - an unplugged stick reads off
            on = False
        self._set_precision_live("on" if on else "off")
