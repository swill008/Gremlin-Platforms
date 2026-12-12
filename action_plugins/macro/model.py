# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Macro's editor (UI side; registered by gremlin.ui.action_models): a Rust
model (gremlin_ui `MacroModel`, its step list and step models; 05, Rust port
H24 part b). The macro's data stays here: these are the functions the Rust
editor calls to read and write it, and the recorder's listener connections
(Python's own, so events reach the editor as before: queued to the Qt thread
with QTimer.singleShot(0))."""

from __future__ import annotations

import ast
import itertools
import uuid
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

from action_plugins import common
from action_plugins.macro import MacroData, MacroRepeatModes
from gremlin import clock, edits, keyboard, macro, rust_ui
from gremlin.config import Configuration
from gremlin.error import KeyboardError
from gremlin.logical_device import LogicalDevice
from gremlin.macro_raw import RawMacroStep
from gremlin.modules import output
from gremlin.osc import OscDevice
from gremlin.signal import signal
from gremlin.types import AxisMode, HatDirection, InputType, MouseButton
from gremlin.ui import input_identifier
from gremlin.ui import rust_action_editors as editors
from gremlin.ui import util as ui_util

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.action_model import SequenceIndex
    from gremlin.ui.profile import InputItemBindingModel

TAG = "macro"

# Step models' keys (an editor's record maps them to its steps) and queued
# recorder events' tokens.
_keys = itertools.count(1)
_tokens = itertools.count(1)


def _data(rec: Any) -> MacroData:  # noqa: ANN401
    return cast(MacroData, rec.data)


# ---- InputIdentifier (Logical Device steps) ---------------------------------
# Made and read through gremlin.ui.input_identifier, the one helper.


def _identifier_of(
    parent: QtCore.QObject, input_type: InputType, input_id: int | None
) -> int:
    """A Logical Device InputIdentifier, a child of `parent`; its address."""
    ident = input_identifier.make(
        LogicalDevice.device_guid, input_type, input_id, parent=parent
    )
    return int(shiboken6.getCppPointer(ident)[0])


def _identifier_fields(address: int) -> tuple[InputType, int] | None:
    """The input type and number of the InputIdentifier at `address`."""
    if not address:
        return None
    ident = shiboken6.wrapInstance(address, QtCore.QObject)
    _guid, input_type, input_id = input_identifier.fields(ident)
    if input_type is None:
        return None
    return cast(InputType, input_type), cast(int, input_id)


# ---- a step's fields as the editor reads and writes them --------------------


def _value(value: object) -> object:
    if isinstance(value, HatDirection):
        return {"hat": HatDirection.to_string(value)}
    return value


def _fields(step: Any) -> dict[str, object]:  # noqa: ANN401
    """The step's fields under their attribute names (enums by their names)."""
    t = InputType.to_string
    match step.tag:
        case "joystick":
            return {
                "device_guid": str(step.device_guid),
                "input_type": t(step.input_type),
                "input_id": step.input_id,
                "value": _value(step.value),
                "axis_mode": AxisMode.to_string(step.axis_mode),
            }
        case "key":
            key = step.key
            return {
                "key": None
                if key is None
                else [key.name, key.scan_code, bool(key.is_extended)],
                "is_pressed": bool(step.is_pressed),
            }
        case "logical-device":
            return {
                "_input_type": t(step._input_type),
                "_input_id": step._input_id,
                "_uid": getattr(step, "_uid", None),
                "value": _value(step.value),
                "axis_mode": AxisMode.to_string(step.axis_mode),
            }
        case "osc":
            return {
                "uid": step.uid,
                "input_type": t(step.input_type),
                "value": _value(step.value),
            }
        case "mouse-button":
            return {
                "button": MouseButton.to_string(step.button),
                "is_pressed": bool(step.is_pressed),
            }
        case "mouse-motion":
            return {"dx": step.dx, "dy": step.dy}
        case "pause":
            return {"duration": step.duration}
        case "vjoy":
            return {
                "vjoy_id": step.vjoy_id,
                "input_type": t(step.input_type),
                "input_id": step.input_id,
                "value": _value(step.value),
                "axis_mode": AxisMode.to_string(step.axis_mode),
            }
        case _:
            return {"problem": cast(RawMacroStep, step).problem}


