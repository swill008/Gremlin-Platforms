# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN001, ANN201, ANN202, ANN204, ANN205, E501
"""Makes golden.json for the Scripts window rules (scripts_window.rs): the real Python
models of gremlin/ui/script.py (kept as script_py_frozen.py) (ScriptListModel and the 11 variable models) run over real
variables and the real ScriptManager, with the Logical Device, the OSC rows, the shown
names and the modes replaced by fakes. Each scenario step records what the model returned or
raised and the signals it emitted (with the variable's state when each signal went out).

Run from the repo root with a temporary USERPROFILE and the Poetry Python:
    python native/crates/ui/src/scripts_window/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

_app = QtCore.QCoreApplication([])

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import keyboard, profile, user_script  # noqa: E402
from gremlin.types import InputType  # noqa: E402

# The Python models as they were when they moved to Rust (gremlin/ui/script.py, deleted).
_spec = importlib.util.spec_from_file_location(
    "script_py_frozen", Path(__file__).with_name("script_py_frozen.py")
)
assert _spec is not None and _spec.loader is not None
S = importlib.util.module_from_spec(_spec)
sys.modules["script_py_frozen"] = S
_spec.loader.exec_module(S)

OUT = Path(__file__).with_name("golden.json")

AXIS, BUTTON, HAT = (
    InputType.JoystickAxis,
    InputType.JoystickButton,
    InputType.JoystickHat,
)


def tname(t) -> str:
    return InputType.to_string(t)


# ---- fakes -------------------------------------------------------------------------------


class FakeInput:
    def __init__(self, label):
        self.label = label


class FakeIdentifier:
    def __init__(self, type_, id_):
        self.type = type_
        self.id = id_


class FakeLD:
    """The Logical Device: controls by permanent id."""

    device_guid = "LD-GUID"
    controls = {"u-axis3": (AXIS, 3), "u-btn2": (BUTTON, 2), "u-axis7": (AXIS, 7)}

    class Input:
        Identifier = FakeIdentifier

    def identifier_of_uid(self, uid):
        got = self.controls.get(uid)
        return FakeIdentifier(*got) if got else None

    def uid_of(self, type_, id_):
        for uid, (t, i) in self.controls.items():
            if (t, i) == (type_, id_):
                return uid
        return None

    def exists(self, ident):
        return any(v == (ident.type, ident.id) for v in self.controls.values())

    def __getitem__(self, ident):
        return FakeInput(f"LD {tname(ident.type)} {ident.id}")


def fake_resolve(uid, input_type, input_id):
    ident = FakeLD().identifier_of_uid(uid)
    return ident, (None if ident else "gone")


class FakeInputIdentifier:
    def __init__(self, guid, type_, id_, parent=None):
        self.device_guid = guid
        self.input_type = type_
        self.input_id = id_

    @property
    def label(self):
        return f"IDENT {self.device_guid} {tname(self.input_type)} {self.input_id}"


class FakeOscRow:
    def __init__(self, uid, label, type_):
        self.uid, self.label, self.input_type = uid, label, type_


OSC_ROWS = [
    FakeOscRow("o1", "/fader/2", AXIS),
    FakeOscRow("o2", "/Fader/1", AXIS),
    FakeOscRow("o3", "/push/1", BUTTON),
    FakeOscRow("o4", "/knob/hat", HAT),
]


class FakeOscDevice:
    class rows:  # noqa: N801
        @staticmethod
        def rows():
            return OSC_ROWS

        @staticmethod
        def by_uid(uid):
            return next((r for r in OSC_ROWS if r.uid == uid), None)


S.LogicalDevice = FakeLD
S._resolve_logical = fake_resolve
S.InputIdentifier = FakeInputIdentifier
user_script.LogicalDevice = FakeLD
user_script.OscDevice = FakeOscDevice
user_script.shared_state = SimpleNamespace(
    current_profile=SimpleNamespace(
        modes=SimpleNamespace(
            first_mode="Default", mode_names=lambda: ["Default", "Combat"]
        )
    )
)

# ---- variables ---------------------------------------------------------------------------


def ld_variable(valid_types, uid):
    v = object.__new__(user_script.LogicalDeviceVariable)
    v.name, v.description, v.is_optional, v.is_set = (
        "LD",
        "a logical control",
        False,
        False,
    )
    v._ld = FakeLD()
    v._valid_types = valid_types
    ident = FakeLD().identifier_of_uid(uid) or FakeIdentifier(AXIS, 9)
    v._identifier = ident
    v._uid = uid
    return v


def osc_variable(uid=None):
    v = user_script.OscInputVariable("OSC", "an osc input", True, [AXIS, BUTTON])
    v.uid = uid
    return v


def key(code, ext):
    return keyboard.key_from_code(code, ext)


def make_variables():
    kb = user_script.KeyboardVariable("Key", "pick a key", False)
    kb_set = user_script.KeyboardVariable("Key2", "", True)
    kb_set.value = key(30, False)
    sel = user_script.SelectionVariable("Choice", "pick one", True, ["a", "b", "c"], 1)
    return {
        "bool": user_script.BoolVariable("Flag", "A flag", True, False),
        "float": user_script.FloatVariable("Gain", "How much", False, 0.5, 0.0, 2.0),
        "int": user_script.IntegerVariable("Count", "", True, 3, 1, 10),
        "keyboard_unset": kb,
        "keyboard_set": kb_set,
        "logical": ld_variable([AXIS, BUTTON], "u-axis3"),
        "logical_missing": ld_variable([AXIS, BUTTON], "u-gone"),
        "osc_unset": osc_variable(None),
        "osc_chosen": osc_variable("o3"),
        "osc_missing": osc_variable("o9"),
        "mode": user_script.ModeVariable("Mode", "which mode", True),
        "selection": sel,
        "string": user_script.StringVariable("Text", "some text", False, ""),
        "physical": user_script.PhysicalInputVariable(
            "Pad", "a control", False, [AXIS, BUTTON]
        ),
        "virtual": user_script.VirtualInputVariable(
            "Out", "an output", False, [AXIS, BUTTON]
        ),
    }


def snap(kind, v):
    """The variable's state, the same fields the Rust fake keeps."""
    if kind in ("bool", "float", "int", "string", "mode", "selection"):
        return {"value": v.value}
    if kind.startswith("keyboard"):
        return {"key": None if v.value is None else v.value.name}
    if kind.startswith("logical"):
        return {
            "type": tname(v._identifier.type),
            "id": v._identifier.id,
            "uid": v._uid,
        }
    if kind.startswith("osc"):
        return {"uid": v.uid}
    if kind == "physical":
        return {
            "guid": v._device_guid,
            "type": tname(v._input_type),
            "id": v._input_id,
        }
    if kind == "virtual":
        return {"vjoy": v._vjoy_id, "type": tname(v._input_type), "id": v._input_id}
    raise AssertionError(kind)


