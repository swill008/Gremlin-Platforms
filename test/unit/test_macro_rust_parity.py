# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Macro editor on Rust (native/crates/ui/src/action_editor_models/
macro_editor.rs) against its frozen Python model (testdata/frozen_models/
macro.py), side by side over the golden generator's fakes (gen_macro.py):
the macro's and each step's data after every step, the property values QML
reads, the signals, program notices, list signals and log lines in order,
the edit count, and recording on a virtual clock (the pause between steps,
which axis changes count). A Python raise is the Rust slot's logged
`<slot> raised: <class>: <text>` line (RUST-H8-SLOT-RAISE).

Races, deterministic: an input event queued while a step is edited, recording
stopped while an event is queued, and the editor deleted while recording."""

from __future__ import annotations

import importlib.util
import logging
import re
import sys
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest
import shiboken6
from PySide6 import QtCore

import action_plugins.macro as macro_mod
import action_plugins.macro.model as rust_model
import gremlin.edits as edits
import gremlin.macro as gmacro
import gremlin.modules.output as output
import gremlin.osc as gosc
import gremlin.ui.util as ui_util
from action_plugins import common
from gremlin import clock, device_helpers, keyboard
from gremlin.logical_device import LogicalDevice
from gremlin.signal import signal as program_signal
from gremlin.types import InputType
from gremlin.ui import rust_action_editors as rae
from gremlin.ui import rust_install
from gremlin.ui.action_model import SequenceIndex
from gremlin.ui.rust_action_editors import ObjectView

_TESTDATA = (
    Path(__file__).resolve().parents[2] / "native/crates/ui/src/action_editors/testdata"
)


def _gen() -> ModuleType:
    name = "gen_macro_parity"
    if name in sys.modules:
        return sys.modules[name]
    spec = importlib.util.spec_from_file_location(name, _TESTDATA / "gen_macro.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


GEN = _gen()
FROZEN = GEN.macro_model

# What gen_macro.install patches, kept and put back after each test.
_PATCHED = [
    (keyboard, "key_from_code"),
    (ui_util, "key_from_code"),
    (edits, "note_edit"),
    (gmacro, "event_handler"),
    (gmacro, "mode_manager"),
    (LogicalDevice, "uid_of"),
    (LogicalDevice, "identifier_of_uid"),
    (LogicalDevice, "inputs_of_type"),
    (LogicalDevice, "exists"),
    (gmacro, "OscDevice"),
    (gosc, "OscDevice"),
    (gosc, "OscRuntime"),
    (output, "first_claimed_output"),
    (common, "joystick_label"),
    (ui_util, "Configuration"),
    (ui_util, "event_handler"),
    (ui_util, "windows_event_hook"),
    (ui_util.shared_state, "hold_input_highlighting"),
    (ui_util.shared_state, "release_input_highlighting"),
    (clock, "monotonic"),
    (ui_util, "time"),
    (device_helpers, "clock"),
    (ui_util, "QtCore"),
    (ui_util, "_holder_ids"),
    (FROZEN, "note_edit"),
    (FROZEN, "OscDevice"),
    (FROZEN, "Configuration"),
    (rust_model, "OscDevice"),
    (rust_model, "Configuration"),
    (rust_model, "QtCore"),
    (rae, "note_edit"),
]


class _LateQtCore:
    """QtCore as gen_macro's fakes have it now (its QTimer queues the call)."""

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        return getattr(ui_util.QtCore, name)


@pytest.fixture(autouse=True)
def _restore(monkeypatch: pytest.MonkeyPatch, qapp: object) -> Any:  # noqa: ANN401
    for owner, name in _PATCHED:
        monkeypatch.setattr(owner, name, getattr(owner, name))
    monkeypatch.setattr(rust_model, "QtCore", _LateQtCore())
    logger = logging.getLogger("system")
    monkeypatch.setattr(logger, "handlers", list(logger.handlers))
    monkeypatch.setattr(logger, "propagate", logger.propagate)
    level = logger.level
    yield
    logger.setLevel(level)


# ---- one side's run ------------------------------------------------------------

USER_ROLE = int(QtCore.Qt.ItemDataRole.UserRole)
FLOAT_PROPS = {"axisValue", "duration", "repeatDelay"}
INT_PROPS = {"dx", "dy", "inputId", "vjoyId", "repeatCount"}


