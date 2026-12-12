# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501, PLR0912, PLR0915, C901

"""Makes macro_golden.json: scripted runs of the real Python MacroModel (the step list, the
step models, the repeat settings) and its MacroRecorder, over fakes.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_macro.py

Fakes: the Logical Device (controls and their permanent ids), the OSC input rows, the
claimed vJoy outputs, the joystick label, the Configuration, the event listener, the mouse
hook, input highlighting, the OSC runtime, Qt's zero-delay timer and the clock. Everything
else is the real code. A scenario is a list of ops; after each op the file holds the effects
(signals, program signals, note_edit calls, list-model signals, backend calls, log records,
in the order they happened), the error Python raised and the state of every property.
"""

from __future__ import annotations

import itertools
import json
import logging
import random
import sys
import uuid
import xml.etree.ElementTree as ET
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import action_plugins.macro as macro_mod  # noqa: E402
import dill  # noqa: E402
import gremlin.edits as edits  # noqa: E402
import gremlin.macro as gmacro  # noqa: E402
import gremlin.modules.output as output  # noqa: E402
import gremlin.osc as gosc  # noqa: E402
import gremlin.ui.util as ui_util  # noqa: E402
from action_plugins import common  # noqa: E402
from gremlin import clock, device_helpers, keyboard  # noqa: E402
from gremlin.error import KeyboardError  # noqa: E402
from gremlin.logical_device import LogicalDevice  # noqa: E402
from gremlin.macro_raw import RawMacroStep  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import (  # noqa: E402
    AxisMode,
    Event,
    HatDirection,
    InputType,
    MouseButton,
)
from gremlin.ui.action_model import SequenceIndex  # noqa: E402
from test.unit.frozen_input_identifier import InputIdentifier  # noqa: E402


def _frozen_model() -> Any:  # noqa: ANN401
    """The Python MacroModel as it was before the editor moved to Rust
    (frozen_models/macro.py, unchanged)."""
    import importlib.util

    name = "frozen_model_macro"
    if name in sys.modules:
        return sys.modules[name]
    path = Path(__file__).with_name("frozen_models") / "macro.py"
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


macro_model = _frozen_model()

G1 = uuid.UUID("11111111-1111-1111-1111-111111111111")
G2 = uuid.UUID("22222222-2222-2222-2222-222222222222")
OSC_UUID = gosc.OSC_DEVICE_UUID
IT = {
    "axis": InputType.JoystickAxis,
    "button": InputType.JoystickButton,
    "hat": InputType.JoystickHat,
}
HATS = list(HatDirection)
CODES = [(0x1E, False), (0x30, False), (0x2A, False), (0x48, True), (0x1D, False)]
BAD_CODE = (0x7B, True)


def norm(v: Any) -> str:
    """The text both sides compare: Python's repr, enums as Class.Member."""
    if isinstance(v, (InputType, HatDirection, AxisMode, MouseButton)):
        return f"{type(v).__name__}.{v.name}"
    if isinstance(v, keyboard.Key):
        return f"Key({v.name!r},{v.scan_code},{v.is_extended})"
    if isinstance(v, uuid.UUID):
        return str(v)
    if isinstance(v, InputIdentifier):
        return (
            f"Identifier({norm(v.device_guid)},{norm(v.input_type)},{norm(v.input_id)})"
        )
    if isinstance(v, list):
        return "[" + ", ".join(norm(x) for x in v) + "]"
    if isinstance(v, dict):
        return "{" + ", ".join(f"{k!r}: {norm(x)}" for k, x in v.items()) + "}"
    return repr(v)


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.behavior_type = InputType.JoystickButton
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


class World:
    """Everything the model reaches outside itself, faked, and where it records."""

    def __init__(
        self, rec: list[str], cfg: dict, controls: list, osc_rows: list, claim: Any
    ) -> None:
        self.rec = rec
        self.ns = 1_000_000_000
        self.pending: list = []
        self.cfg_store = dict(cfg)
        self.controls = controls  # (type, id, value)
        self.osc_rows = osc_rows  # SimpleNamespace(uid, label, input_type)
        self.claim = claim
        self.connected: set[str] = set()


