# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes simple_golden.json: scripted runs of the real Python models in action_plugins/
whose editor is a table of properties (see simple.rs), over a real action data object and a
fake binding.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_simple.py

Values are typed as {"f": "<repr>"}, {"i": n}, {"s": text}, {"b": bool}, {"l": [text]},
{"ll": [[text]]}. After every step the file records the effects in order (signals, program
notices, note_edit, backend calls, log records), the exception (class and text), the return
value, every property's repr and every data field's repr.
"""

from __future__ import annotations

import enum
import hashlib
import importlib
import importlib.util
import json
import logging
import math
import random
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import edits, shared_state  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

# model -> (input type, [(qml property, kind)], [(field, kind)], [(slot, [arg kinds])])
# kind: f float, i int, s str, l list of str, ll list of lists of ids, e enum (field only: its name)
MODELS: dict[str, dict[str, Any]] = {
    "axis_delta": dict(
        it=InputType.JoystickAxis,
        props=[("changeThreshold", "f")],
        fields=[("change_threshold", "f")],
    ),
    "smart_toggle": dict(
        it=InputType.JoystickButton,
        props=[("delay", "f")],
        fields=[("delay", "f")],
    ),
    "load_profile": dict(
        it=InputType.JoystickButton,
        props=[("profile_filename", "s")],
        fields=[("profile_filename", "s")],
    ),
    "description": dict(
        it=InputType.JoystickButton,
        props=[("description", "s")],
        fields=[("description", "s")],
    ),
    "pause_resume": dict(
        it=InputType.JoystickButton,
        props=[("operation", "s")],
        fields=[("operation", "e")],
    ),
    "split_axis": dict(
        it=InputType.JoystickAxis,
        props=[("splitValue", "f")],
        fields=[("split_value", "f")],
    ),
    "double_tap": dict(
        it=InputType.JoystickButton,
        props=[("threshold", "f"), ("activateOn", "s")],
        fields=[("threshold", "f"), ("activate_on", "s")],
    ),
    "tempo": dict(
        it=InputType.JoystickButton,
        props=[("threshold", "f"), ("activateOn", "s")],
        fields=[("threshold", "f"), ("activate_on", "s")],
    ),
    "play_sound": dict(
        it=InputType.JoystickButton,
        props=[("soundFilename", "s"), ("soundVolume", "i")],
        fields=[("sound_filename", "s"), ("sound_volume", "i")],
    ),
    "run_command": dict(
        it=InputType.JoystickButton,
        props=[("executable", "s"), ("arguments", "s")],
        fields=[("executable", "s"), ("arguments", "s")],
    ),
    "text_to_speech": dict(
        it=InputType.JoystickButton,
        props=[
            ("text", "s"),
            ("queueMode", "s"),
            ("playbackRate", "f"),
            ("playbackVolume", "f"),
            ("playbackPitch", "f"),
        ],
        fields=[
            ("text", "s"),
            ("queue_mode", "s"),
            ("playback_rate", "f"),
            ("playback_volume", "f"),
            ("playback_pitch", "f"),
        ],
    ),
    "map_to_mouse": dict(
        it=InputType.JoystickButton,
        readonly=[("button", "s")],
        calls=[("updateInputs", ["mb"])],
        props=[
            ("mode", "s"),
            ("direction", "i"),
            ("minSpeed", "i"),
            ("maxSpeed", "i"),
            ("timeToMaxSpeed", "f"),
        ],
        fields=[
            ("mode", "e"),
            ("button", "e"),
            ("direction", "i"),
            ("min_speed", "i"),
            ("max_speed", "i"),
            ("time_to_max_speed", "f"),
        ],
    ),
    "axis_sensitivity": dict(
        it=InputType.JoystickAxis,
        props=[
            ("shape", "s"),
            ("gentleEnd", "s"),
            ("curvature", "i"),
            ("outputRange", "i"),
        ],
        fields=[
            ("shape", "s"),
            ("gentle_end", "s"),
            ("curvature", "i"),
            ("output_range", "i"),
        ],
    ),
    "dual_axis_deadzone": dict(
        it=InputType.JoystickAxis,
        props=[("innerDeadzone", "f"), ("label", "s"), ("outerDeadzone", "f")],
        fields=[("inner_deadzone", "f"), ("label", "s"), ("outer_deadzone", "f")],
    ),
    "change_mode": dict(
        it=InputType.JoystickButton,
        props=[("changeType", "s"), ("targetModes", "l")],
        fields=[("change_type", "e"), ("target_modes", "l")],
        calls=[
            ("addTargetMode", []),
            ("deleteTargetMode", ["i"]),
            ("setTargetMode", ["s", "i"]),
        ],
    ),
    "chain": dict(
        it=InputType.JoystickButton,
        props=[("timeout", "f")],
        readonly=[("chainCount", "i")],
        fields=[("timeout", "f"), ("chain_sequences", "ll")],
        calls=[("addSequence", []), ("removeSequence", ["i"])],
    ),
    "hat_buttons": dict(
        it=InputType.JoystickHat,
        props=[],
        readonly=[("buttonCount", "i")],
        fields=[("button_count", "i")],
        calls=[("buttonName", ["i"])],
    ),
    "map_to_vjoy": dict(
        it=InputType.JoystickAxis,
        props=[
            ("vjoyDeviceId", "i"),
            ("vjoyInputId", "i"),
            ("vjoyInputType", "s"),
            ("axisMode", "s"),
            ("axisScaling", "f"),
            ("buttonInverted", "b"),
        ],
        fields=[
            ("vjoy_device_id", "i"),
            ("vjoy_input_id", "i"),
            ("vjoy_input_type", "it"),
            ("axis_mode", "am"),
            ("axis_scaling", "f"),
            ("button_inverted", "b"),
        ],
    ),
    "map_to_xbox": dict(
        it=InputType.JoystickButton,
        props=[("xboxDeviceId", "i"), ("buttonInverted", "b"), ("triggerRange", "s")],
        fields=[
            ("xbox_device_id", "i"),
            ("button_inverted", "b"),
            ("trigger_range", "s"),
        ],
    ),
    "merge_axis": dict(
        it=InputType.JoystickAxis,
        props=[("label", "s"), ("operation", "s")],
        fields=[("label", "s"), ("operation", "mo")],
    ),
    "map_to_logical_device": dict(
        it=InputType.JoystickAxis,
        props=[("axisMode", "s"), ("axisScaling", "f"), ("buttonInverted", "b")],
        readonly=[("logicalInputType", "s")],
        fields=[
            ("logical_input_type", "it"),
            ("logical_input_id", "i"),
            ("axis_mode", "am"),
            ("axis_scaling", "f"),
            ("button_inverted", "b"),
        ],
        calls=[("setLogicalInputIdentifier", ["t", "n"])],
    ),
    "root": dict(it=InputType.JoystickButton, props=[], fields=[]),
}

POOLS: dict[str, list[Any]] = {
    "f": [0.0, 0.5, -1.0, 0.25, 0.3, 1e-9, 2.0, 0.995, 0.005, math.nan, 1.0],
    "i": [0, 1, 2, -1, 3, 7, 50, 100, 150, 8, 4, -150],
    "s": [
        "",
        "a",
        "b c",
        "Pause",
        "Resume",
        "Toggle",
        "Switch",
        "Cycle",
        "Bogus",
        "exclusive",
        "combined",
        "press",
        "release",
        "center",
        "one-end",
        "start",
        "end",
        "Button",
        "Motion",
        "Default",
        "Combat",
    ],
    "l": [[], ["Default"], ["A", "B"], ["Default", "Combat", "Extra"]],
    "b": [True, False],
    "t": ["axis", "button", "hat"],
    "mb": [[], ["Left"], ["WheelUp", "Right"], ["Back"], ["WheelDown"]],
    "n": [1, 2, 3],
}


def typed(value: Any) -> dict:
    if isinstance(value, bool):
        return {"b": value}
    if isinstance(value, float):
        return {"f": repr(value)}
    if isinstance(value, int):
        return {"i": value}
    if isinstance(value, str):
        return {"s": value}
    if value and isinstance(value[0], list):
        return {"ll": value}
    return {"l": list(value)}


def view(value: Any, kind: str = "") -> Any:
    """A field's value as the golden shows it (enums by name; actions by id)."""
    if kind == "it":
        return InputType.to_string(value)
    if kind == "mo":
        from action_plugins.merge_axis import MergeOperation

        return MergeOperation.to_string(value)
    if kind == "am":
        from gremlin.types import AxisMode

        return AxisMode.to_string(value)
    if isinstance(value, enum.Enum):
        # A string enum (Text to Speech's queue mode) by value; the others by name.
        return value.value if isinstance(value, str) else value.name
    if isinstance(value, list) and value and isinstance(value[0], list):
        return [[getattr(a, "id", a) for a in seq] for seq in value]
    return value


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class FakeAction:
    def __init__(self, ident: str) -> None:
        self.id = ident

    def __str__(self) -> str:
        return self.id