def _coerced(name: str, value: object) -> object:
    """A property value as QML gets it (the Qt property's type applied)."""
    if name == "logicalInputIdentifier":
        return None if value is None else (value.input_type, value.input_id)
    if name in FLOAT_PROPS:
        return 0.0 if value is None else float(value)  # type: ignore[arg-type]
    if name in INT_PROPS:
        return 0 if value is None else int(value)  # type: ignore[call-overload]
    if isinstance(value, list):
        return [dict(v) for v in value]
    return value


class Side:
    """One model (the frozen Python one or the Rust one) over the fakes."""

    def __init__(self, rust: bool, variant: int, initial: list) -> None:
        self.rust = rust
        self.rec: list[str] = []
        self.w = GEN.World(
            self.rec,
            {
                "axis-minimum-change-amount": 0.05,
                "axis-minimum-time-interval": 0.01,
                "record-event-types": ["key", "mouse", "button", "axis", "hat"],
                "record-timings": bool(variant % 2 == 0),
            },
            [
                (InputType.JoystickAxis, 2, 0.25),
                (InputType.JoystickButton, 1, True),
            ],
            [
                GEN.SimpleNamespace(
                    uid="osc-1", label="/fader/1", input_type=InputType.JoystickAxis
                ),
                GEN.SimpleNamespace(
                    uid="osc-2", label="/push/1", input_type=InputType.JoystickButton
                ),
            ],
            [None, (2, InputType.JoystickAxis, 3)][variant % 2],
        )
        GEN.install(self.w)
        logger = logging.getLogger("system")
        logger.setLevel(logging.DEBUG)
        logger.propagate = False
        logger.handlers = [GEN._Recorder(self.rec)]
        ui_util._holder_ids = GEN.itertools.count(1)
        rust_model.OscDevice = FROZEN.OscDevice
        rust_model.Configuration = FROZEN.Configuration
        rae.note_edit = lambda: FROZEN.note_edit()
        self.data = macro_mod.create(InputType.JoystickButton)
        self.data.actions = [GEN.make_step(s) for s in initial]
        self.parent = QtCore.QObject()
        self.binding = GEN.Binding()
        index = SequenceIndex(None, None, 0)
        make = rust_model.model if rust else FROZEN.model
        self.model = make(self.data, self.binding, index, index, self.parent)
        self.wired: set[int] = set()
        self.deleted = False
        self._connect()

    # the objects QML reads
    @property
    def qobject(self) -> QtCore.QObject:
        return self.model.qobject if self.rust else self.model

    def list_model(self) -> QtCore.QAbstractListModel:
        if not self.rust:
            return self.model._action_list_model
        lm = self.qobject.property("actions")
        address = shiboken6.getCppPointer(lm)[0]
        return shiboken6.wrapInstance(address, QtCore.QAbstractListModel)

    def steps(self) -> list[Any]:  # noqa: ANN401
        if not self.rust:
            return list(self.model._action_list_model._wrappers)
        lm = self.list_model()
        return [lm.data(lm.index(r, 0), USER_ROLE + 1) for r in range(lm.rowCount())]

    def _connect(self) -> None:
        rec = self.rec
        for name in ("changed", "recordingChanged", "actionChanged"):
            getattr(self.model, name).connect(lambda *a, n=name: rec.append(f"sig:{n}"))
        program_signal.actionsChanged.connect(self._program)
        program_signal.showNotification.connect(self._notice)
        lm = self.list_model()
        lm.rowsInserted.connect(lambda p, f, last: rec.append(f"list.rowsInserted:{f}"))
        lm.rowsRemoved.connect(lambda p, f, last: rec.append(f"list.rowsRemoved:{f}"))
        lm.rowsMoved.connect(
            lambda p, s, e, dp, d: rec.append(f"list.rowsMoved:{s}>{d}")
        )
        if self.rust:
            QtCore.QObject.connect(
                lm,
                QtCore.SIGNAL("actionAdded()"),
                lambda: rec.append("list.actionAdded"),
            )
        else:
            lm.actionAdded.connect(lambda: rec.append("list.actionAdded"))
        self.wire()

    def _program(self, *_a: object) -> None:
        self.rec.append("program:actionsChanged")

    def _notice(self, a: str, b: str) -> None:
        self.rec.append(f"notice:{a}|{b}")

    def close(self) -> None:
        program_signal.actionsChanged.disconnect(self._program)
        program_signal.showNotification.disconnect(self._notice)
        if not self.deleted:
            self.model.dispose()

    def wire(self) -> None:
        if self.deleted:
            return
        for step in self.steps():
            if id(step) in self.wired:
                continue
            self.wired.add(id(step))

            def changed(s: Any = step) -> None:  # noqa: ANN401
                self.rec.append(f"sig:step.changed[{self._row(s)}]")

            if self.rust:
                QtCore.QObject.connect(step, QtCore.SIGNAL("changed()"), changed)
            elif hasattr(step, "changed"):
                step.changed.connect(changed)

    def _row(self, step: Any) -> int:  # noqa: ANN401
        for i, s in enumerate(self.steps()):
            if s is step or (
                self.rust
                and shiboken6.getCppPointer(s) == shiboken6.getCppPointer(step)
            ):
                return i
        return -1

    # what each side shows
    def state(self) -> dict:
        steps = []
        for act, wr in zip(self.data.actions, self.steps(), strict=True):
            tag = act.tag
            props = {}
            for p in GEN.PROPS[tag]:
                try:
                    if self.rust:
                        value = wr.property(p)
                        if p == "logicalInputIdentifier":
                            value = (
                                rust_model._identifier_fields(
                                    shiboken6.getCppPointer(value)[0]
                                )
                                if value is not None
                                else None
                            )
                            value = None if value is None else _Ident(*value)
                    else:
                        # As QML reads it: through the Qt property (the
                        # identifier the getter makes as the Python object).
                        value = (
                            getattr(wr, p)
                            if p == "logicalInputIdentifier"
                            else wr.property(p)
                        )
                    props[p] = _coerced(p, value)
                except Exception as e:  # noqa: BLE001
                    props[p] = f"ERR:{type(e).__name__}"
            steps.append(
                {
                    "tag": tag,
                    "fields": {f: GEN.norm(getattr(act, f)) for f in GEN.FIELDS[tag]},
                    "props": props,
                }
            )
        macro = {p: _coerced(p, self.qobject.property(p)) for p in GEN.MACRO_PROPS}
        return {"macro": macro, "steps": steps, "rows": self.list_model().rowCount()}

    # one operation
    def do(self, op: tuple) -> dict:
        self.rec.clear()
        start = edits.edit_count()
        self.errors: list[str] = []
        try:
            self._perform(op)
        except Exception as e:  # noqa: BLE001
            self.errors.append(f"{type(e).__name__}: {e}")
        self.wire()
        effects = list(self.rec)
        if self.rust:
            # RUST-H8-SLOT-RAISE: the Rust slot logs what Python raised.
            raised = [
                m.group(1)
                for e in effects
                if (m := re.match(r"log:ERROR:\w+ raised: (.*)", e))
            ]
            effects = [e for e in effects if not re.match(r"log:ERROR:\w+ raised: ", e)]
            self.errors.extend(raised)
        return {
            "op": op,
            "effects": effects,
            "errors": self.errors,
            "edits": edits.edit_count() - start,
            "state": None if self.deleted else self.state(),
            "data": [
                self.data.repeat_mode.name,
                self.data.repeat_data.count,
                self.data.repeat_data.delay,
                self.data.is_exclusive,
                self.data.is_preemptive,
            ],
        }

    def _perform(self, op: tuple) -> None:
        kind = op[0]
        if kind == "call":
            getattr(self.model, op[1])(*op[2:])
        elif kind == "prop":
            if self.rust:
                self.qobject.setProperty(op[1], op[2])
            else:
                setattr(self.model, op[1], op[2])
        elif kind == "set":
            step = self.steps()[op[1]]
            if self.rust:
                ObjectView(step).__setattr__(op[2], op[3])
            else:
                setattr(step, op[2], op[3])
        elif kind == "update":
            step = self.steps()[op[1]]
            events = [GEN.make_event(e) for e in op[3]]
            if self.rust:
                plain = rust_install.plain_events(events)
                rae.invoke(step, op[2], plain)
            else:
                getattr(step, op[2])(events)
        elif kind == "delete":
            # The editor goes with its Qt parent (the binding's page closed).
            self.deleted = True
            shiboken6.delete(self.parent)
        elif kind == "tick":
            self.w.ns += int(op[1])
        elif kind == "queue":
            self._recorder()._queue_event_recording(GEN.make_event(op[1]))
        elif kind == "queue_osc":
            self._recorder()._queue_osc_recording(*op[1:])
        elif kind == "flush":
            # Each queued callback in order; a raise ends that callback only.
            todo, self.w.pending = self.w.pending, []
            for fn in todo:
                try:
                    fn()
                except Exception as e:  # noqa: BLE001
                    self.errors.append(f"{type(e).__name__}: {e}")
        else:
            raise ValueError(op)

    def _recorder(self) -> Any:  # noqa: ANN401
        if self.rust:
            return rae._records[self.model.handle].extra["recorder"]
        return self.model._recorder