MODEL_OF = {
    "bool": S.BoolVariableModel,
    "float": S.FloatVariableModel,
    "int": S.IntegerVariableModel,
    "keyboard": S.KeyboardVariableModel,
    "logical": S.LogicalDeviceModel,
    "osc": S.OscInputVariableModel,
    "mode": S.ModeVariableModel,
    "selection": S.SelectionVariableModel,
    "string": S.StringVariableModel,
    "physical": S.PhysicalInputVariableModel,
    "virtual": S.VirtualInputVariableModel,
}


def jsonable(x):
    if isinstance(x, (list, tuple)):
        return [jsonable(i) for i in x]
    if isinstance(x, InputType):
        return tname(x)
    if isinstance(x, QtCore.QObject) or hasattr(x, "input_type"):
        return {
            "guid": str(x.device_guid),
            "type": tname(x.input_type),
            "id": x.input_id,
        }
    if isinstance(x, Path):
        return str(x)
    return x


def error_of(exc):
    """Type and first argument (str() of a GremlinError adds quotes); a KeyError names a
    class object, so only its type is kept."""
    if isinstance(exc, KeyError):
        return {"type": "KeyError", "msg": ""}
    return {"type": type(exc).__name__, "msg": str(exc.args[0]) if exc.args else ""}


def get(prop):
    return {"op": "get", "prop": prop}