class Library:
    def __init__(self, rec: list[str]) -> None:
        self.rec = rec

    def release(self, removed: list, *a: Any) -> None:
        self.rec.append("backend:library.release:" + ",".join(str(x) for x in removed))


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()

    def __init__(self, rec: list[str], it: InputType) -> None:
        super().__init__()
        self.rec = rec
        self.behavior_type = it
        self.input_item_binding = SimpleNamespace(input_item=None, library=Library(rec))
        self._parent = SimpleNamespace(enumeration_index=7)

    def parent(self) -> Any:
        return self._parent

    def sync_data(self) -> None:
        self.rec.append("backend:binding.sync_data:")

    def get_action_model_by_sidx(self, _i: int) -> Any:
        return SimpleNamespace(actionBehavior="button")


def make_value(rng: random.Random, kind: str) -> Any:
    return rng.choice(POOLS[kind])


def _model_module(name: str) -> Any:  # noqa: ANN401
    """The Python model: its frozen copy once the editor moved to Rust
    (testdata/frozen_models/<name>.py), else the action's model.py."""
    frozen = Path(__file__).with_name("frozen_models") / f"{name}.py"
    if not frozen.exists():
        return importlib.import_module(f"action_plugins.{name}.model")
    module_name = f"frozen_model_{name}"
    if module_name in sys.modules:
        return sys.modules[module_name]
    spec = importlib.util.spec_from_file_location(module_name, frozen)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[module_name] = module
    spec.loader.exec_module(module)
    return module