def _py_value(rec: Any, name: str, value: Any) -> object:  # noqa: ANN401
    """A field the editor sends back, as the step holds it."""
    if value is None:
        return None
    match name:
        case "device_guid":
            return uuid.UUID(value)
        case "input_type" | "_input_type":
            return InputType.to_enum(value)
        case "value":
            return (
                HatDirection.to_enum(value["hat"]) if isinstance(value, dict) else value
            )
        case "axis_mode":
            return AxisMode.to_enum(value)
        case "button":
            return MouseButton.to_enum(value)
        case "key":
            scan, ext = int(value[1]), bool(value[2])
            found = rec.extra.setdefault("keys", {}).get((scan, ext))
            return found if found is not None else keyboard.key_from_code(scan, ext)
    return value


def _counted(write: Callable[[], None]) -> int:
    """Runs `write`; how many edits it noted."""
    real = edits.note_edit
    count = 0

    def counting() -> None:
        nonlocal count
        count += 1
        real()

    edits.note_edit = counting
    try:
        write()
    finally:
        edits.note_edit = real
    return count


def _pad(noted: int, expected: int) -> None:
    """The rest of the edits the rules counted (a field set twice, then back:
    Python's assignments noted each)."""
    for _ in range(expected - noted):
        edits.note_edit()


def _set_fields(rec: Any, step: Any, fields: dict) -> None:  # noqa: ANN401
    for name, value in fields.items():
        setattr(step, name, _py_value(rec, name, value))


# ---- the step list -----------------------------------------------------------


def _key_of(rec: Any, step: Any) -> int:  # noqa: ANN401
    steps: dict[int, Any] = rec.extra.setdefault("steps", {})
    key = next(_keys)
    steps[key] = step
    return key


def _macro_steps(rec: Any) -> list:  # noqa: ANN401
    """As ActionListModel.__init__: a model (key) for every step."""
    return [[_key_of(rec, step), step.tag] for step in _data(rec).actions]


def _step_read(rec: Any, key: int) -> dict:  # noqa: ANN401
    step = rec.extra["steps"][key]
    return {"tag": step.tag, "f": _fields(step)}


def _step_write(rec: Any, key: int, fields: dict, expected: int) -> None:  # noqa: ANN401
    step = rec.extra["steps"][key]
    _pad(_counted(lambda: _set_fields(rec, step, fields)), expected)


def _macro_read(rec: Any) -> dict:  # noqa: ANN401
    data = _data(rec)
    return {
        "repeat_mode": data.repeat_mode.name,
        "count": data.repeat_data.count,
        "delay": data.repeat_data.delay,
        "is_exclusive": bool(data.is_exclusive),
        "is_preemptive": bool(data.is_preemptive),
        "steps": len(data.actions),
    }


def _new_step(rec: Any, spec: dict) -> Any:  # noqa: ANN401
    match spec["make"]:
        case "create":
            # As MacroModel.addAction: the kind's own create(), then what the
            # editor set (a vJoy step on the first claimed output).
            step = macro.STEP_TYPES[spec["tag"]].create()
            now = _fields(step)
            changed = {k: v for k, v in spec["f"].items() if now.get(k) != v}
            _set_fields(rec, step, changed)
            return step
        case "pause":
            return macro.PauseAction(spec["duration"])
        case _:
            return _recorded_step(rec, spec["token"])


