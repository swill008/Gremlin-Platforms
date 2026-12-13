# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes condition_golden.json: scripted runs of the real Python ConditionModel and its
condition and comparator editors (action_plugins/condition/model.py) over a real
ConditionAction data object, fake devices (stick list, device mappings, OSC rows, Logical
Device controls, vJoy outputs, key names) and a fake binding.

Run with the Poetry venv Python and a temporary USERPROFILE:
    USERPROFILE=<temp dir> python gen_condition.py
"""

from __future__ import annotations

import importlib.util
import json
import logging
import random
import sys
import uuid
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import action_plugins.condition as cond_mod  # noqa: E402
import action_plugins.condition.condition as ca  # noqa: E402
import action_plugins.map_to_logical_device as ld_mod  # noqa: E402
import gremlin.osc_persist as osc_persist  # noqa: E402
from action_plugins.condition.comparator import (  # noqa: E402
    DirectionComparator,
    PressedComparator,
    RangeComparator,
)
from gremlin import common, device_aliases, edits, error, keyboard  # noqa: E402
from gremlin.modules import ids  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import Event, HatDirection, InputType, LogicalOperator  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402
from test.unit.frozen_input_identifier import InputIdentifier  # noqa: E402

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def _frozen_model(name: str) -> Any:  # noqa: ANN401
    """The Python editor the Rust one replaced (testdata/frozen_models/<name>.py)."""
    module_name = f"frozen_model_{name}"
    if module_name in sys.modules:
        return sys.modules[module_name]
    path = Path(__file__).with_name("frozen_models") / f"{name}.py"
    spec = importlib.util.spec_from_file_location(module_name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    sys.modules[module_name] = module
    spec.loader.exec_module(module)
    return module


cm = _frozen_model("condition")

IT = {
    "axis": InputType.JoystickAxis,
    "button": InputType.JoystickButton,
    "hat": InputType.JoystickHat,
    "key": InputType.Keyboard,
    "mouse": InputType.Mouse,
}
GUIDS = [
    "11111111-1111-1111-1111-111111111111",
    "22222222-2222-2222-2222-222222222222",
    "33333333-3333-3333-3333-333333333333",
]
OSC = str(ids.OSC)
SCANS = [(30, False), (48, False), (75, True), (28, False)]
HATS = [d.name for d in HatDirection if d.name != "Center"]
LD_GUID = str(ids.LOGICAL_DEVICE)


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
        self.input_item_binding = SimpleNamespace(input_item=None, library=None)


def make_env(rng: random.Random, variant: int) -> dict:
    ld = [
        {"t": "axis", "id": 1, "uid": "ld-a1", "label": "LD Axis 1"},
        {"t": "button", "id": 1, "uid": "ld-b1", "label": "LD Button 1"},
        {"t": "hat", "id": 1, "uid": "ld-h1", "label": "LD Hat 1"},
    ]
    if variant % 4 == 3:
        ld = []
    osc = [
        {"uid": "o-btn", "label": "/fire", "t": "button", "id": 1},
        {"uid": "o-axs", "label": "/Throttle", "t": "axis", "id": 2},
        {"uid": "o-hat", "label": "/pov", "t": "hat", "id": 1},
        {"uid": "o-b2", "label": "/alpha", "t": "button", "id": 2},
    ]
    claimed = [[1, "button", 1], [2, "axis", 3], None, [3, "hat", 1]][variant % 4]
    ui = {}
    for t in ("axis", "button", "hat", "key", "mouse"):
        for i in range(0, 7):
            try:
                ui[f"{t}|{i}"] = common.input_to_ui_string(IT[t], i)
            except Exception:  # noqa: BLE001
                pass
    keys = {}
    for scan, ext in SCANS:
        keys[f"{scan},{ext}"] = keyboard.key_from_code(scan, ext).name
    return {
        "ld": ld,
        "ld_guid": LD_GUID,
        "osc": osc,
        "osc_guid": OSC,
        "claimed": claimed,
        "vjoy_names": {"1": "Pilot", "3": "Rudder"} if variant % 2 else {"2": "Two"},
        "connected": [GUIDS[0]] if variant % 3 else [GUIDS[0], GUIDS[1]],
        "mappings": [GUIDS[0], OSC] if variant % 2 == 0 else [GUIDS[1]],
        "shown": {GUIDS[0]: "Stick One", GUIDS[1]: "Stick Two"},
        "ui": ui,
        "keys": keys,
    }


def install_fakes(env: dict, rec: list[str]) -> None:
    class FakeJoystick:
        def __getitem__(self, guid: uuid.UUID) -> object:
            if guid == ids.OSC or str(guid) in env["connected"]:
                return object()
            raise error.GremlinError(f"No device with guid '{guid}' exists")

    class Mapping:
        def __init__(self, guid: str) -> None:
            self.guid = guid

        def input_name(self, key: tuple) -> str:
            return f"{self.guid[:4]}~{InputType.to_string(key[0])}{key[1]}"

    ca.Joystick = FakeJoystick
    ca.DeviceDatabase = lambda: SimpleNamespace(
        get_mapping_by_uuid=lambda g: (
            Mapping(str(g)) if str(g) in env["mappings"] else None
        )
    )
    device_aliases.shown_name = lambda g: env["shown"].get(str(g), "")

    class Control:
        def __init__(self, row: dict) -> None:
            self.type = IT[row["t"]]
            self.id = row["id"]
            self.label = row["label"]

    class FakeLogical:
        device_guid = uuid.UUID(LD_GUID)

        def inputs_of_type(self) -> list[Control]:
            return [Control(r) for r in env["ld"]]

        def __getitem__(self, ident: Any) -> Control:
            for r in env["ld"]:
                if IT[r["t"]] == ident.type and r["id"] == ident.id:
                    return Control(r)
            raise KeyError(ident)

    ca.LogicalDevice = FakeLogical
    cm.LogicalDevice = FakeLogical

    def resolve_ld(uid: str | None, it: Any, i: int | None) -> tuple:
        if uid:
            for r in env["ld"]:
                if r["uid"] == uid:
                    return SimpleNamespace(type=IT[r["t"]], id=r["id"]), uid
            return None, uid
        if it is None or i is None:
            return None, None
        for r in env["ld"]:
            if IT[r["t"]] == it and r["id"] == int(i):
                return SimpleNamespace(type=it, id=int(i)), r["uid"]
        return None, None

    ld_mod.resolve_logical_reference = resolve_ld

    class Row:
        def __init__(self, r: dict) -> None:
            self.uid = r["uid"]
            self.label = r["label"]
            self.input_type = IT[r["t"]]
            self.identifier = (IT[r["t"]], r["id"])

    class Rows:
        def rows(self) -> list[Row]:
            return [Row(r) for r in env["osc"]]

        def identifier_of_uid(self, uid: str) -> tuple | None:
            for r in env["osc"]:
                if r["uid"] == uid:
                    return (IT[r["t"]], r["id"])
            return None

        def by_uid(self, uid: str) -> Row | None:
            for r in env["osc"]:
                if r["uid"] == uid:
                    return Row(r)
            return None

        def by_number(self, it: Any, i: int) -> Row | None:
            for r in env["osc"]:
                if IT[r["t"]] == it and r["id"] == i:
                    return Row(r)
            return None

    osc_persist.osc_rows = Rows

    def claimed() -> Any:
        c = env["claimed"]
        return None if c is None else (c[0], IT[c[1]], c[2])

    cm.output = SimpleNamespace(first_claimed_output=lambda kinds: claimed())
    ca.output = SimpleNamespace(
        vjoy_module_name=lambda i: env["vjoy_names"].get(str(i)),
        vjoy_value=lambda *a: 0,
    )
    program_signal.showNotification.connect(
        lambda a, b: rec.append(f"program:showNotification:{a}:{b}")
    )
    edits.note_edit = lambda: rec.append("edit_noted")
    cm.note_edit = lambda: rec.append("note_edit")
    ca.note_edit = lambda: rec.append("note_edit")


def comparator_json(c: Any) -> Any:
    if c is None:
        return None
    if isinstance(c, RangeComparator):
        return {"type": "range", "lower": repr(c.lower), "upper": repr(c.upper)}
    if isinstance(c, PressedComparator):
        return {"type": "pressed", "is_pressed": c.is_pressed, "test": c.test}
    return {"type": "direction", "directions": [d.name for d in c.directions]}


def state_json(s: Any) -> dict:
    if isinstance(s, ca.VJoyCondition.State):
        return {
            "k": "vjoy",
            "id": s.vjoy_id,
            "t": InputType.to_string(s.input_type),
            "input": s.input_id,
        }
    if isinstance(s, ca.KeyboardCondition.State):
        return {"k": "key", "scan": s.key.scan_code, "ext": s.key.is_extended}
    if isinstance(s, ca.JoystickCondition.State):
        return {
            "k": "joy",
            "guid": str(s.device_uuid),
            "t": InputType.to_string(s.input_type),
            "input": s.input_id,
            "osc_uid": s.osc_uid,
            "joystick": s.joystick is not None,
            "lookup": s.device_lookup is not None,
        }
    if isinstance(s, ca.LogicalDeviceCondition.State):
        return {
            "k": "logical",
            "t": InputType.to_string(s.input_type),
            "input": s.input_id,
            "uid": s.uid,
            "present": s.input is not None,
        }
    return {"k": "current"}


def cond_json(c: Any) -> dict:
    return {
        "kind": ca_kind(c),
        "comparator": comparator_json(c.comparator),
        "states": [state_json(s) for s in c._states],
    }


def build_initial(rng: random.Random, variant: int, env: dict) -> list[Any]:
    out: list[Any] = []
    for _ in range(rng.choice([0, 1, 2, 3])):
        kind = rng.choice([1, 2, 3, 4, 5])
        if kind == 1:
            c = ca.JoystickCondition()
            if rng.random() < 0.8:
                t = rng.choice(["axis", "button", "hat"])
                c._create_comparator(IT[t])
                c._states = [
                    ca.JoystickCondition.State(
                        uuid.UUID(rng.choice(GUIDS + [OSC])),
                        IT[t],
                        rng.choice([1, 2, 3]),
                    )
                ]
        elif kind == 2:
            c = ca.KeyboardCondition()
            if rng.random() < 0.8:
                c._create_comparator(InputType.Keyboard)
                c._states = [ca.KeyboardCondition.State(*rng.choice(SCANS))]
        elif kind == 3:
            c = ca.CurrentInputCondition()
            c._create_comparator(rng.choice([IT["axis"], IT["button"], IT["hat"]]))
        elif kind == 4:
            c = ca.VJoyCondition()
            c.start_on(
                rng.choice([1, 2, 3]),
                rng.choice([IT["axis"], IT["button"], IT["hat"]]),
                rng.choice([1, 2]),
            )
        else:
            c = ca.LogicalDeviceCondition()
        if isinstance(c.comparator, RangeComparator) and rng.random() < 0.5:
            c.comparator.lower, c.comparator.upper = -0.5, 0.75
        if isinstance(c.comparator, PressedComparator) and rng.random() < 0.5:
            c.comparator.is_pressed = False
            c.comparator.test = "switched"
        out.append(c)
    return out


def run(variant: int, seed: int) -> dict:
    rng = random.Random(f"cond-{seed}-{variant}")
    rec: list[str] = []
    logger = logging.getLogger("system")
    logger.setLevel(logging.DEBUG)
    logger.propagate = False
    logger.handlers = [_Recorder(rec)]
    env = make_env(rng, variant)
    install_fakes(env, rec)
    behavior = rng.choice(["axis", "button", "hat", "key", "mouse"])
    data = cond_mod.create(IT[behavior])
    if rng.random() < 0.5:
        data.logical_operator = LogicalOperator.Any
    data.conditions = build_initial(rng, variant, env)
    parent = QtCore.QObject()
    binding = Binding()
    index = SequenceIndex(None, None, 0)
    model = cm.model(data, binding, index, index, parent)
    program_signal.actionsChanged.connect(
        lambda *a: rec.append("program:actionsChanged")
    )
    for sig in ("conditionsChanged", "logicalOperatorChanged"):
        getattr(model, sig).connect(lambda *a, n=sig: rec.append(f"sig:{n}"))

    connected: set[int] = set()

    def idx_of(cmodel: Any) -> str:
        for i, c in enumerate(data.conditions):
            if c is cmodel.condition:
                return str(i)
        return "stale"

    def hook(obj: Any, owner: Any, prefix: str) -> None:
        if id(obj) in connected:
            return
        connected.add(id(obj))
        meta = obj.metaObject()
        for i in range(
            QtCore.QObject.staticMetaObject.methodCount(), meta.methodCount()
        ):
            m = meta.method(i)
            if m.methodType() == QtCore.QMetaMethod.MethodType.Signal:
                sig = bytes(m.name().data()).decode()
                getattr(obj, sig).connect(
                    lambda *a, n=sig: rec.append(f"sig:{prefix}{n}[{idx_of(owner)}]")
                )

    def cond_state(m: Any) -> dict:
        d: dict[str, Any] = {
            "type": m.conditionType,
            "canSwitch": m.canSwitch,
            "isValid": m.isValid,
        }
        try:
            d["states"] = list(m.states)
        except Exception as e:  # noqa: BLE001
            d["states"] = f"!{type(e).__name__}: {e}"
        cmp = m.comparator
        d["comparator"] = comparator_json(m._condition.comparator)
        if cmp is not None:
            hook(cmp, m, "comparator.")
            d["typeName"] = cmp.typeName
            if hasattr(cmp, "model"):
                hook(cmp.model, m, "comparator.hat.")
                d["hats"] = {n: bool(getattr(cmp.model, f"hat{n}")) for n in HATS}
        if isinstance(m, cm.VJoyConditionModel):
            d["vjoy"] = [m.vjoyDeviceId, m.vjoyInputId, m.vjoyInputType]
        if isinstance(m, cm.LogicalDeviceConditionModel):
            try:
                ident = m.logicalInputIdentifier
                d["logical"] = [
                    InputType.to_string(ident.input_type),
                    ident.input_id,
                    str(ident.device_guid),
                ]
            except Exception as e:  # noqa: BLE001
                d["logical"] = f"!{type(e).__name__}: {e}"
        return d

    def state() -> dict:
        models = model.conditions
        for m in models:
            hook(m, m, "")
        return {
            "op": model.logicalOperator,
            "conds": [cond_state(m) for m in models],
            "n": len(data.conditions),
        }

    initial = {
        "connected": list(env["connected"]),
        "op": model.logicalOperator,
        "behavior": behavior,
        "conds": [cond_json(c) for c in data.conditions],
    }
    state0 = state()
    rec.clear()
    steps: list[list[Any]] = []
    results: list[dict] = []
    for _ in range(70):
        ops = [
            "add", "add", "remove", "setop", "lower", "upper", "pressed", "test",
            "hat", "vdev", "vid", "vtype", "kb", "joy", "joy", "joy", "osc", "osc", "logical", "plug",
            "names", "readonly",
        ]  # fmt: skip
        op = rng.choice(ops)

        kinds = [ca_kind(c) for c in data.conditions]

        def pick(kind: str | None = None) -> int | None:
            pool = [i for i, k in enumerate(kinds) if kind is None or k == kind]
            return rng.choice(pool) if pool else None

        err = None
        ret: Any = None
        step: list[Any] | None = None
        call: Any = None
        if op == "add":
            v = rng.choice([1, 2, 3, 4, 5, 1, 4, 5, 0, 6])
            step = ["add", v]
            call = lambda v=v: model.addCondition(v)  # noqa: E731
        elif op == "remove":
            v = rng.choice([-5, -1, 0, 1, 2, 3, 6])
            step = ["remove", v]
            call = lambda v=v: model.removeCondition(v)  # noqa: E731
        elif op == "setop":
            v = rng.choice(
                ["1", "2", "3", "0", "x", "", " 2 ", "+1", "1_0", "2.0", "-1"]
            )
            step = ["setop", v]
            call = lambda v=v: setattr(model, "logicalOperator", v)  # noqa: E731
        elif op in ("lower", "upper"):
            c = pick_cmp(data, RangeComparator, rng)
            if c is not None:
                v = rng.choice([0.0, 1.0, -1.0, 0.5, 2.0, -0.25])
                step = [op, c, repr(v)]
                name = "lowerLimit" if op == "lower" else "upperLimit"
                call = lambda c=c, v=v, name=name: setattr(  # noqa: E731
                    model.conditions[c].comparator, name, v
                )
        elif op in ("pressed", "test"):
            c = pick_cmp(data, PressedComparator, rng)
            if c is not None:
                if op == "pressed":
                    v = rng.random() < 0.5
                else:
                    v = rng.choice(["pressed", "switched", "bogus", ""])
                step = [op, c, v]
                name = "isPressed" if op == "pressed" else "test"
                call = lambda c=c, v=v, name=name: setattr(  # noqa: E731
                    model.conditions[c].comparator, name, v
                )
        elif op == "hat":
            c = pick_cmp(data, DirectionComparator, rng)
            if c is not None:
                name = rng.choice(HATS)
                v = rng.random() < 0.6
                step = ["hat", c, name, v]
                call = lambda c=c, name=name, v=v: setattr(  # noqa: E731
                    model.conditions[c].comparator.model, f"hat{name}", v
                )
        elif op in ("vdev", "vid", "vtype"):
            c = pick("vjoy")
            if c is not None:
                if op == "vdev":
                    v: Any = rng.choice([1, 2, 3, 4])
                    prop = "vjoyDeviceId"
                elif op == "vid":
                    v = rng.choice([1, 2, 3])
                    prop = "vjoyInputId"
                else:
                    v = rng.choice(
                        [
                            "axis",
                            "button",
                            "hat",
                            "key",
                            "mouse",
                            "bogus",
                            "Button",
                            "HAT",
                        ]
                    )
                    prop = "vjoyInputType"
                step = [op, c, v]
                call = lambda c=c, v=v, prop=prop: setattr(  # noqa: E731
                    model.conditions[c], prop, v
                )
        elif op == "kb":
            c = pick("keyboard")
            if c is not None:
                kind = rng.choice(["keys", "keys", "none", "joy"])
                if kind == "none":
                    evs: list[Any] = []
                elif kind == "joy":
                    evs = [["axis", GUIDS[0], 1]]
                else:
                    evs = [
                        ["key", *rng.choice(SCANS)] for _ in range(rng.choice([1, 2]))
                    ]
                step = ["kb", c, evs]
                call = lambda c=c, evs=evs: model.conditions[c].updateFromUserInput(  # noqa: E731
                    [make_event(e) for e in evs]
                )
        elif op == "joy":
            c = pick("joystick")
            if c is not None:
                kind = rng.choice(["one", "one", "two", "mixed", "none", "mouse"])
                t = rng.choice(["axis", "button", "hat"])
                if kind == "none":
                    evs = []
                elif kind == "mixed":
                    evs = [["axis", GUIDS[0], 1], ["button", GUIDS[1], 2]]
                elif kind == "mouse":
                    evs = [["mouse", GUIDS[0], 1]]
                elif kind == "two":
                    evs = [
                        [t, rng.choice(GUIDS + [OSC]), rng.choice([1, 2, 3])]
                        for _ in range(2)
                    ]
                else:
                    evs = [[t, rng.choice(GUIDS + [OSC]), rng.choice([1, 2, 3])]]
                step = ["joy", c, evs]
                call = lambda c=c, evs=evs: model.conditions[c].updateFromUserInput(  # noqa: E731
                    [make_event(e) for e in evs]
                )
        elif op == "osc":
            c = pick("joystick")
            if c is not None:
                v = rng.choice(["o-btn", "o-axs", "o-hat", "gone", ""])
                step = ["osc", c, v]
                call = lambda c=c, v=v: model.conditions[c].setOscInput(v)  # noqa: E731
        elif op == "logical":
            c = pick("logical_device")
            if c is not None:
                t = rng.choice(["axis", "button", "hat"])
                i = rng.choice([1, 1, 2])
                step = ["logical", c, t, i]
                call = lambda c=c, t=t, i=i: setattr(  # noqa: E731
                    model.conditions[c],
                    "logicalInputIdentifier",
                    InputIdentifier(uuid.UUID(LD_GUID), IT[t], i),
                )
        elif op == "plug":
            g = rng.choice(GUIDS)
            step = ["plug", g]

            def call(g: str = g) -> None:
                if g in env["connected"]:
                    env["connected"].remove(g)
                else:
                    env["connected"].append(g)
        elif op == "names":
            step = ["names"]
            call = lambda: program_signal.deviceNamesChanged.emit()  # noqa: E731
        else:
            step = ["readonly"]

            def call() -> None:
                nonlocal ret
                ret = {
                    "logicalOperators": model.logicalOperators,
                    "conditionOperators": model.conditionOperators,
                    "osc": [
                        m.oscInputs
                        for m in model.conditions
                        if isinstance(m, cm.JoystickConditionModel)
                    ],
                }

        if step is None:
            continue
        rec.clear()
        steps.append(step)
        try:
            call()
        except Exception as e:  # noqa: BLE001
            err = f"{type(e).__name__}: {e}"
        QtCore.QCoreApplication.processEvents()
        snapshot = list(rec)
        if step[0] == "plug":
            snapshot = []
        results.append({"effects": snapshot, "error": err, "ret": ret, "state": None})
        rec.clear()
        results[-1]["state"] = state()
        results[-1]["connected"] = list(env["connected"])
    return {
        "name": f"cond-{variant}",
        "env": env,
        "initial": initial,
        "state0": state0,
        "steps": steps,
        "results": results,
    }


def ca_kind(c: Any) -> str:
    return {
        ca.JoystickCondition: "joystick",
        ca.KeyboardCondition: "keyboard",
        ca.CurrentInputCondition: "current_input",
        ca.VJoyCondition: "vjoy",
        ca.LogicalDeviceCondition: "logical_device",
    }[type(c)]


def pick_cmp(data: Any, klass: type, rng: random.Random) -> int | None:
    pool = [i for i, c in enumerate(data.conditions) if isinstance(c.comparator, klass)]
    return rng.choice(pool) if pool else None


def make_event(e: list[Any]) -> Event:
    if e[0] == "key":
        return Event(InputType.Keyboard, (e[1], e[2]), uuid.UUID(int=0), "Default")
    return Event(IT[e[0]], e[2], uuid.UUID(e[1]), "Default")


def main() -> None:
    out = [run(v, 24) for v in range(12)]
    path = Path(__file__).with_name("condition_golden.json")
    path.write_text(json.dumps(out, indent=0))
    print(f"wrote {path} ({len(out)} scenarios)")


if __name__ == "__main__":
    main()