def install(w: World) -> None:
    rec = w.rec
    # A fake layout that can't resolve one scan code (BAD_CODE): as the real key table
    # does for a code Windows has no virtual key for.
    real_key_from_code = keyboard.key_from_code

    def fake_key_from_code(scan_code: int, is_extended: bool) -> Any:
        if (scan_code, is_extended) == BAD_CODE:
            msg = f"Invalid scan code specified: ({scan_code}, {is_extended})"
            logging.getLogger("system").warning(msg)
            raise KeyboardError(msg)
        return real_key_from_code(scan_code, is_extended)

    keyboard.key_from_code = fake_key_from_code
    ui_util.key_from_code = fake_key_from_code
    edits.note_edit = lambda: rec.append("edit_noted")
    macro_model.note_edit = lambda: rec.append("note_edit")
    # The real listener starts a keyboard hook thread: a Logical Device step makes one.
    gmacro.event_handler = SimpleNamespace(EventListener=lambda: SimpleNamespace())
    gmacro.mode_manager = SimpleNamespace(ModeManager=lambda: SimpleNamespace())

    def uid_of(self: Any, t: InputType, i: int) -> str | None:
        for ct, ci, _v in w.controls:
            if ct == t and ci == i:
                return f"ld-{InputType.to_string(t)}-{i}"
        return None

    def ident_of(self: Any, uid: str) -> Any:
        for ct, ci, _v in w.controls:
            if uid == f"ld-{InputType.to_string(ct)}-{ci}":
                return LogicalDevice.Input.Identifier(ct, ci)
        return None

    LogicalDevice.uid_of = uid_of
    LogicalDevice.identifier_of_uid = ident_of
    LogicalDevice.inputs_of_type = lambda self, *a: [
        SimpleNamespace(type=t, id=i, _value=v) for t, i, v in w.controls
    ]
    LogicalDevice.exists = lambda self, ident: (
        uid_of(self, ident.type, ident.id) is not None
    )

    class FakeRows:
        def rows(self) -> list:
            return list(w.osc_rows)

        def by_uid(self, uid: str) -> Any:
            return next((r for r in w.osc_rows if r.uid == uid), None)

    class FakeOsc:
        rows = FakeRows()

    gmacro.OscDevice = FakeOsc
    macro_model.OscDevice = FakeOsc
    gosc.OscDevice = FakeOsc

    class FakeRuntime:
        def add_recorder(self, cb: Any) -> None:
            rec.append("backend:osc.add_recorder:")

        def remove_recorder(self, cb: Any) -> None:
            rec.append("backend:osc.remove_recorder:")

    gosc.OscRuntime = FakeRuntime
    output.first_claimed_output = lambda kinds, exclude=None: w.claim
    common.joystick_label = lambda g, t, i: f"<{g}|{t.name}|{i}>"

    class FakeConfig:
        def value(self, *path: str) -> Any:
            return w.cfg_store[path[-1]]

        def set(self, a: str, b: str, key: str, value: Any) -> None:
            w.cfg_store[key] = value
            rec.append(f"backend:config.set:{key}={value!r}")

    macro_model.Configuration = FakeConfig
    ui_util.Configuration = FakeConfig

    class Sig:
        def __init__(self, name: str) -> None:
            self.name = name

        def connect(self, cb: Any) -> None:
            w.connected.add(self.name)
            rec.append(f"backend:listener.connect:{self.name}")

        def disconnect(self, cb: Any) -> None:
            rec.append(f"backend:listener.disconnect:{self.name}")
            if self.name not in w.connected:
                raise RuntimeError("not connected")
            w.connected.discard(self.name)

    class Listener:
        keyboard_event = Sig("keyboard")
        mouse_event = Sig("mouse")
        joystick_event = Sig("joystick")

    ui_util.event_handler = SimpleNamespace(EventListener=lambda: Listener)

    class Hook:
        def acquire(self) -> None:
            rec.append("backend:mouse_hook.acquire:")

        def release(self) -> None:
            rec.append("backend:mouse_hook.release:")

    ui_util.windows_event_hook = SimpleNamespace(MouseHook=lambda: Hook())
    ui_util.shared_state.hold_input_highlighting = lambda h: rec.append(
        f"backend:highlight.hold:{h}"
    )
    ui_util.shared_state.release_input_highlighting = lambda h: rec.append(
        f"backend:highlight.release:{h}"
    )
    clock.monotonic = lambda: w.ns / 1e9
    ui_util.time = SimpleNamespace(monotonic_ns=lambda: w.ns)
    device_helpers.clock = clock

    class FakeTimer:
        @staticmethod
        def singleShot(ms: int, fn: Any) -> None:
            w.pending.append(fn)

    class Proxy:
        def __getattr__(self, name: str) -> Any:
            return FakeTimer if name == "QTimer" else getattr(QtCore, name)

    ui_util.QtCore = Proxy()