class _Ident:
    def __init__(self, input_type: InputType, input_id: int) -> None:
        self.input_type = input_type
        self.input_id = input_id


# ---- the scripts ---------------------------------------------------------------------

G1 = str(GEN.G1)
INITIAL = [
    ["joystick", GEN.G1, "axis", 2, 0.5],
    ["key", GEN.CODES[0], True],
    ["logical-device", "button", 1, True],
    ["osc", "osc-1", "axis", 0.5],
    ["mouse-button", "Left", True],
    ["mouse-motion", 5, -3],
    ["pause", 0.25],
    ["vjoy", 1, "button", 2, True, "absolute"],
    ["raw"],
]

EDITS: list[tuple] = [
    ("call", "addAction", "vjoy"),
    ("call", "addAction", "logical-device"),
    ("call", "addAction", "osc"),
    ("call", "addAction", "joystick"),
    ("call", "addAction", "key"),
    ("call", "addAction", "pause"),
    ("call", "addAction", "bogus"),
    ("prop", "repeatMode", "count"),
    ("prop", "repeatCount", 3),
    ("prop", "repeatCount", 3),
    ("prop", "repeatDelay", 0.5),
    ("prop", "repeatMode", "bogus"),
    ("prop", "isExclusive", True),
    ("prop", "isPreemptive", True),
    ("prop", "recordMouse", False),
    ("prop", "recordTimings", True),
    ("set", 0, "axisValue", -1.0),
    ("set", 0, "isPressed", True),
    ("set", 0, "hatDirection", "north"),
    ("update", 0, "updateJoystick", [["button", G1, 7, True, False]]),
    ("update", 0, "updateJoystick", []),
    ("update", 1, "updateKey", [["key", list(GEN.CODES[1]), True, False]]),
    ("update", 1, "updateKey", [["key", list(GEN.BAD_CODE), True, False]]),
    ("set", 1, "isPressed", False),
    ("set", 2, "isPressed", False),
    ("set", 2, "axisMode", "relative"),
    ("set", 3, "inputUid", "osc-2"),
    ("set", 3, "isPressed", False),
    ("set", 3, "inputUid", "gone"),
    ("update", 4, "updateButton", [["mouse", "Wheel Up", True, False]]),
    ("set", 4, "isPressed", False),
    ("set", 5, "dx", -7),
    ("set", 6, "duration", 1.5),
    ("set", 7, "inputType", "axis"),
    ("set", 7, "axisValue", 0.5),
    ("set", 7, "axisMode", "relative"),
    ("set", 7, "inputType", "hat"),
    ("set", 7, "hatDirection", "west"),
    ("set", 7, "hatDirection", "bogus"),
    ("set", 7, "vjoyId", 3),
    ("set", 7, "inputId", 4),
    ("set", 7, "inputType", "bogus"),
    ("call", "dropCallback", 0, 3, "append"),
    ("call", "dropCallback", 2, 0, "prepend"),
    ("call", "dropCallback", 1, 1, "append"),
    ("call", "dropCallback", 0, 1, "sideways"),
    ("call", "removeStep", 4),
    ("call", "removeStep", 40),
]