def put(prop, arg):
    return {"op": "set", "prop": prop, "arg": arg}


def call(slot, arg=None):
    return {"op": "call", "slot": slot, "arg": arg}


class Ev:
    def __init__(self, guid, type_, ident):
        self.device_guid, self.event_type, self.identifier = guid, type_, ident


def build_event(arg):
    if "key" in arg:
        return Ev(None, None, tuple(arg["key"]))
    return Ev(
        arg["guid"],
        {"axis": AXIS, "button": BUTTON, "hat": HAT}[arg["type"]],
        arg["id"],
    )


COMMON = [
    get("name"),
    get("description"),
    get("type"),
    get("isOptional"),
    get("isValid"),
]

STEPS = {
    "bool": COMMON
    + [get("value"), put("value", True), put("value", True), put("value", False)],
    "float": COMMON
    + [
        get("value"),
        get("minValue"),
        get("maxValue"),
        put("value", 1.5),
        put("value", 1.5),
        put("value", 9.0),
        put("value", 9.0),
        put("value", -4.0),
    ],
    "int": COMMON
    + [
        get("value"),
        get("minValue"),
        get("maxValue"),
        put("value", 7),
        put("value", 7),
        put("value", 99),
        put("value", 99),
        put("value", 0),
    ],
    "keyboard_unset": COMMON
    + [
        get("label"),
        call("updateKeyboard", []),
        call("updateKeyboard", [{"key": [30, False]}]),
        get("label"),
        get("isValid"),
        call("updateKeyboard", [{"key": [31, False]}, {"key": [32, False]}]),
        get("label"),
        call("updateKeyboard", []),
        get("label"),
    ],
    "keyboard_set": COMMON
    + [get("label"), call("updateKeyboard", [{"key": [28, True]}]), get("label")],
    "logical": COMMON
    + [
        get("label"),
        get("validTypes"),
        get("logicalInputIdentifier"),
        put("logicalInputIdentifier", {"type": "button", "id": 2}),
        get("logicalInputIdentifier"),
        get("label"),
        put("logicalInputIdentifier", {"type": "hat", "id": 1}),
        get("logicalInputIdentifier"),
        put("logicalInputIdentifier", {"type": "axis", "id": 5}),
        get("logicalInputIdentifier"),
        get("isValid"),
    ],
    "logical_missing": COMMON
    + [get("label"), get("logicalInputIdentifier"), get("validTypes")],
    "osc_unset": COMMON
    + [
        get("options"),
        get("currentIndex"),
        call("select", 5),
        call("select", -1),
        call("select", 1),
        get("currentIndex"),
        call("select", 1),
        call("select", 0),
        get("options"),
        get("currentIndex"),
        get("isValid"),
    ],
    "osc_chosen": COMMON
    + [get("options"), get("currentIndex"), call("select", 0), get("currentIndex")],
    "osc_missing": COMMON
    + [
        get("options"),
        get("currentIndex"),
        call("select", 2),
        get("options"),
        get("currentIndex"),
        call("select", 3),
        call("select", 0),
    ],
    "mode": COMMON
    + [
        get("value"),
        put("value", "Combat"),
        put("value", "Combat"),
        put("value", "Gone"),
    ],
    "selection": COMMON
    + [
        get("value"),
        get("options"),
        put("value", "c"),
        put("value", "c"),
        put("value", "nope"),
        get("value"),
    ],
    "string": COMMON
    + [get("value"), put("value", "hi"), put("value", "hi"), put("value", "")],
    "physical": COMMON
    + [
        get("label"),
        get("validTypes"),
        call("updateJoystick", []),
        call("updateJoystick", [{"guid": "G-1", "type": "button", "id": 4}]),
        get("label"),
        get("isValid"),
        call(
            "updateJoystick",
            [
                {"guid": "G-2", "type": "axis", "id": 2},
                {"guid": "G-3", "type": "button", "id": 9},
            ],
        ),
        get("label"),
        call("updateJoystick", []),
        get("label"),
    ],
    "virtual": COMMON
    + [
        get("label"),
        get("validTypes"),
        get("inputType"),
        get("inputId"),
        get("vjoyId"),
        put("inputType", "button"),
        put("inputType", "button"),
        put("inputType", "hat"),
        put("inputType", "bogus"),
        get("inputType"),
        put("inputId", 5),
        put("inputId", 5),
        put("vjoyId", 2),
        put("vjoyId", 2),
        get("inputId"),
        get("vjoyId"),
        get("isValid"),
    ],
}