def make_step(spec: list) -> Any:
    kind = spec[0]
    if kind == "joystick":
        _, g, t, i, v = spec
        return gmacro.JoystickAction(g, IT[t], i, dec(v, t))
    if kind == "key":
        return gmacro.KeyAction(
            keyboard.key_from_code(*spec[1]) if spec[1] else None, spec[2]
        )
    if kind == "logical-device":
        _, t, i, v = spec
        return gmacro.LogicalDeviceAction(IT[t], i, dec(v, t))
    if kind == "osc":
        _, uid, t, v = spec
        return gmacro.OscAction(uid, IT[t], dec(v, t))
    if kind == "mouse-button":
        return gmacro.MouseButtonAction(MouseButton.to_enum(spec[1]), spec[2])
    if kind == "mouse-motion":
        return gmacro.MouseMotionAction(spec[1], spec[2])
    if kind == "pause":
        return gmacro.PauseAction(spec[1])
    if kind == "vjoy":
        _, vid, t, i, v, mode = spec
        return gmacro.VJoyAction(vid, IT[t], i, dec(v, t), AxisMode.to_enum(mode))
    if kind == "raw":
        return RawMacroStep.unknown_type(ET.Element("macro-action", {"type": "weird"}))
    raise ValueError(kind)


def dec(v: Any, t: str) -> Any:
    if t == "hat":
        return HatDirection.to_enum(v)
    return v


FIELDS = {
    "joystick": ["device_guid", "input_type", "input_id", "value", "axis_mode"],
    "key": ["key", "is_pressed"],
    "logical-device": ["_uid", "_input_type", "_input_id", "value", "axis_mode"],
    "osc": ["uid", "input_type", "value"],
    "mouse-button": ["button", "is_pressed"],
    "mouse-motion": ["dx", "dy"],
    "pause": ["duration"],
    "vjoy": ["vjoy_id", "input_type", "input_id", "value", "axis_mode"],
    "unreadable": ["problem"],
}
PROPS = {
    "joystick": ["inputType", "label", "isPressed", "axisValue", "hatDirection"],
    "key": ["isPressed", "key"],
    "logical-device": [
        "logicalInputIdentifier",
        "inputType",
        "needsControl",
        "isPressed",
        "axisValue",
        "axisMode",
        "hatDirection",
    ],
    "osc": [
        "inputChoices",
        "inputUid",
        "inputType",
        "needsInput",
        "isMissing",
        "isPressed",
        "axisValue",
    ],
    "mouse-button": ["isPressed", "button"],
    "mouse-motion": ["dx", "dy"],
    "pause": ["duration"],
    "vjoy": [
        "inputType",
        "inputId",
        "vjoyId",
        "isPressed",
        "axisValue",
        "axisMode",
        "hatDirection",
    ],
    "unreadable": ["problem"],
}
MACRO_PROPS = [
    "repeatCount",
    "repeatDelay",
    "repeatMode",
    "isExclusive",
    "isPreemptive",
    "isRecording",
    "recordKeyboard",
    "recordMouse",
    "recordJoystickButton",
    "recordJoystickAxis",
    "recordJoystickHat",
    "recordTimings",
]