RECORDING: list[tuple] = [
    ("call", "startRecording"),
    ("call", "startRecording"),
    ("tick", 1_000),
    ("queue", ["key", list(GEN.CODES[0]), True, False]),
    ("tick", 250_000_000),
    ("flush",),
    ("queue", ["key", list(GEN.CODES[0]), False, True]),
    ("flush",),
    ("tick", 5_000_000),
    ("queue", ["axis", G1, 1, 0.5, False]),
    ("queue", ["axis", G1, 1, 0.52, False]),
    ("tick", 20_000_000),
    ("flush",),
    ("queue", ["axis", G1, 1, 0.52, False]),
    ("queue", ["axis", G1, 1, -0.5, False]),
    ("tick", 3_000),
    ("flush",),
    ("queue", ["hat", G1, 1, "north", False]),
    ("queue", ["button", str(GEN.dill.UUID_LogicalDevice), 1, True, False]),
    ("queue", ["mouse", "Back", True, False]),
    ("queue", ["key", list(GEN.BAD_CODE), True, False]),
    ("queue", ["button", G1, 2, True, False]),
    ("tick", 7_000_000),
    ("flush",),
    ("queue_osc", "osc-1", "axis", 0.25),
    ("queue_osc", "osc-2", "button", True),
    ("tick", 2_000_000),
    ("flush",),
    ("prop", "recordJoystickAxis", False),
    ("queue", ["axis", G1, 2, 1.0, False]),
    ("flush",),
    ("call", "stopRecording"),
    ("call", "stopRecording"),
    # a new recording has no pause before its first step
    ("tick", 9_000_000_000),
    ("call", "startRecording"),
    ("queue", ["button", G1, 3, False, False]),
    ("flush",),
    ("call", "stopRecording"),
]