def run_variable(kind_key):
    var = make_variables()[kind_key]
    kind = kind_key.split("_")[0]
    model = MODEL_OF[kind](var)
    log: list = []
    model.changed.connect(
        lambda: log.append(["changed", snap(kind_key, var)])
    ) if hasattr(model, "changed") else None
    model.validityChanged.connect(
        lambda: log.append(["validityChanged", snap(kind_key, var)])
    )
    steps = []
    for step in STEPS[kind_key]:
        del log[:]
        entry = {"step": step, "result": None, "error": None}
        try:
            if step["op"] == "get":
                value = getattr(model, step["prop"])
                if step["prop"] == "logicalInputIdentifier":
                    value = {
                        "guid": str(value.device_guid),
                        "type": tname(value.input_type),
                        "id": value.input_id,
                    }
                entry["result"] = jsonable(value)
            elif step["op"] == "set":
                arg = step["arg"]
                if step["prop"] == "logicalInputIdentifier":
                    arg = FakeInputIdentifier(
                        "LD-GUID", InputType.to_enum(arg["type"]), arg["id"]
                    )
                setattr(model, step["prop"], arg)
            else:
                arg = step["arg"]
                if step["slot"] in ("updateKeyboard", "updateJoystick"):
                    arg = [build_event(a) for a in arg]
                getattr(model, step["slot"])(arg) if arg is not None else getattr(
                    model, step["slot"]
                )()
        except Exception as exc:  # noqa: BLE001 - the golden records it
            entry["error"] = error_of(exc)
        entry["signals"] = [list(s) for s in log]
        entry["state"] = snap(kind_key, var)
        steps.append(entry)
    return {
        "kind": kind,
        "key": kind_key,
        "init": snap(kind_key, make_variables()[kind_key]),
        "steps": steps,
    }


# ---- list model --------------------------------------------------------------------------


class FakeScript:
    variable_registry = SimpleNamespace(remove_script=lambda s: None)

    def __init__(self, path, name, variables=None, load_error="", starting=False):
        self.path = Path(path)
        self.name = name
        self.shown_variables = variables or {}
        self.shown_load_error = load_error
        self.starting = starting


class Alien(user_script.AbstractVariable):
    """A variable class the model list has no model for."""

    xml_tag = "alien"
    value = None

    def is_valid(self):
        return True

    def _from_xml(self, node):
        pass

    def _to_xml(self, node):
        pass

    def _assign_value_from(self, other):
        pass


profile.Script = FakeScript