def read(obj: Any, name: str) -> str:
    try:
        return norm(getattr(obj, name))
    except Exception as e:  # noqa: BLE001
        return f"ERR:{type(e).__name__}:{e}"


def state(model: Any, data: Any) -> dict:
    lm = model._action_list_model
    steps = []
    for act, wr in zip(lm._actions, lm._wrappers, strict=True):
        tag = act.tag
        steps.append(
            {
                "tag": tag,
                "fields": {f: norm(getattr(act, f)) for f in FIELDS[tag]},
                "props": {p: read(wr, p) for p in PROPS[tag]},
            }
        )
    return {
        "macro": {p: read(model, p) for p in MACRO_PROPS},
        "data": {
            "repeat_mode": data.repeat_mode.name,
            "count": data.repeat_data.count,
            "delay": repr(data.repeat_data.delay),
            "is_exclusive": data.is_exclusive,
            "is_preemptive": data.is_preemptive,
        },
        "steps": steps,
        "rows": len(lm._actions),
    }


def pyval(x: Any) -> Any:
    """A script value as the Python model gets it."""
    if isinstance(x, dict) and "hat" in x:
        return x["hat"]
    return x


def make_event(spec: list) -> Event:
    kind = spec[0]
    syn = bool(spec[-1])
    if kind == "key":
        _, code, pressed, *_r = spec
        return Event(
            InputType.Keyboard, tuple(code), G1, "Default", None, pressed, synthetic=syn
        )
    if kind == "mouse":
        _, b, pressed, *_r = spec
        return Event(
            InputType.Mouse,
            MouseButton.to_enum(b),
            G1,
            "Default",
            None,
            pressed,
            synthetic=syn,
        )
    if kind == "button":
        _, g, i, pressed, *_r = spec
        return Event(
            InputType.JoystickButton,
            i,
            uuid.UUID(g),
            "Default",
            None,
            pressed,
            synthetic=syn,
        )
    if kind == "axis":
        _, g, i, v, *_r = spec
        return Event(
            InputType.JoystickAxis, i, uuid.UUID(g), "Default", v, None, synthetic=syn
        )
    if kind == "hat":
        _, g, i, v, *_r = spec
        return Event(
            InputType.JoystickHat,
            i,
            uuid.UUID(g),
            "Default",
            HatDirection.to_enum(v),
            None,
            synthetic=syn,
        )
    if kind == "virtual":
        _, g, i, pressed, *_r = spec
        return Event(
            InputType.VirtualButton,
            i,
            uuid.UUID(g),
            "Default",
            None,
            pressed,
            synthetic=syn,
        )
    raise ValueError(kind)