def run_scenario(name: str, spec: dict, seed: int, variant: int) -> dict:
    rng = random.Random(f"{name}-{seed}-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    mod = importlib.import_module(f"action_plugins.{name}")
    model_mod = _model_module(name)
    # No real vJoy: a profile on a PC without vJoy starts at vJoy 1, input 1.
    from gremlin import device_initialization

    device_initialization.output_vjoy_devices = lambda: []
    data = mod.create(spec["it"])
    shared_state.current_profile = SimpleNamespace(
        modes=SimpleNamespace(first_mode="Default")
    )
    edits.note_edit = lambda: rec.append("edit_noted")
    if hasattr(model_mod, "note_edit"):
        model_mod.note_edit = lambda: rec.append("note_edit")
    # Start values: a variant gets other numbers than the defaults.
    if variant:
        for field, kind in spec["fields"]:
            if kind in ("f", "i", "s", "b") and rng.random() < 0.6:
                setattr(data, field, make_value(rng, kind))
        if name == "chain":
            data.chain_sequences = [
                [FakeAction(f"a{i}{j}") for j in range(i)] for i in range(3)
            ]
        if name == "change_mode":
            data.target_modes = ["Default"]
        if name == "hat_buttons":
            data.button_count = rng.choice([4, 8])
    parent = QtCore.QObject()
    binding = Binding(rec, spec["it"])
    index = SequenceIndex(None, None, 0)
    model = model_mod.model(data, binding, index, index, parent)
    meta = model.metaObject()
    for i in range(QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()):
        m = meta.method(i)
        if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
            sig = bytes(m.name().data()).decode()
            getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))
    if hasattr(model, "_picker"):
        model._picker.changed.connect(lambda: rec.append("sig:picker.changed"))
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    program_signal.inputItemChanged.connect(
        lambda i: rec.append(f"program:inputItemChanged:{i}")
    )

    def state() -> dict:
        props = {}
        for qml, _kind in spec["props"] + spec.get("readonly", []):
            shown = view(getattr(model, qml))
            if _kind == "g":
                shown = hashlib.sha256(
                    ";".join(repr(v) for v in shown).encode()
                ).hexdigest()
            props[qml] = repr(shown)
        fields = {f: repr(view(getattr(data, f), k)) for f, k in spec["fields"]}
        return {"props": props, "fields": fields}

    initial = {f: typed(view(getattr(data, f), k)) for f, k in spec["fields"]}
    state0 = state()
    steps = []
    ops = [("set", q, k) for q, k in spec["props"]] + [
        ("call", s, ks) for s, ks in spec.get("calls", [])
    ]
    results = []
    for _ in range(40 if ops else 2):
        if not ops:
            break
        op = rng.choice(ops)
        rec.clear()
        err = None
        ret: Any = None
        if op[0] == "set":
            value = make_value(rng, op[2])
            steps.append(["set", op[1], typed(value)])
            try:
                setattr(model, op[1], value)
            except Exception as e:  # noqa: BLE001
                err = f"{type(e).__name__}: {e}"
        else:
            args = [
                make_value(rng, k)
                if k != "i"
                else rng.choice([-9, -2, -1, 0, 1, 2, 3, 5, 8])
                for k in op[2]
            ]
            steps.append(["call", op[1], [typed(a) for a in args]])
            try:
                if op[1] == "updateInputs":
                    from gremlin.types import MouseButton

                    model.updateInputs(
                        [SimpleNamespace(identifier=MouseButton[n]) for n in args[0]]
                    )
                elif op[1] == "setLogicalInputIdentifier":
                    import dill
                    from test.unit.frozen_input_identifier import InputIdentifier

                    model.logicalInputIdentifier = InputIdentifier(
                        dill.UUID_LogicalDevice, InputType.to_enum(args[0]), args[1]
                    )
                else:
                    ret = getattr(model, op[1])(*args)
            except Exception as e:  # noqa: BLE001
                err = f"{type(e).__name__}: {e}"
        results.append(
            {
                "effects": list(rec),
                "error": err,
                "ret": None if ret is None else typed(ret),
                "state": state(),
            }
        )
    return {
        "model": name,
        "name": f"{name}-{seed}-{variant}",
        "initial": initial,
        "first_mode": "Default",
        "enumeration_index": 7,
        "state0": state0,
        "steps": steps,
        "results": results,
    }


def main() -> None:
    out = []
    for name, spec in MODELS.items():
        for variant in range(3):
            out.append(run_scenario(name, spec, 24, variant))
    path = Path(__file__).with_name("simple_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