def _recorded_step(rec: Any, token: int) -> Any:  # noqa: ANN401
    """The step MacroRecorder made of the queued event."""
    entry = rec.extra["events"].pop(token)
    if entry[0] == "osc":
        _, uid, kind, value = entry
        if kind == "axis":
            return macro.OscAction(uid, InputType.JoystickAxis, float(value))
        return macro.OscAction(uid, InputType.JoystickButton, bool(value))
    event = entry[1]
    match event.event_type:
        case InputType.Keyboard:
            scan, ext = event.identifier
            key = rec.extra.setdefault("keys", {}).get((int(scan), bool(ext)))
            if key is None:
                key = ui_util.key_from_code(*event.identifier)
            return macro.KeyAction(key, event.is_pressed)
        case InputType.Mouse:
            return macro.MouseButtonAction(event.identifier, event.is_pressed)
        case InputType.JoystickButton:
            return macro.JoystickAction(
                event.device_guid, event.event_type, event.identifier, event.is_pressed
            )
        case _:
            return macro.JoystickAction(
                event.device_guid, event.event_type, event.identifier, event.value
            )


def _macro_write(rec: Any, fields: dict, new: list, expected: int) -> None:  # noqa: ANN401
    data = _data(rec)
    pending: list = rec.extra.setdefault("pending", [])

    def write() -> None:
        for name, value in fields.items():
            if name == "repeat_mode":
                data.repeat_mode = MacroRepeatModes[value]
            elif name in ("count", "delay"):
                setattr(data.repeat_data, name, value)
            else:
                setattr(data, name, value)
        for spec in new:
            pending.append(_new_step(rec, spec))

    _pad(_counted(write), expected)


def _macro_insert(rec: Any, row: int) -> list:  # noqa: ANN401
    step = rec.extra["pending"].pop(0)
    _data(rec).actions.insert(row, step)
    return [_key_of(rec, step), step.tag]


def _macro_remove(rec: Any, row: int) -> None:  # noqa: ANN401
    del _data(rec).actions[row]


def _macro_move(rec: Any, source: int, destination: int) -> None:  # noqa: ANN401
    actions = _data(rec).actions
    step = actions.pop(source)
    actions.insert(destination - 1 if destination > source else destination, step)


# ---- what the rules read from outside ----------------------------------------


def _world(rec: Any, what: str, *args: Any) -> object:  # noqa: ANN401
    match what:
        case "label":
            guid, input_type, input_id = args
            return common.joystick_label(
                uuid.UUID(guid), InputType.to_enum(input_type), input_id
            )
        case "logical_uid":
            return LogicalDevice().uid_of(InputType.to_enum(args[0]), args[1])
        case "logical_ident":
            ident = LogicalDevice().identifier_of_uid(args[0])
            return (
                None if ident is None else [InputType.to_string(ident.type), ident.id]
            )
        case "logical_first":
            inputs = LogicalDevice().inputs_of_type()
            if not inputs:
                return None
            first = inputs[0]
            value = True if first.type == InputType.JoystickButton else first._value
            return [InputType.to_string(first.type), first.id, _value(value)]
        case "osc_rows":
            return [
                [row.uid, row.label, InputType.to_string(row.input_type)]
                for row in OscDevice().rows.rows()
            ]
        case "first_claimed":
            first = output.first_claimed_output(
                [
                    InputType.JoystickButton,
                    InputType.JoystickAxis,
                    InputType.JoystickHat,
                ]
            )
            if first is None:
                return None
            vjoy_id, input_type, input_id = first
            return [vjoy_id, InputType.to_string(input_type), input_id]
        case "key":
            where, scan, ext = args
            # The recorder's key table, or the step model's (as before).
            lookup = (
                ui_util.key_from_code if where == "record" else keyboard.key_from_code
            )
            try:
                key = lookup(scan, ext)
            except KeyboardError as e:
                return {"error": str(getattr(e, "value", e))}
            rec.extra.setdefault("keys", {})[(scan, ext)] = key
            return [key.name, key.scan_code, bool(key.is_extended)]
    raise KeyError(what)


def _clock(_rec: Any, which: str) -> object:  # noqa: ANN401
    if which == "monotonic":
        return clock.monotonic()
    return ui_util.time.monotonic_ns()


def _record_config(_rec: Any) -> dict:  # noqa: ANN401
    config = ui_util.Configuration()
    return {
        "min_change": config.value("action", "macro", "axis-minimum-change-amount"),
        "min_interval": config.value("action", "macro", "axis-minimum-time-interval"),
    }