def run(variant: int) -> dict:
    rng = random.Random(f"macro-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    ui_util._holder_ids = itertools.count(1)

    controls_pool = [
        [],
        [
            (InputType.JoystickAxis, 2, 0.25),
            (InputType.JoystickButton, 1, True),
            (InputType.JoystickHat, 1, HatDirection.North),
        ],
        [(InputType.JoystickButton, 3, True), (InputType.JoystickAxis, 1, 0.5)],
        [
            (InputType.JoystickHat, 2, HatDirection.South),
            (InputType.JoystickAxis, 4, -0.5),
        ],
    ]
    osc_pool = [
        [],
        [
            SimpleNamespace(
                uid="osc-1", label="/fader/1", input_type=InputType.JoystickAxis
            ),
            SimpleNamespace(
                uid="osc-2", label="/push/1", input_type=InputType.JoystickButton
            ),
            SimpleNamespace(
                uid="osc-3", label="/hat/1", input_type=InputType.JoystickHat
            ),
        ],
        [
            SimpleNamespace(
                uid="osc-2", label="/push/1", input_type=InputType.JoystickButton
            ),
            SimpleNamespace(
                uid="osc-4", label="/fader/9", input_type=InputType.JoystickAxis
            ),
        ],
    ]
    claims = [
        None,
        (2, InputType.JoystickAxis, 3),
        (1, InputType.JoystickButton, 5),
        (3, InputType.JoystickHat, 1),
    ]
    events_cfg = [
        ["axis", "button", "hat"],
        ["key", "mouse", "button", "axis", "hat"],
        ["key", "mouse"],
        ["button", "virtual-button", "axis"],
    ]
    cfg = {
        "axis-minimum-change-amount": [0.05, 0.2][variant % 2],
        "axis-minimum-time-interval": [0.01, 0.5][(variant // 2) % 2],
        "record-event-types": events_cfg[variant % 4],
        "record-timings": bool(variant % 3 == 0),
    }
    w = World(
        rec,
        cfg,
        controls_pool[variant % 4],
        osc_pool[variant % 3],
        claims[(variant // 2) % 4],
    )
    install(w)

    guids = [str(G1), str(G2), str(dill.UUID_Invalid)]
    pool_steps: list[list] = [
        ["joystick", G1, "axis", 2, 0.5],
        ["joystick", G2, "button", 4, True],
        ["joystick", G1, "hat", 1, "north"],
        ["joystick", dill.UUID_Invalid, "button", 0, True],
        ["key", CODES[0], True],
        ["key", None, True],
        ["logical-device", "button", 1, True],
        ["logical-device", "axis", 2, 0.25],
        ["logical-device", "hat", 1, "center"],
        ["osc", "osc-1", "axis", 0.5],
        ["osc", "osc-2", "button", True],
        ["osc", None, "button", True],
        ["osc", "gone", "axis", -0.5],
        ["mouse-button", "Left", True],
        ["mouse-button", "Wheel Up", False],
        ["mouse-motion", 5, -3],
        ["pause", 0.25],
        ["vjoy", 1, "button", 2, True, "absolute"],
        ["vjoy", 2, "axis", 3, 0.5, "relative"],
        ["vjoy", 1, "hat", 1, "east", "absolute"],
        ["raw"],
    ]
    initial = [rng.choice(pool_steps) for _ in range(rng.choice([0, 3, 6]))]

    data = macro_mod.create(InputType.JoystickButton)
    data.actions = [make_step(s) for s in initial]
    parent = QtCore.QObject()
    binding = Binding()
    index = SequenceIndex(None, None, 0)
    model = macro_model.model(data, binding, index, index, parent)
    lm = model._action_list_model

    meta = model.metaObject()
    for i in range(QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            sig = bytes(m.name().data()).decode()
            getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    program_signal.showNotification.connect(
        lambda a, b: rec.append(f"backend:showNotification:{a}|{b}")
    )
    lm.rowsInserted.connect(
        lambda p, f, last: rec.append(f"backend:list.rowsInserted:{f}")
    )
    lm.rowsRemoved.connect(
        lambda p, f, last: rec.append(f"backend:list.rowsRemoved:{f}")
    )
    lm.rowsMoved.connect(
        lambda p, s, e, dp, d: rec.append(f"backend:list.rowsMoved:{s}>{d}")
    )
    lm.actionAdded.connect(lambda: rec.append("backend:list.actionAdded:"))

    wired: set[int] = set()

    def wire() -> None:
        for wr in lm._wrappers:
            if id(wr) in wired or not hasattr(wr, "changed"):
                continue
            wired.add(id(wr))
            wr.changed.connect(
                lambda wr=wr: rec.append(f"sig:step.changed[{lm._wrappers.index(wr)}]")
            )

    wire()
    initial_state = state(model, data)
    initial_config = {
        "events": list(cfg["record-event-types"]),
        "timings": cfg["record-timings"],
        "min_change": cfg["axis-minimum-change-amount"],
        "min_interval": cfg["axis-minimum-time-interval"],
    }
    world = {
        "controls": [[InputType.to_string(t), i, norm(v)] for t, i, v in w.controls],
        "osc": [
            [r.uid, r.label, InputType.to_string(r.input_type)] for r in w.osc_rows
        ],
        "claim": None
        if w.claim is None
        else [w.claim[0], InputType.to_string(w.claim[1]), w.claim[2]],
    }

    ops: list[list] = []
    results: list[dict] = []

    def check_scan(code: tuple) -> str:
        try:
            k = keyboard.key_from_code(*code)
            return norm(k)
        except Exception as e:  # noqa: BLE001
            return f"ERR:{getattr(e, 'value', e)}"

    key_table = {f"{c[0]},{c[1]}": None for c in CODES + [BAD_CODE]}

    def perform(op: list) -> Any:
        k = op[0]
        if k == "add":
            model.addAction(op[1])
        elif k == "remove":
            model.removeStep(op[1])
        elif k == "drop":
            model.dropCallback(op[1], op[2], op[3])
        elif k == "prop":
            setattr(model, op[1], op[2])
        elif k == "start":
            model.startRecording()
        elif k == "stop":
            model.stopRecording()
        elif k == "tick":
            w.ns += int(op[1])
        elif k == "set":
            wr = lm._wrappers[op[1]]
            setattr(wr, op[2], op[3])
        elif k == "set_ident":
            wr = lm._wrappers[op[1]]
            ident = InputIdentifier(
                dill.UUID_LogicalDevice, IT[op[2]], op[3], parent=wr
            )
            wr.logicalInputIdentifier = ident
        elif k == "update_joystick":
            lm._wrappers[op[1]].updateJoystick([make_event(e) for e in op[2]])
        elif k == "update_key":
            lm._wrappers[op[1]].updateKey([make_event(e) for e in op[2]])
        elif k == "update_button":
            lm._wrappers[op[1]].updateButton([make_event(e) for e in op[2]])
        elif k == "queue":
            ev = make_event(op[1])
            before = len(w.pending)
            model._recorder._queue_event_recording(ev)
            w.queued = len(w.pending) > before
            return {"queued": w.queued, "events": [ev]}
        elif k == "queue_osc":
            model._recorder._queue_osc_recording(op[1], op[2], op[3])
        elif k == "flush":
            # Each queued callback in order; an error ends that callback only.
            todo, w.pending = w.pending, []
            errs = []
            for fn in todo:
                try:
                    fn()
                except Exception as e:  # noqa: BLE001
                    errs.append(f"{type(e).__name__}: {e}")
            return {"errors": errs}
        else:
            raise ValueError(op)
        return None

    # the event objects the queue hands to the callbacks, in order
    forced: list[list] = [] if variant % 4 == 3 else [["start"]]
    for n in range(rng.choice([55, 70, 85])):
        rec.clear()
        lm_len = len(lm._actions)
        r = rng.random()
        op: list
        if forced:
            op = forced.pop(0)
        elif r < 0.10:
            op = [
                "add",
                rng.choice(
                    [
                        "joystick",
                        "key",
                        "logical-device",
                        "mouse-button",
                        "mouse-motion",
                        "osc",
                        "pause",
                        "vjoy",
                        "vjoy",
                        "bogus",
                    ]
                ),
            ]
        elif r < 0.15:
            op = ["remove", rng.choice([-1, 0, 1, 2, lm_len - 1, lm_len, 9])]
        elif r < 0.22:
            op = [
                "drop",
                rng.choice([-1, 0, 1, 2, lm_len, lm_len + 1]),
                rng.choice([-1, 0, 1, 2, lm_len - 1, lm_len]),
                rng.choice(["append", "append", "prepend", "bad"]),
            ]
        elif r < 0.32:
            name = rng.choice(
                [
                    "repeatCount",
                    "repeatDelay",
                    "repeatMode",
                    "isExclusive",
                    "isPreemptive",
                    "recordKeyboard",
                    "recordMouse",
                    "recordJoystickButton",
                    "recordJoystickAxis",
                    "recordJoystickHat",
                    "recordTimings",
                ]
            )
            val: Any
            if name == "repeatCount":
                val = rng.choice([1, 2, 5])
            elif name == "repeatDelay":
                val = rng.choice([0.0, 0.1, 0.5])
            elif name == "repeatMode":
                val = rng.choice(
                    ["single", "count", "toggle", "hold", "Count", "HOLD", "nope"]
                )
            else:
                val = rng.choice([True, False])
            op = ["prop", name, val]
        elif r < 0.62 and lm_len:
            i = rng.randrange(lm_len)
            tag = lm._actions[i].tag
            op = step_op(rng, i, tag, w)
        elif r < 0.70:
            op = [rng.choice(["start", "start", "stop"])]
        elif r < 0.75:
            op = [
                "tick",
                rng.choice([1_000_000, 20_000_000, 600_000_000, 5_000_000_000]),
            ]
        elif r < 0.92:
            op = ["queue", rand_event(rng, guids)]
            if rng.random() < 0.7:
                forced.append(["flush"])
        elif r < 0.96:
            op = [
                "queue_osc",
                rng.choice(["osc-1", "osc-2", "osc-3", "gone"]),
                rng.choice(["axis", "axis", "button"]),
                rng.choice([0.0, 0.5, -0.9, 1.0, 1, 0, True]),
            ]
            forced.append(["flush"])
        else:
            op = ["flush"]
        ops.append(op)
        extra: Any = None
        err = None
        try:
            extra = perform(op)
        except Exception as e:  # noqa: BLE001
            err = f"{type(e).__name__}: {e}"
        if op[0] in ("queue", "queue_osc"):
            # flush straight away most of the time (the zero-delay timer)
            pass
        wire()
        results.append(
            {
                "effects": list(rec),
                "error": err,
                "queued": None if not isinstance(extra, dict) else extra.get("queued"),
                "flush_errors": None
                if not isinstance(extra, dict)
                else extra.get("errors"),
                "state": state(model, data),
            }
        )
    for code in CODES + [BAD_CODE]:
        key_table[f"{code[0]},{code[1]}"] = check_scan(code)
    return {
        "name": f"macro-{variant}",
        "initial": initial,
        "config": initial_config,
        "world": world,
        "state0": initial_state,
        "ops": ops,
        "results": results,
        "keys": key_table,
    }


def rand_event(rng: random.Random, guids: list[str]) -> list:
    syn = rng.random() < 0.08
    g = rng.choice(
        guids
        + guids
        + [str(dill.UUID_LogicalDevice), str(dill.UUID_Virtual), str(OSC_UUID)]
    )
    kind = rng.choice(
        ["key", "mouse", "button", "button", "axis", "axis", "axis", "hat", "virtual"]
    )
    if kind == "key":
        return [
            "key",
            list(rng.choice(CODES + [BAD_CODE])),
            rng.choice([True, False]),
            syn,
        ]
    if kind == "mouse":
        return [
            "mouse",
            rng.choice(["Left", "Right", "Wheel Up", "Wheel Down", "Back"]),
            rng.choice([True, False]),
            syn,
        ]
    if kind == "button":
        return ["button", g, rng.choice([1, 2, 7]), rng.choice([True, False]), syn]
    if kind == "axis":
        return [
            "axis",
            g,
            rng.choice([1, 2]),
            rng.choice([-1.0, -0.5, 0.0, 0.02, 0.1, 0.5, 0.52, 1.0]),
            syn,
        ]
    if kind == "hat":
        return [
            "hat",
            g,
            rng.choice([1, 2]),
            rng.choice(["north", "south-east", "center"]),
            syn,
        ]
    return ["virtual", g, 3, True, syn]


def step_op(rng: random.Random, i: int, tag: str, w: World) -> list:
    hat_names = ["center", "north", "north-east", "west", "bogus", "NORTH"]
    types = ["axis", "button", "hat", "key", "mouse", "bogus", "Axis"]
    modes = ["absolute", "relative", "bogus", "Relative"]
    if tag == "joystick":
        c = rng.choice(
            ["isPressed", "axisValue", "hatDirection", "update", "update", "empty"]
        )
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        if c == "axisValue":
            return ["set", i, "axisValue", rng.choice([0.0, 0.5, -1.0, 1.0])]
        if c == "hatDirection":
            return ["set", i, "hatDirection", rng.choice(hat_names)]
        if c == "empty":
            return ["update_joystick", i, []]
        ev = rng.choice(
            [
                ["button", str(G2), 3, True, False],
                ["axis", str(G1), 2, 0.3, False],
                ["hat", str(G2), 1, "west", False],
            ]
        )
        return (
            ["update_joystick", i, [ev]]
            if rng.random() < 0.8
            else ["update_joystick", i, [ev, rand_event(rng, [str(G1)])]]
        )
    if tag == "key":
        c = rng.choice(["isPressed", "update", "update", "empty"])
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        if c == "empty":
            return ["update_key", i, []]
        evs = [
            ["key", list(rng.choice(CODES + [BAD_CODE])), True, False]
            for _ in range(rng.choice([1, 2]))
        ]
        return ["update_key", i, evs]
    if tag == "logical-device":
        c = rng.choice(
            ["isPressed", "axisValue", "axisMode", "hatDirection", "ident", "ident"]
        )
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        if c == "axisValue":
            return ["set", i, "axisValue", rng.choice([0.0, 0.5, -1.0])]
        if c == "axisMode":
            return ["set", i, "axisMode", rng.choice(modes)]
        if c == "hatDirection":
            return ["set", i, "hatDirection", rng.choice(hat_names)]
        t = rng.choice(["axis", "button", "hat"])
        return ["set_ident", i, t, rng.choice([1, 2, 3, 4, 9])]
    if tag == "osc":
        c = rng.choice(["inputUid", "inputUid", "isPressed", "axisValue"])
        if c == "inputUid":
            return [
                "set",
                i,
                "inputUid",
                rng.choice(["osc-1", "osc-2", "osc-3", "osc-4", "gone", ""]),
            ]
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        return ["set", i, "axisValue", rng.choice([0.0, 0.5, -1.0])]
    if tag == "mouse-button":
        c = rng.choice(["isPressed", "update", "empty"])
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        if c == "empty":
            return ["update_button", i, []]
        return [
            "update_button",
            i,
            [
                [
                    "mouse",
                    rng.choice(["Left", "Right", "Wheel Down", "Back"]),
                    True,
                    False,
                ]
            ],
        ]
    if tag == "mouse-motion":
        return ["set", i, rng.choice(["dx", "dy"]), rng.choice([0, 3, -7])]
    if tag == "pause":
        return ["set", i, "duration", rng.choice([0.0, 0.25, 1.5])]
    if tag == "vjoy":
        c = rng.choice(
            [
                "inputType",
                "inputType",
                "inputId",
                "vjoyId",
                "isPressed",
                "axisValue",
                "axisMode",
                "hatDirection",
            ]
        )
        if c == "inputType":
            return ["set", i, "inputType", rng.choice(types)]
        if c == "inputId":
            return ["set", i, "inputId", rng.choice([1, 2, 5])]
        if c == "vjoyId":
            return ["set", i, "vjoyId", rng.choice([1, 2, 3])]
        if c == "isPressed":
            return ["set", i, "isPressed", rng.choice([True, False])]
        if c == "axisValue":
            return ["set", i, "axisValue", rng.choice([0.0, 0.5, -1.0])]
        if c == "axisMode":
            return ["set", i, "axisMode", rng.choice(modes)]
        return ["set", i, "hatDirection", rng.choice(hat_names)]
    return ["set", i, "problem", "x"]


def main() -> None:
    # Here, not at import: the parity test imports this module, and a plain
    # QCoreApplication made at its collection became the whole test run's app
    # (QML charts then crashed, and the process at its exit).
    _app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
    out = [run(v) for v in range(12)]
    path = Path(__file__).with_name("macro_golden.json")
    path.write_text(json.dumps(out, indent=0, default=str))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