# The races: an event queued during a step edit (flushed from the step's own
# changed handler, as a nested event loop would); recording stopped while an
# event waits in the queue.
RACES: list[tuple] = [
    ("call", "startRecording"),
    ("queue", ["button", G1, 1, True, False]),
    ("set", 6, "duration", 2.0),
    ("flush",),
    ("queue", ["button", G1, 1, False, False]),
    ("call", "stopRecording"),
    ("flush",),
]


def _runs(script: list[tuple], variant: int) -> tuple[list[dict], list[dict]]:
    out = []
    for rust in (False, True):
        side = Side(rust, variant, INITIAL)
        try:
            out.append([side.do(op) for op in script])
        finally:
            side.close()
    return out[0], out[1]


@pytest.mark.parametrize("variant", [0, 1])
@pytest.mark.parametrize("script", ["edits", "recording", "races"])
def test_the_rust_editor_matches_the_python_model(script: str, variant: int) -> None:
    ops = {"edits": EDITS, "recording": RECORDING, "races": RACES}[script]
    py, rs = _runs(ops, variant)
    for p, r in zip(py, rs, strict=True):
        assert r == p, p["op"]


def test_an_event_during_a_step_edit_is_recorded_after_it() -> None:
    """The queued event runs inside the step's changed handler (a nested
    event loop): the step edit has finished writing; the event is appended."""
    for rust in (False, True):
        side = Side(rust, 0, INITIAL)
        try:
            side.do(("call", "startRecording"))
            step = side.steps()[6]
            flushed: list[int] = []

            def nested(s: Side = side) -> None:
                if not flushed:
                    flushed.append(1)
                    s._perform(("queue", ["button", G1, 1, True, False]))
                    s._perform(("flush",))

            if rust:
                QtCore.QObject.connect(step, QtCore.SIGNAL("changed()"), nested)
            else:
                step.changed.connect(nested)
            result = side.do(("set", 6, "duration", 3.0))
            assert flushed
            assert side.data.actions[6].duration == 3.0
            assert side.data.actions[-1].tag == "joystick"
            # the first step of a recording has no pause before it
            assert result["state"]["rows"] == len(INITIAL) + 1
        finally:
            side.close()