def _macro_init(rec: Any) -> dict:  # noqa: ANN401
    return {**rec.extra["config"], **_record_config(rec)}


def _macro_ident(rec: Any, step: int, input_type: str, input_id: int | None) -> int:  # noqa: ANN401
    # TEMP (TMP-6): removed at J3 (the switch); Python editor model over Rust
    parent = rust_ui.wrap(step, None)
    return _identifier_of(parent, InputType.to_enum(input_type), input_id)


def _ident_fields(_rec: Any, address: int) -> list | None:  # noqa: ANN401
    found = _identifier_fields(address)
    return None if found is None else [InputType.to_string(found[0]), found[1]]


# ---- the recorder ------------------------------------------------------------


class _Recorder:
    """MacroRecorder's listener side: what the listeners call. Each event
    goes to the editor on the next zero-delay timer turn, as before."""

    def __init__(self, handle: int) -> None:
        self._handle = handle

    def _queue_event_recording(self, event: Any) -> None:  # noqa: ANN401
        # Only what the hardware does: not macro steps, refresh axes or
        # Hat as Buttons (GL-244).
        if getattr(event, "synthetic", False):
            return
        QtCore.QTimer.singleShot(0, lambda: self._record_event(event))

    def _record_event(self, event: Any) -> None:  # noqa: ANN401
        _deliver(self._handle, ("event", event), "recordEvent", _plain(event))

    def _queue_osc_recording(self, uid: str, kind: str, value: object) -> None:
        QtCore.QTimer.singleShot(0, lambda: self._record_osc(uid, kind, value))

    def _record_osc(self, uid: str, kind: str, value: object) -> None:
        number = float(value) if kind == "axis" else float(bool(value))  # type: ignore[arg-type]
        _deliver(
            self._handle, ("osc", uid, kind, value), "recordOsc", uid, kind, number
        )


def _plain(event: Any) -> dict:  # noqa: ANN401
    """A queued event as the editor reads it."""
    kind = event.event_type
    out: dict[str, object] = {
        "kind": InputType.to_string(kind),
        "guid": str(event.device_guid),
        "synthetic": bool(getattr(event, "synthetic", False)),
    }
    match kind:
        case InputType.Keyboard:
            scan, ext = event.identifier
            out.update(scan=int(scan), ext=bool(ext), pressed=bool(event.is_pressed))
        case InputType.Mouse:
            out.update(
                button=MouseButton.to_string(event.identifier),
                pressed=bool(event.is_pressed),
            )
        case InputType.JoystickButton:
            out.update(id=int(event.identifier), pressed=bool(event.is_pressed))
        case InputType.JoystickAxis:
            out.update(id=int(event.identifier), value=float(event.value))
        case InputType.JoystickHat:
            out.update(
                id=int(event.identifier), value=HatDirection.to_string(event.value)
            )
    return out


def _deliver(handle: int, entry: tuple, slot: str, *args: object) -> None:
    """A queued event to the editor. An editor deleted while recording still
    has its listeners (as Python's had): its rules decide, and where Python's
    call appended a step it raised on the deleted list; so does this."""
    rec = editors._records.get(handle)  # noqa: SLF001 - the editors' own records
    if rec is None:
        return
    if rec.qobject is None or not shiboken6.isValid(rec.qobject):
        if rec.extra.get("orphan"):
            kind = "event" if slot == "recordEvent" else "osc"
            rust_ui.load().macro_orphan_record(
                handle, kind, args[0] if kind == "event" else list(args)
            )
        return
    token = next(_tokens)
    events = cast(dict, rec.extra.setdefault("events", {}))
    events[token] = entry
    try:
        editors.invoke(rec.qobject, slot, token, *args)
    finally:
        events.pop(token, None)


def _listener(rec: Any, connect: bool, kind: str) -> None:  # noqa: ANN401
    el = ui_util.event_handler.EventListener()
    event_signal = getattr(el, f"{kind}_event")
    callback = rec.extra["recorder"]._queue_event_recording
    if connect:
        event_signal.connect(callback)
        return
    # Attempt to disconnect, failure is silently ignored.
    try:
        event_signal.disconnect(callback)
    except RuntimeError:
        pass


