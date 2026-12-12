# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""The Sensitivity window's model (05 S155-S160, S126, S127).

Opened on one axis row of the Device Bindings page. It reads the axis back
(its own pieces only, gremlin.sensitivity_shape, S157), lets the user set a
Normal curve and an optional Precision curve on a button or key, and Save
writes Axis Sensitivity (and, with Precision, a Condition) in front of the
axis's other actions through the page's model: one Undo step per axis
written (S127), refused while the profile runs.

Unsaved edits have the window's own Undo/Redo (S155): commitStep() ends a
step (the QML calls it when a slider, box or point drag is let go); the
discrete choices (shape, gentle end, Precision mode, works, kind, quick
picks, Apply-to ticks, Press…) and the menu actions (copyCurve,
resetToLinear, revertToSaved) are each a step of their own."""

from __future__ import annotations

import copy
import json
import logging
import math
import sys
import uuid
from collections.abc import Callable
from types import SimpleNamespace
from typing import Any

from PySide6 import QtCore

import dill
import gremlin.ui.type_aliases as ta
from gremlin import input_thread, trace
from gremlin.axis_shaping import (
    GENTLE_ENDS,
    SHAPES,
    clamp_curvature,
    clamp_output_range,
    sensitivity,
)
from gremlin.binding_summary import editing_locked
from gremlin.sensitivity_shape import recognise
from gremlin.types import Event, InputType
from gremlin.ui.control_layout import parent_key, parse_parent
from gremlin.ui.rust_action_editors import qml_object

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

# Window Undo steps kept (as the page's Undo).
UNDO_LIMIT = 50
DEFAULT_DEADZONE = (-1.0, 0.0, 0.0, 1.0)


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
        cond.set_inputs([self.event(mode)])
        return cond

    def ident(self) -> tuple:
        """What tells two buttons apart."""
        key = self.key
        code = (key.scan_code, key.is_extended) if key is not None else None
        return (self.kind, self.device_uuid, self.input_id, code)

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
    # canUndo / canRedo.
    historyChanged = QtCore.Signal()

    def __init__(self, parent: ta.OQO = None) -> None:
        super().__init__(parent)
        self._layout: Any = None
        # The page's device, mode and inputs, read before a write's Undo step.
        self._held: dict[str, Any] | None = None
        self._key = ""
        self._title = "Sensitivity"
        self._reset_values()
        # Basic shows this disabled in the Response Curve editor's place:
        # a straight line, never saved, edited, fed or in undo / dirty.
        from action_plugins.response_curve import ResponseCurveData
        from action_plugins.response_curve.model import ResponseCurveModel

        self._placeholder = ResponseCurveModel.detached(
            ResponseCurveData(InputType.JoystickAxis), self
        )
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
        # Window Undo/Redo: snapshots of the editable settings; _base is the
        # state at the last step's end.
        self._undo: list[dict] = []
        self._redo: list[dict] = []
        self._base = self._snapshot()

    def _reset_values(self) -> None:
        self._shape = "center"
        self._gentle_end = "start"
        # Gentle at "None": both Basic curves' Curvature is 0 and greyed.
        self._gentle_none = True
        self._normal = (0, 100)
        self._precision_on = False
        self._precision = (0, 100)
        self._button: _Button | None = None
        self._works = "held"
        # Advanced curves: the window's private Response Curve data (in no
        # profile until Save) and its editor. Each curve's kind is chosen
        # apart from them: a curve set back to Basic keeps its Advanced data
        # and editor (hidden) until Save, Revert or close (round 5, item 2).
        self._drop_editors()
        self._kind: dict[str, str] = {curve: "basic" for curve in CURVES}
        self._advanced: dict[str, Any] = {curve: None for curve in CURVES}
        self._editors: dict[str, Any] = {curve: None for curve in CURVES}
        self._seen: dict[str, bytes] = {}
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

    # The page's model is the Rust HardwareLayoutModel: its slots, and the
    # Python backend it asks (the open profile, the edit it runs as a step).

    def _call(self, name: str, *args: object) -> Any:  # noqa: ANN401
        from gremlin.ui import rust_install

        return rust_install.layout_call(self._layout, name, *args)

    def _backend(self) -> Any:  # noqa: ANN401 - _HardwareBackend | None
        from gremlin.ui import rust_install

        if self._layout is None:
            return None
        return rust_install.hardware_backend_of(self._layout)

    @staticmethod
    def _page_item(info: dict) -> Any:  # noqa: ANN401 - LayoutItem
        return SimpleNamespace(
            type=InputType.to_enum(info["kind"]),
            id=int(info["id"]),
            choice_label=str(info["choiceLabel"]),
        )

    def _device_guid(self) -> uuid.UUID:
        if self._held is not None:
            return self._held["guid"]  # type: ignore[no-any-return]
        return uuid.UUID(str(self._call("deviceUuid")))

    def _profile(self) -> Any:  # noqa: ANN401 - Profile | None
        backend = self._backend()
        return backend._profile() if backend is not None else None

    def _mode(self) -> str:
        if self._layout is None:
            return "Default"
        if self._held is not None:
            return str(self._held["mode"])
        state = json.loads(str(self._call("layoutState")))
        return str(state.get("mode") or "Default")

    def _item(self, key: str) -> Any:  # noqa: ANN401 - LayoutItem | None
        if self._layout is None:
            return None
        if self._held is not None:
            info = self._held["items"].get(key)
            return self._page_item(info) if info else None
        text = str(self._call("itemInfo", key) or "")
        return self._page_item(json.loads(text)) if text else None

    def _real(self, key: str, create: bool = False) -> Any:  # noqa: ANN401
        profile = self._profile()
        item = self._item(key)
        if profile is None or item is None:
            return None
        return profile.get_input_item(
            self._device_guid(),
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

    @staticmethod
    def _trace(text: str) -> None:
        """One trace line under the Window row (only while it is ticked)."""
        if trace.window_on():
            trace.window("Sensitivity", text)

    @QtCore.Slot()
    def traceCancel(self) -> None:  # noqa: N802
        """The QML's Cancel button calls this before it closes the window."""
        self._trace("Cancel")

    @QtCore.Slot(str)
    def traceTab(self, curve: str) -> None:  # noqa: N802
        """The QML calls this when the Normal / Precision tab being edited
        changes."""
        if curve in CURVES:
            self._trace(f"Editing: {curve}")

    # Open: read the axis back (S157).

    @QtCore.Slot(str)
    def open(self, inputKey: str) -> None:  # noqa: N803 - QML name
        """Reads the axis; the window's Undo/Redo starts empty."""
        self._read(inputKey)
        self._clear_history()
        if trace.window_on():
            self._trace(
                f"opened: {self._layout.property('deviceName') or ''} "
                f"{self._title.rsplit(' · ', 1)[-1]}"
            )

    def _read(self, inputKey: str) -> None:  # noqa: N803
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
        self._device_uuid = self._device_guid()
        device = str(self._layout.property("deviceName") or "")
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
        self._gentle_none = self._basic_flat()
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
            self._kind[curve] = "advanced"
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
        for info in json.loads(str(self._call("orderedItems"))):
            item = self._page_item(info)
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

    def _basic_curvatures(self) -> list[int]:
        """Curvature of each Basic curve that exists (Precision only with
        Precision mode on); Advanced curves don't use it."""
        out = []
        if self._active("normal") is None:
            out.append(self._normal[0])
        if self._precision_on and self._active("precision") is None:
            out.append(self._precision[0])
        return out

    def _basic_flat(self) -> bool:
        """Gentle at reads back "none": every existing Basic curve is 0."""
        values = self._basic_curvatures()
        return bool(values) and not any(values)

    def _edit(self) -> None:
        # A Curvature set while Gentle at is None means Gentle at is not None.
        if self._gentle_none and any(self._basic_curvatures()):
            self._gentle_none = False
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
        """Control style. Gentle at moves to what fits: Center -> One end
        gives Start, One end -> Center gives Center, None stays None."""
        if value in SHAPES and value != self._shape:
            self.commitStep()
            if value == "one-end" and not self._gentle_none:
                self._gentle_end = "start"
            self._shape = value
            self._trace(f"Control style: {value}")
            self._edit()
            self.commitStep()

    shape = QtCore.Property(str, fget=_get_shape, fset=setShape, notify=changed)

    def _get_gentle(self) -> str:
        if self._gentle_none:
            return "none"
        return "center" if self._shape == "center" else self._gentle_end

    @QtCore.Slot(str)
    def setGentle(self, value: str) -> None:  # noqa: N802
        """Gentle at: "none" | "center" | "start" | "end", one Undo step.
        Center style allows none/center, One end none/start/end (others
        are ignored). "none" sets Curvature 0 on both Basic curves; the
        saved data stays shape + gentle end + curvature."""
        allowed = (
            ("none", "center") if self._shape == "center" else ("none", *GENTLE_ENDS)
        )
        if value not in allowed or value == self._get_gentle():
            return
        self.commitStep()
        if value == "none":
            self._gentle_none = True
            if self._active("normal") is None:
                self._normal = (0, self._normal[1])
            if self._active("precision") is None:
                self._precision = (0, self._precision[1])
        else:
            self._gentle_none = False
            if value != "center":
                self._gentle_end = value
        self._trace(f"Gentle at: {value}")
        self._edit()
        self.commitStep()

    gentle = QtCore.Property(str, fget=_get_gentle, fset=setGentle, notify=changed)

    def _get_gentle_end(self) -> str:
        return self._gentle_end

    @QtCore.Slot(str)
    def setGentleEnd(self, value: str) -> None:  # noqa: N802
        if value in GENTLE_ENDS and value != self._gentle_end:
            self.commitStep()
            self._gentle_end = value
            self._trace(f"Gentle at: {value}")
            self._edit()
            self.commitStep()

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
            self.commitStep()
            self._precision_on = bool(value)
            self._trace(f"Precision mode: {'on' if self._precision_on else 'off'}")
            self._edit()
            self._sync_poll()
            self.commitStep()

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
            self.commitStep()
            self._works = value
            self._trace(f"Precision works: {value}")
            self._preview_switched = False
            self._edit()
            self._sync_poll()
            self.commitStep()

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
        """Output % at 25/50/75/100 % of the stick, per curve (S155). The
        Precision row is always there (the QML greys it when precisionOn
        is false)."""
        return [
            {
                "name": NORMAL_LABEL,
                "curve": "normal",
                "values": _stick_at(self._curve_value("normal"), self._shape),
            },
            {
                "name": PRECISION_LABEL,
                "curve": "precision",
                "values": _stick_at(self._curve_value("precision"), self._shape),
            },
        ]

    @QtCore.Property(str, notify=changed)
    def normalPick(self) -> str:  # noqa: N802
        return "" if self._active("normal") is not None else _pick_name(self._normal)

    @QtCore.Property(str, notify=changed)
    def precisionPick(self) -> str:  # noqa: N802
        if self._active("precision") is not None:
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

    @QtCore.Property(str, notify=liveChanged)
    def outputTip(self) -> str:  # noqa: N802
        """The Output bar's tooltip: the output now, the Precision state
        (when a button is set) and what the axis's other actions change
        after the window's pieces; "" without a live value."""
        if math.isnan(self._live):
            return ""
        curve = "precision" if self._precision_live == "on" else "normal"
        now = float(self._curve_value(curve)(self._live))
        if math.isnan(now):
            return ""
        tip = f"Output {round(now * 100)} %"
        if self._precision_live:
            tip += f"  ·  Precision {self._precision_live}"
        if self._left_out:
            tip += "  ·  before " + ", ".join(self._left_out)
        return tip

    def _curve_value(self, curve: str) -> Callable[[float], float]:
        """The curve's value function, as Run gives it: Axis Sensitivity
        (Basic) or the Response Curve's (Advanced)."""
        data = self._active(curve)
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

    def _active(self, curve: str) -> Any:  # noqa: ANN401 - ResponseCurveData | None
        """The curve's Advanced data when Advanced is selected, else None
        (kept Advanced data of a Basic curve is not in use)."""
        if self._kind.get(curve) != "advanced":
            return None
        return self._advanced[curve]

    @QtCore.Property(str, notify=changed)
    def normalKind(self) -> str:  # noqa: N802
        return self._kind["normal"]

    @QtCore.Property(str, notify=changed)
    def precisionKind(self) -> str:  # noqa: N802
        return self._kind["precision"]

    @QtCore.Property(QtCore.QObject, constant=True)
    def placeholderEditor(self) -> QtCore.QObject:  # noqa: N802
        return qml_object(self._placeholder)

    @QtCore.Property(QtCore.QObject, notify=changed)
    def normalCurveEditor(self) -> QtCore.QObject | None:  # noqa: N802
        """The Advanced editor while Advanced is selected; a Basic curve's
        kept editor stays alive but is not shown."""
        if self._kind["normal"] != "advanced" or self._editors["normal"] is None:
            return None
        return qml_object(self._editors["normal"])

    @QtCore.Property(QtCore.QObject, notify=changed)
    def precisionCurveEditor(self) -> QtCore.QObject | None:  # noqa: N802
        if self._kind["precision"] != "advanced" or self._editors["precision"] is None:
            return None
        return qml_object(self._editors["precision"])

    @QtCore.Slot(str, str, result=bool)
    def setKind(self, curve: str, kind: str) -> bool:  # noqa: N802
        """Basic -> Advanced the first time: a private Response Curve
        through points of the Basic curve, deadzone default; after that the
        kept Advanced curve and editor as they were. Advanced -> Basic keeps
        the Advanced side (no question) and shows the tab's Basic values.
        Save writes only the selected kind (round 5, item 2)."""
        if curve not in CURVES or kind not in KINDS:
            return False
        if kind == self._kind[curve]:
            return True
        self.commitStep()
        self._kind[curve] = kind
        if kind == "advanced" and self._advanced[curve] is None:
            from action_plugins.response_curve import ResponseCurveData
            from gremlin import spline
            from gremlin.axis_shaping import basic_to_bezier

            curvature, output = self._normal if curve == "normal" else self._precision
            data = ResponseCurveData(InputType.JoystickAxis)
            points, slopes = basic_to_bezier(
                shape=self._shape,
                gentle_end=self._gentle_end,
                curvature=curvature,
                output_range=output,
            )
            data.curve = spline.bezier_through(points, slopes)
            self._set_advanced(curve, data)
        self._trace(f"{curve} curve: {'Advanced' if kind == 'advanced' else 'Basic'}")
        self._edit()
        self.commitStep()
        return True

    def _set_advanced(self, curve: str, data: Any) -> None:  # noqa: ANN401
        """The private copy and its editor (the one Response Curve editor,
        detached from any binding)."""
        from action_plugins.response_curve.model import ResponseCurveModel

        self._drop_editor(curve)
        self._advanced[curve] = data
        # The Rust editor's view: its signals and slots by name.
        editor: Any = ResponseCurveModel.detached(data, self)
        self._editors[curve] = editor
        self._seen[curve] = self._fingerprint(data)
        editor.edited.connect(lambda: self._on_curve_edited(curve))
        editor.deadzone  # noqa: B018 - made now, so its edits are heard
        editor.setCurveColor(CURVE_COLORS[curve])
        editor.setShowUnchanged(True)

    def _kept_of(self, curve: str) -> dict | None:
        """The curve's editor's kept curve per Curve type (copies), None
        without an editor."""
        editor = self._editors.get(curve)
        return editor.keptCurves() if editor is not None else None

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
        if values is None or curve not in CURVES:
            return
        self.commitStep()
        if curve == "precision":
            self._precision = values
        else:
            self._normal = values
        self._trace(f"{curve} quick pick: {name}")
        self._edit()
        self.commitStep()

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
        self.commitStep()
        self._button = button
        self._preview_switched = False
        self._edit()
        self._sync_poll()
        self.commitStep()
        self._end_capture(True)

    @QtCore.Slot(str, bool)
    def setAlsoAxis(self, key: str, ticked: bool) -> None:  # noqa: N802
        for row in self._also:
            if row["key"] == key and row["ticked"] != bool(ticked):
                self.commitStep()
                row["ticked"] = bool(ticked)
                self._trace(f"Apply to {key}: {'ticked' if ticked else 'cleared'}")
                self._edit()
                self.commitStep()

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

    # Window Undo/Redo and the menu actions (S155).

    def _snapshot(self) -> dict:
        """Every editable setting; Advanced curves as copies of their own."""
        advanced = {
            curve: self._clone(data) if data is not None else None
            for curve, data in self._advanced.items()
        }
        kept = {curve: self._kept_of(curve) for curve in CURVES}
        button = self._button
        return {
            "shape": self._shape,
            "gentle_end": self._gentle_end,
            "gentle_none": self._gentle_none,
            "normal": self._normal,
            "precision": self._precision,
            "precision_on": self._precision_on,
            "button": button,
            "works": self._works,
            "also": {row["key"]: row["ticked"] for row in self._also},
            "kind": dict(self._kind),
            "advanced": advanced,
            "kept": kept,
            "dirty": self._dirty,
            # What tells two snapshots apart (not dirty).
            "same": (
                self._shape,
                self._gentle_end,
                self._gentle_none,
                self._normal,
                self._precision,
                self._precision_on,
                button.ident() if button is not None else None,
                self._works,
                tuple(sorted((row["key"], row["ticked"]) for row in self._also)),
                tuple(self._kind[curve] for curve in CURVES),
                tuple(
                    self._fingerprint(data) if data is not None else None
                    for data in advanced.values()
                ),
            ),
        }

    @staticmethod
    def _clone(data: Any) -> Any:  # noqa: ANN401 - ResponseCurveData
        """A copy sharing nothing, with the same id (so the same curve has
        the same fingerprint)."""
        from action_plugins.response_curve import curve_copy

        new = curve_copy(data)
        new._id = data._id
        return new

    def _restore(self, snap: dict) -> None:
        self._shape = snap["shape"]
        self._gentle_end = snap["gentle_end"]
        self._gentle_none = snap["gentle_none"]
        self._normal = snap["normal"]
        self._precision = snap["precision"]
        self._precision_on = snap["precision_on"]
        if snap["button"] is not self._button or snap["works"] != self._works:
            self._preview_switched = False
        self._button = snap["button"]
        self._works = snap["works"]
        for row in self._also:
            row["ticked"] = snap["also"].get(row["key"], row["ticked"])
        self._kind = dict(snap["kind"])
        for curve in CURVES:
            want = snap["advanced"][curve]
            have = self._advanced[curve]
            if want is None:
                if have is not None:
                    self._drop_editor(curve)
                    self._advanced[curve] = None
            elif have is None or self._fingerprint(have) != self._fingerprint(want):
                # A new editor on a fresh copy; an unchanged one is kept.
                self._set_advanced(curve, self._clone(want))
            editor = self._editors[curve]
            if editor is not None and snap["kept"][curve] is not None:
                editor.restoreKept(snap["kept"][curve])
        self._dirty = snap["dirty"]
        self.changed.emit()
        self.liveChanged.emit()
        self._sync_poll()

    def _clear_history(self) -> None:
        self._undo.clear()
        self._redo.clear()
        self._base = self._snapshot()
        self.historyChanged.emit()

    @QtCore.Property(bool, notify=historyChanged)
    def canUndo(self) -> bool:  # noqa: N802
        return bool(self._undo)

    @QtCore.Property(bool, notify=historyChanged)
    def canRedo(self) -> bool:  # noqa: N802
        return bool(self._redo)

    @QtCore.Slot()
    def commitStep(self) -> None:  # noqa: N802
        """Ends a step: everything changed since the last one (a whole
        drag) is one Undo step. Nothing changed, no step."""
        now = self._snapshot()
        if now["same"] == self._base["same"]:
            return
        self._undo.append(self._base)
        del self._undo[:-UNDO_LIMIT]
        self._redo.clear()
        self._base = now
        self.historyChanged.emit()

    @QtCore.Slot()
    def undo(self) -> None:
        self.commitStep()
        if not self._undo:
            return
        self._trace("Undo")
        self._redo.append(self._base)
        self._base = self._undo.pop()
        self._restore(self._base)
        self.historyChanged.emit()

    @QtCore.Slot()
    def redo(self) -> None:
        self.commitStep()
        if not self._redo:
            return
        self._trace("Redo")
        self._undo.append(self._base)
        self._base = self._redo.pop()
        self._restore(self._base)
        self.historyChanged.emit()

    @QtCore.Slot(str, str)
    def copyCurve(self, from_: str, to: str) -> None:  # noqa: N802
        """Copy Normal to Precision (or back): the selected kind and the
        Basic values; from an Advanced curve also its copy (its own editor,
        with the kept curve per Curve type). From a Basic curve the target's
        kept Advanced side stays kept (round 5, item 2)."""
        if from_ not in CURVES or to not in CURVES or from_ == to:
            return
        self.commitStep()
        self._trace(f"Copy {from_} to {to}")
        values = self._normal if from_ == "normal" else self._precision
        if to == "normal":
            self._normal = values
        else:
            self._precision = values
        self._kind[to] = self._kind[from_]
        data = self._active(from_)
        if data is not None:
            from action_plugins.response_curve import curve_copy

            kept = self._kept_of(from_)
            self._set_advanced(to, curve_copy(data))
            if kept is not None:
                self._editors[to].restoreKept(kept)
        self._edit()
        self.commitStep()

    @QtCore.Slot(str)
    def resetToLinear(self, curve: str) -> None:  # noqa: N802
        """Basic: curvature 0, output 100. Advanced: the straight line of
        its curve type and the default deadzone (stays Advanced)."""
        if curve not in CURVES:
            return
        self.commitStep()
        self._trace(f"Reset to Linear: {curve}")
        data = self._active(curve)
        if data is None:
            if curve == "normal":
                self._normal = QUICK_PICKS["linear"]
            else:
                self._precision = QUICK_PICKS["linear"]
        else:
            new = self._clone(data)
            new.curve = self._linear_curve(data.curve)
            new.deadzone = list(DEFAULT_DEADZONE)
            kept = self._kept_of(curve)
            self._set_advanced(curve, new)
            if kept is not None:
                # The other Curve types' kept curves stay.
                self._editors[curve].restoreKept(kept)
        self._edit()
        self.commitStep()

    @QtCore.Slot(str)
    def resetBasicToDefault(self, curve: str) -> None:  # noqa: N802
        """Basic only: this curve's Curvature 0 and Output range 100, and
        Gentle at None (it is the window's one setting, so it reads None
        while the other Basic curve is 0 too, else the other curve's
        Curvature keeps it off None). Control style stays. One Undo step."""
        if curve not in CURVES or self._active(curve) is not None:
            return
        self.commitStep()
        self._trace(f"{curve} Basic reset to default")
        if curve == "precision":
            self._precision = (0, 100)
        else:
            self._normal = (0, 100)
        self._gentle_none = True
        self._edit()
        self.commitStep()

    @staticmethod
    def _linear_curve(old: Any) -> Any:  # noqa: ANN401
        """The straight line in the curve's type; a Cubic Bezier Spline gets
        the smooth Linear Bezier (handles along the line)."""
        from gremlin import spline

        if isinstance(old, spline.CubicBezierSpline):
            return spline.bezier_through([(-1.0, -1.0), (1.0, 1.0)], [1.0, 1.0])
        return type(old)()

    @QtCore.Slot()
    def revertToSaved(self) -> None:  # noqa: N802
        """Reads the axis again as open() does; one Undo step."""
        if not self._key:
            return
        self.commitStep()
        self._trace("Revert to Saved")
        self._read(self._key)
        self.commitStep()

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
        for key in keys:
            if not self._call("canDelete", key):
                if self._call("paneDirty"):
                    self._pane_held = [key]
                    logging.getLogger("system").info(
                        f"Sensitivity: not written: {PANE_OPEN}"
                    )
                    self.changed.emit()
                    return True
                self._call("endPane")
        return False

    def _pane_holds(self) -> bool:
        """A refused write's pane is still open with changes."""
        if not self._pane_held or self._layout is None:
            return False
        return any(
            not self._call("canDelete", key) and self._call("paneDirty")
            for key in self._pane_held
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

        # One Undo step on the page: the page snapshots the input around the
        # edit (the Rust model's applyEdit runs it through the backend).
        # While the page's step runs its slots can't be asked: what the edit
        # reads of the page is read first.
        backend = self._backend()
        items = {
            parent_key(i.type, i.id): i
            for i in map(self._page_item, json.loads(str(self._call("orderedItems"))))
        }
        self._held = {
            "guid": self._device_guid(),
            "mode": self._mode(),
            "items": {
                k: {"kind": InputType.to_string(v.type), "id": v.id,
                    "choiceLabel": v.choice_label}
                for k, v in items.items()
            },
        }
        backend.pending_edit = edit
        try:
            return bool(self._call("applyEdit", key, label))
        finally:
            backend.pending_edit = None
            self._held = None

    def _new_piece(self, real: Any, curve: str, label: str) -> Any:  # noqa: ANN401
        """The slot's action: a Response Curve copied from the private data
        (Advanced) or Axis Sensitivity (Basic) (S156): the selected kind
        only; a kept other side is never written."""
        data = self._active(curve)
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
        self._trace(f"Save: {'written' if done else 'failed'} ({len(keys)} axes)")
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
        self._trace(f"Remove: {'done' if done else 'failed'}")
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