def run_list():
    vs = make_variables()
    manager = profile.ScriptManager(None)
    manager._scripts = [
        FakeScript(
            "C:/s/a.py", "Instance 1", {v.name: v for v in (vs["bool"], vs["float"])}
        ),
        FakeScript("C:/s/a.py", "Instance 2", {}, load_error="boom"),
        FakeScript(
            "C:/s/b.py", "Main", {vs["string"].name: vs["string"]}, starting=True
        ),
    ]
    model = S.ScriptListModel(manager)
    log: list = []

    def rec(name):
        return lambda *a: log.append(
            [name]
            + [
                x.row() if hasattr(x, "row") else x
                for x in a
                if not isinstance(x, list)
            ]
        )

    model.layoutAboutToBeChanged.connect(rec("layoutAboutToBeChanged"))
    model.layoutChanged.connect(rec("layoutChanged"))
    model.rowsAboutToBeRemoved.connect(
        lambda p, a, b: log.append(
            ["rowsAboutToBeRemoved", a, b, manager.scripts.__len__()]
        )
    )
    model.rowsRemoved.connect(
        lambda p, a, b: log.append(["rowsRemoved", a, b, len(manager.scripts)])
    )
    model.dataChanged.connect(
        lambda a, b, r=None: log.append(["dataChanged", a.row(), b.row()])
    )

    def listing():
        return [[str(s.path), s.name] for s in manager.scripts]

    steps = []

    def run(label, fn):
        del log[:]
        entry = {"step": label, "result": None, "error": None}
        try:
            entry["result"] = fn()
        except Exception as exc:  # noqa: BLE001
            entry["error"] = error_of(exc)
        entry["signals"] = [list(s) for s in log]
        entry["list"] = listing()
        steps.append(entry)

    def data(row, role_name):
        role = next(
            r
            for r, n in S.ScriptListModel.roles.items()
            if bytes(n).decode() == role_name
        )
        value = model.data(model.index(row, 0), role)
        if role_name == "variables":
            return [[type(m).__name__, m.name] for m in value]
        return value

    run("rowCount", lambda: model.rowCount())
    for r in range(3):
        for role in ("path", "name", "variables", "loadError", "starting"):
            run(f"data {r} {role}", lambda r=r, role=role: data(r, role))
    run(
        "roleNames",
        lambda: [bytes(n).decode() for _, n in sorted(model.roleNames().items())],
    )
    run("data display role", lambda: model.data(model.index(0, 0), 0))
    run("data unknown role", lambda: model.data(model.index(0, 0), 999))
    run("started", lambda: model._script_started())
    run("add c.py", lambda: model.addScript("file:///C:/s/c.py"))
    run("add a.py again", lambda: model.addScript("file:///C:/s/a.py"))
    run("add plain path", lambda: model.addScript("C:/s/0first.py"))
    run(
        "rename a.py Instance 1 -> Zed",
        lambda: model.renameScript("C:/s/a.py", "Instance 1", "Zed"),
    )
    run(
        "rename a.py Instance 2 -> Zed (taken)",
        lambda: model.renameScript("C:/s/a.py", "Instance 2", "Zed"),
    )
    run("rename missing", lambda: model.renameScript("C:/s/a.py", "Nope", "Q"))
    run("remove b.py Main", lambda: model.removeScript("C:/s/b.py", "Main"))
    run("remove missing", lambda: model.removeScript("C:/s/b.py", "Main"))
    run("remove first", lambda: model.removeScript("C:/s/0first.py", "Instance 1"))
    run("started after", lambda: model._script_started())
    for r in range(len(manager.scripts)):
        run(f"data {r} name", lambda r=r: data(r, "name"))

    # a model for a variable class it knows nothing about
    manager._scripts = [
        FakeScript("C:/s/x.py", "X", {"alien": Alien("Alien", "", True)})
    ]
    run("alien variables", lambda: data(0, "variables"))
    manager._scripts = []
    run("empty rowCount", lambda: model.rowCount())
    run("empty started", lambda: model._script_started())
    run("empty rename", lambda: model.renameScript("C:/s/a.py", "Nope", "Q"))
    return steps


def main():
    keys = [
        (c, f"{c[0]},{int(c[1])}", key(*c).name)
        for c in [(30, False), (31, False), (32, False), (28, True)]
    ]
    golden = {
        "key_names": {k: n for _, k, n in keys},
        "variables": [run_variable(k) for k in STEPS],
        "list": run_list(),
    }
    OUT.write_text(
        json.dumps(golden, indent=1, sort_keys=False) + "\n", encoding="utf-8"
    )
    print(
        "wrote",
        OUT,
        len(golden["variables"]),
        "variable scenarios",
        len(golden["list"]),
        "list steps",
    )


if __name__ == "__main__":
    main()