def _osc_recorder(rec: Any, add: bool) -> None:  # noqa: ANN401
    from gremlin.osc import OscRuntime

    callback = rec.extra["recorder"]._queue_osc_recording
    if add:
        OscRuntime().add_recorder(callback)
    else:
        OscRuntime().remove_recorder(callback)


def _config_set(_rec: Any, text: str) -> None:  # noqa: ANN401
    name, value = text.split("=", 1)
    Configuration().set(
        "action",
        "macro",
        name,
        ast.literal_eval(value) if name == "record-event-types" else value == "True",
    )


def _notify(_rec: Any, text: str) -> None:  # noqa: ANN401
    title, message = text.split("|", 1)
    signal.showNotification.emit(title, message)


def _qml_path(_rec: Any) -> str:  # noqa: ANN401
    return "file:///" + QtCore.QFile("core_plugins:macro/MacroAction.qml").fileName()


editors.register_tag(
    TAG,
    {
        "qml_path": _qml_path,
        "macro_init": _macro_init,
        "macro_config": _record_config,
        "macro_read": _macro_read,
        "macro_write": _macro_write,
        "macro_steps": _macro_steps,
        "macro_insert": _macro_insert,
        "macro_remove": _macro_remove,
        "macro_move": _macro_move,
        "step_read": _step_read,
        "step_write": _step_write,
        "macro_world": _world,
        "macro_clock": _clock,
        "macro_ident": _macro_ident,
        "macro_orphaned": lambda rec: rec.extra.__setitem__("orphan", True),
        "ident_fields": _ident_fields,
        "config.set": _config_set,
        "showNotification": _notify,
        "highlight.hold": lambda rec, holder: (
            ui_util.shared_state.hold_input_highlighting(holder)
        ),
        "highlight.release": lambda rec, holder: (
            ui_util.shared_state.release_input_highlighting(holder)
        ),
        "listener.connect": lambda rec, kind: _listener(rec, True, kind),
        "listener.disconnect": lambda rec, kind: _listener(rec, False, kind),
        "mouse_hook.acquire": lambda rec, _a: (
            ui_util.windows_event_hook.MouseHook().acquire()
        ),
        "mouse_hook.release": lambda rec, _a: (
            ui_util.windows_event_hook.MouseHook().release()
        ),
        "osc.add_recorder": lambda rec, _a: _osc_recorder(rec, True),
        "osc.remove_recorder": lambda rec, _a: _osc_recorder(rec, False),
    },
)


class _MacroRustModel(editors.RustModel):
    """The Rust MacroModel, with what Python's took at its making: its
    recorder's holder name and the record settings then."""

    def __call__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject | None,
    ) -> editors.RustEditor:
        holder = f"record-{next(ui_util._holder_ids)}"  # noqa: SLF001 - the recorders' numbers
        events = [
            InputType.to_string(InputType.to_enum(s))
            for s in Configuration().value("action", "macro", "record-event-types")
        ]
        timings = bool(Configuration().value("action", "macro", "record-timings"))
        view = super().__call__(data, binding_model, action_index, parent_index, parent)
        rec = editors._records[view.handle]  # noqa: SLF001 - the editors' own records
        rec.extra["config"] = {"events": events, "timings": timings, "holder": holder}
        rec.extra["recorder"] = _Recorder(view.handle)
        # After the record's own removal (connected first): an editor deleted
        # while recording keeps its record for the events still queued to it.
        view.qobject.destroyed.connect(lambda *_a, r=rec: _keep_orphan(r))
        return view


def _keep_orphan(rec: Any) -> None:  # noqa: ANN401
    if rec.extra.get("orphan"):
        rec.qobject = None
        editors._records[rec.handle] = rec  # noqa: SLF001 - the editors' own records


model = _MacroRustModel(TAG, "MacroModel")