# Deleted while recording: the listeners stay connected (as Python's did); each
# queued event the rules would record raises Python's RuntimeError from the
# deleted step list (a pause first: its time is not kept either). Unlike
# Python, the input-highlighting hold is released with the editor (found by
# the port, 05 section 10).
DELETED: list[tuple] = [
    ("call", "startRecording"),
    ("queue", ["button", G1, 1, True, False]),
    ("tick", 1_000),
    ("flush",),
    ("queue", ["button", G1, 1, False, False]),
    ("queue", ["axis", G1, 1, 0.5, False]),
    ("queue", ["button", str(GEN.dill.UUID_LogicalDevice), 1, True, False]),
    ("delete",),
    ("tick", 5_000),
    ("flush",),
    ("tick", 7_000),
    ("queue", ["axis", G1, 1, 0.51, False]),
    ("queue", ["key", list(GEN.CODES[0]), True, False]),
    ("queue_osc", "osc-2", "button", True),
    ("flush",),
]


@pytest.mark.parametrize("variant", [0, 1])
def test_a_queued_event_for_a_deleted_editor_raises_as_python_did(variant: int) -> None:
    py, rs = _runs(DELETED, variant)
    for p, r in zip(py, rs, strict=True):
        if p["op"] == ("delete",):
            # The one difference: the hold goes with the editor.
            assert [e for e in r["effects"] if "highlight.release" not in e] == p[
                "effects"
            ]
            assert any(e.startswith("backend:highlight.release:") for e in r["effects"])
            assert not any("highlight.release" in e for e in p["effects"])
            r = {**r, "effects": p["effects"]}
        assert r == p, p["op"]
    deleted = (
        "RuntimeError: libshiboken: Internal C++ object (ActionListModel)"
        " already deleted."
    )
    assert deleted in py[-1]["errors"] and deleted in py[-6]["errors"]


def test_the_raise_reaches_sys_excepthook(monkeypatch: pytest.MonkeyPatch) -> None:
    """Through the real zero-delay timer, as the program's own hook logs it."""
    seen: list[str] = []
    for rust in (False, True):
        side = Side(rust, 1, INITIAL)
        try:
            side.do(("call", "startRecording"))
            side._perform(("queue", ["button", G1, 1, True, False]))
            side._perform(("delete",))
            hooked: list[str] = []
            monkeypatch.setattr(
                sys, "excepthook", lambda t, v, tb: hooked.append(f"{t.__name__}: {v}")
            )
            for fn in side.w.pending:
                QtCore.QTimer.singleShot(0, fn)
            side.w.pending = []
            deadline = QtCore.QDeadlineTimer(2000)
            while not hooked and not deadline.hasExpired():
                QtCore.QCoreApplication.processEvents()
            seen.append(hooked[0] if hooked else "")
        finally:
            side.close()
    assert seen[0] == seen[1] != ""


def test_the_highlight_hold_goes_with_an_editor_deleted_while_recording() -> None:
    """Found by the Rust port (05 section 10): Python's model kept it held."""
    side = Side(True, 1, INITIAL)
    try:
        side.do(("call", "startRecording"))
        assert "backend:highlight.hold:record-1" in side.rec
        side.rec.clear()
        side._perform(("delete",))
        assert side.rec == ["backend:highlight.release:record-1"]
    finally:
        side.close()


@pytest.mark.filterwarnings("ignore:libpyside. Failed to disconnect:RuntimeWarning")
def test_input_highlighting_comes_back_after_the_editor_is_deleted(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """The real holds: recording pauses highlighting; deleting the editor while it
    records lets it come back (no listener is really connected here)."""
    import rust_macro  # pyright: ignore[reportMissingImports]  (test/)

    from gremlin import shared_state

    listener = GEN.SimpleNamespace(
        keyboard_event=_NoSignal(), mouse_event=_NoSignal(), joystick_event=_NoSignal()
    )
    monkeypatch.setattr(
        ui_util, "event_handler", GEN.SimpleNamespace(EventListener=lambda: listener)
    )
    shared_state.set_suspend_input_highlighting(False)
    recorder = rust_macro.Recorder()
    recorder.start([InputType.JoystickButton], False)
    assert shared_state.suspend_input_highlighting()
    # Deleted as Qt deletes it (deleteLater), never shiboken6.delete: the
    # editor's wrapper has a Python-side parent (rust_ui.wrap), whose freeing
    # at the process's exit then used the freed editor (exit code 139).
    recorder.view.qobject.deleteLater()
    QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
    assert not shared_state.suspend_input_highlighting()


class _NoSignal:
    def connect(self, callback: object) -> None:
        pass

    def disconnect(self, callback: object) -> None:
        pass
