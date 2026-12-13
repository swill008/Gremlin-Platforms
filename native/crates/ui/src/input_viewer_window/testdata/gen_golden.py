# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python vJoy Viewer models (gremlin/ui/module_pairing.py and
pair_live.py, their last Python text in frozen_*.py) answer over fakes, for
input_viewer_window's tests.

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/input_viewer_window/testdata/gen_golden.py
"""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
home = tempfile.mkdtemp(prefix="viewer_golden_")
os.environ["USERPROFILE"] = home
os.environ["HOME"] = home
ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

_HERE = Path(__file__).parent


def _load(name: str, file: str, patch=None):
    spec = importlib.util.spec_from_file_location(f"gremlin.ui.{name}", _HERE / file)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[f"gremlin.ui.{name}"] = mod
    if patch is None:
        spec.loader.exec_module(mod)
    else:
        code = compile(patch((_HERE / file).read_text(encoding="utf-8")), str(_HERE / file), "exec")
        exec(code, mod.__dict__)
    return mod


pl = _load("pair_live", "frozen_pair_live.py")
mi = _load("module_inputs", "frozen_module_inputs.py")
mp = _load("module_pairing", "frozen_module_pairing.py")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import device_initialization, shared_state  # noqa: E402
from gremlin.modules.claim import empty_claim  # noqa: E402
from gremlin.modules.ids import guid_key  # noqa: E402
from gremlin.types import InputType  # noqa: E402

pl.threads.assert_main = lambda *a, **k: None

KIND = {
    "axis": InputType.JoystickAxis,
    "button": InputType.JoystickButton,
    "hat": InputType.JoystickHat,
    "other": InputType.Keyboard,
}


class _Sig:
    def connect(self, *a, **k):
        pass


# ---- PairLiveThrottle ----

WORLD = {"mapped": {}, "devices": {}, "running": False, "state": {}}
pl.pairing._mapped_rows = lambda guid, kind: [
    {"vjoyGuid": g} for g in WORLD["mapped"].get(guid_key(guid), [])
]
pl._vjoy_ids_by_guid = lambda: dict(WORLD["devices"])
pl._gremlin_running = lambda: WORLD["running"]
pl.output.vjoy_state = lambda vid: {
    (k, i): v for k, i, v in WORLD["state"].get(str(vid), [])
}
pl.InputModuleRuntime = lambda: SimpleNamespace(event=_Sig())
pl.signal = SimpleNamespace(bindingsChanged=_Sig())


def hat_fields(value):
    """The hat value as Rust's `HatValue` (the same reading the adapter does)."""
    if isinstance(value, (list, tuple)) and len(value) >= 2:
        try:
            return ["pair", float(value[0]), float(value[1])]
        except Exception:
            return ["pair_bad", 0.0, 0.0]
    if value in (None, 0, 0.0, "center", "Center", "neutral"):
        return ["neutral", 0.0, 0.0]
    return ["other", 0.0, 0.0]


def adapt(event):
    """What the adapter hands Rust for an event Python's `_on_event` would take."""
    kind = event.event_type
    word = {
        InputType.JoystickAxis: "axis",
        InputType.JoystickButton: "button",
        InputType.JoystickHat: "hat",
    }.get(kind, "other")
    ident = None
    try:
        ident = int(event.identifier)
    except Exception:
        ident = None
    value = None
    if word == "axis":
        try:
            value = float(event.value)
        except Exception:
            value = None
    pressed = None
    if word == "button":
        try:
            pressed = bool(event.is_pressed)
        except Exception:
            pressed = None
    hat = hat_fields(getattr(event, "value", None)) if word == "hat" else ["neutral", 0, 0]
    return {
        "device_key": guid_key(event.device_guid),
        "kind": word,
        "identifier": ident,
        "value": value,
        "pressed": pressed,
        "hat": hat,
    }


G1 = "{AAAA1111-0000-0000-0000-000000000001}"
G2 = "{bbbb2222-0000-0000-0000-000000000002}"
VJ1 = "{CCCC3333-0000-0000-0000-000000000003}"
VJ2 = "{dddd4444-0000-0000-0000-000000000004}"


def ev(guid, kind, ident, value=None, pressed=None):
    return {"guid": guid, "kind": kind, "identifier": ident, "value": value, "pressed": pressed}


class Bad:
    """A value that is no number."""

    def __float__(self):
        raise ValueError("no")

    def __int__(self):
        raise ValueError("no")


def raw_event(spec):
    ident = spec["identifier"]
    value = spec["value"]
    if value == "BAD":
        value = Bad()
    if ident == "BAD":
        ident = Bad()
    return SimpleNamespace(
        device_guid=spec["guid"],
        event_type=KIND[spec["kind"]],
        identifier=ident,
        value=value,
        is_pressed=spec["pressed"],
    )


SCENARIOS = {
    "axes_and_buttons": [
        {"op": "world", "mapped": {G1: [VJ1]}, "devices": {guid_key(VJ1): 1}, "running": False, "state": {}},
        {"op": "set_guid", "guid": G1},
        {"op": "event", "e": ev(G1, "axis", 1, 0.25)},
        {"op": "event", "e": ev(G1, "axis", 1, 0.5)},
        {"op": "event", "e": ev(G1, "axis", 2, -1.0)},
        {"op": "flush"},
        {"op": "event", "e": ev(G1, "axis", 1, 0.75)},
        {"op": "flush"},
        {"op": "flush"},
        {"op": "event", "e": ev(G1, "button", 3, None, True)},
        {"op": "event", "e": ev(G1, "button", 3, None, False)},
        {"op": "event", "e": ev(G2, "button", 3, None, True)},
        {"op": "event", "e": ev(G1, "other", 3, None, True)},
        {"op": "event", "e": ev(G1, "axis", "BAD", 0.5)},
        {"op": "event", "e": ev(G1, "axis", 2, "BAD")},
        {"op": "event", "e": ev(G1, "axis", "3", "0.125")},
        {"op": "event", "e": ev(G1, "button", "4", None, True)},
        {"op": "event", "e": ev(G1, "button", "BAD", None, True)},
        {"op": "set_guid", "guid": G1.lower().strip("{}")},
        {"op": "event", "e": ev(G1, "button", 3, None, True)},
    ],
    "hats": [
        {"op": "world", "mapped": {}, "devices": {}, "running": True, "state": {}},
        {"op": "set_guid", "guid": G1},
        {"op": "event", "e": ev(G1, "hat", 1, [0, 1])},
        {"op": "event", "e": ev(G1, "hat", 1, [0, 0])},
        {"op": "event", "e": ev(G1, "hat", 1, (0.0, -1.0))},
        {"op": "event", "e": ev(G1, "hat", 2, "center")},
        {"op": "event", "e": ev(G1, "hat", 2, "Center")},
        {"op": "event", "e": ev(G1, "hat", 2, "neutral")},
        {"op": "event", "e": ev(G1, "hat", 2, "up")},
        {"op": "event", "e": ev(G1, "hat", 3, None)},
        {"op": "event", "e": ev(G1, "hat", 3, 0)},
        {"op": "event", "e": ev(G1, "hat", 3, 8)},
        {"op": "event", "e": ev(G1, "hat", 4, [1])},
        {"op": "event", "e": ev(G1, "hat", 4, ["a", "b"])},
        {"op": "event", "e": ev(G1, "hat", "BAD", [1, 1])},
        {"op": "event", "e": ev(G2, "hat", 1, [1, 1])},
    ],
    "vjoy_poll": [
        {"op": "world", "mapped": {G1: [VJ1, VJ2], G2: [VJ2]},
         "devices": {guid_key(VJ1): 1, guid_key(VJ2): 2, "eeee": 3}, "running": False,
         "state": {"1": [["axis", 1, 0.5], ["button", 2, 1.0]], "2": [["axis", 1, -0.5], ["hat", 1, 3.0]]}},
        {"op": "set_guid", "guid": G1},
        {"op": "poll"},
        {"op": "world", "mapped": {G1: [VJ1, VJ2], G2: [VJ2]},
         "devices": {guid_key(VJ1): 1, guid_key(VJ2): 2, "eeee": 3}, "running": True,
         "state": {"1": [["axis", 1, 0.5], ["button", 2, 1.0]], "2": [["axis", 1, -0.5], ["hat", 1, 3.0]]}},
        {"op": "poll"},
        {"op": "poll"},
        {"op": "world", "mapped": {G1: [VJ1, VJ2], G2: [VJ2]},
         "devices": {guid_key(VJ1): 1, guid_key(VJ2): 2, "eeee": 3}, "running": True,
         "state": {"1": [["axis", 1, 0.75], ["button", 2, 1.0]], "2": [["axis", 1, -0.5]]}},
        {"op": "poll"},
        {"op": "world", "mapped": {G1: [VJ2], G2: [VJ2]},
         "devices": {guid_key(VJ1): 1, guid_key(VJ2): 2}, "running": True,
         "state": {"1": [["axis", 1, 0.75]], "2": [["axis", 1, -0.5], ["button", 4, 1.0]]}},
        {"op": "refresh"},
        {"op": "poll"},
        {"op": "world", "mapped": {}, "devices": {guid_key(VJ1): 1}, "running": True, "state": {}},
        {"op": "refresh"},
        {"op": "poll"},
        {"op": "set_guid", "guid": ""},
        {"op": "poll"},
        {"op": "world", "mapped": {G2: [VJ2]}, "devices": {guid_key(VJ2): 2}, "running": True,
         "state": {"2": [["button", 9, 1.0]]}},
        {"op": "set_guid", "guid": G2},
        {"op": "poll"},
        {"op": "set_guid", "guid": "not a guid"},
        {"op": "poll"},
    ],
}

PROBES_AXIS = [1, 2, 3]
PROBES_BUTTON = [2, 3, 4]
PROBES_HAT = [1, 2, 3, 4]
PROBES_VJOY = [(VJ1, 1), (VJ1, 2), (VJ2, 1), (VJ2, 4), (VJ2, 9), (VJ1.lower().strip("{}"), 1)]


def snapshot(live, emitted):
    return {
        "emitted": list(emitted),
        "flush": bool(live._timer.isActive()),
        "poll": bool(live._vjoy_poll.isActive()),
        "stamps": [live._stamp, live._axis_stamp, live._button_stamp, live._hat_stamp],
        "watched": [[k, v] for k, v in live._vjoy_ids.items()],
        "axis": [live.axisValue(i) for i in PROBES_AXIS],
        "button": [live.buttonValue(i) for i in PROBES_BUTTON],
        "hat": [live.hatValue(i) for i in PROBES_HAT],
        "vj_axis": [live.vjoyAxisValue(g, i) for g, i in PROBES_VJOY],
        "vj_button": [live.vjoyButtonValue(g, i) for g, i in PROBES_VJOY],
    }


def at_pair(live):
    """What a reader sees at the moment of a signal."""
    return [
        live._stamp, live._axis_stamp, live._button_stamp, live._hat_stamp,
        [live.axisValue(i) for i in PROBES_AXIS],
        [live.buttonValue(i) for i in PROBES_BUTTON],
        [live.vjoyAxisValue(g, i) for g, i in PROBES_VJOY],
        [live.vjoyButtonValue(g, i) for g, i in PROBES_VJOY],
    ]


def run_scenario(steps):
    live = pl.PairLiveThrottle()
    emitted: list[str] = []
    seen_at: list = []

    def tell(name):
        emitted.append(name)
        seen_at.append([name, at_pair(live)])

    live.stampChanged.connect(lambda: tell("stamp"))
    live.axisStampChanged.connect(lambda: tell("axis"))
    live.buttonStampChanged.connect(lambda: tell("button"))
    live.hatStampChanged.connect(lambda: tell("hat"))
    out = []
    for step in steps:
        emitted.clear()
        seen_at.clear()
        op = step["op"]
        rec = {"op": op}
        if op == "world":
            WORLD.update(
                mapped={guid_key(k): v for k, v in step["mapped"].items()},
                devices=step["devices"],
                running=step["running"],
                state=step["state"],
            )
            rec.update({k: step[k] for k in ("mapped", "devices", "running", "state")})
        elif op == "set_guid":
            live._set_guid(step["guid"])
            uid = pl.pairing._guid(step["guid"])
            rec.update({"guid": step["guid"], "hardware": guid_key(uid) if uid is not None else None})
        elif op == "refresh":
            live._refresh_vjoy_ids()
        elif op == "poll":
            live._poll_vjoy()
        elif op == "flush":
            # The timer fires: it is no longer active when the slot runs.
            live._timer.stop()
            live._flush()
        elif op == "event":
            event = raw_event(step["e"])
            live._on_event(event)
            rec["event"] = adapt(event)
        rec["after"] = snapshot(live, emitted)
        rec["after"]["at"] = [list(x) for x in seen_at]
        out.append(rec)
    live.deleteLater()
    return out


pair_live = {name: run_scenario(steps) for name, steps in SCENARIOS.items()}

# ---- the lists ----

empty = empty_claim()
mp.event_handler = SimpleNamespace(
    EventListener=lambda: SimpleNamespace(device_change_event=_Sig())
)
mp.signal = SimpleNamespace(
    bindingsChanged=_Sig(),
    configChanged=_Sig(),
    deviceNamesChanged=_Sig(),
    logicalDeviceModified=_Sig(),
)

TITLES: dict[str, str] = {}
RAW: dict[str, str] = {}
mp._dest_for_vjoy = lambda vid: {
    "name": f"vJoy {int(vid)}",
    "slug": f"vjoy{int(vid)}",
    "guid": f"{{V{int(vid)}}}",
    "claim": empty,
    "exists": True,
}
mp._shown_title = lambda name, guid="": TITLES.get(guid, name)
mp.store.exists = lambda name, guid="": True
mp.store.read = lambda name, guid="": {}
mp.always_forwarded = lambda: set()
mp._vjoy_maps_only = lambda item: list(item.maps)
shared_state.current_profile = None


def device_case(devices):
    """devices: list of (guid, raw name, title, [vjoy ids])."""
    TITLES.clear()
    items: dict[str, list] = {}
    fed = []
    for guid, raw, title, vids in devices:
        TITLES[guid] = title
        items[guid] = [
            SimpleNamespace(maps=[(v, InputType.JoystickAxis, 1) for v in vids])
        ]
        fed.append(SimpleNamespace(name=raw, device_guid=guid))
    device_initialization.physical_devices = lambda: fed
    device_initialization.input_devices = lambda: []
    mp.pairing._items_for_guid = lambda guid: items.get(guid, [])
    model = mp.ModulePairDeviceModel()
    expected = [dict(r) for r in model._rows]
    model.deleteLater()
    # The rows in the order Python gathers them, before its sort.
    gathered = []
    for guid, raw, title, vids in devices:
        if not vids:
            continue
        ids = sorted(set(vids))
        gathered.append(
            {
                "guid": guid,
                "name": title,
                "deviceName": raw,
                "pairLabel": ", ".join(f"vJoy {v}" for v in ids),
                "mapped": True,
                "destEmpty": True,
            }
        )
    assert sorted(map(json.dumps, gathered)) == sorted(map(json.dumps, expected)), (gathered, expected)
    return {"input": gathered, "expected": expected}


DEVICE_CASES = {
    "mixed_case_and_ties": [
        ("{g1}", "Stick Alpha", "stick Alpha", [1]),
        ("{g2}", "Pedals", "Pedals", [2, 1]),
        ("{g3}", "Throttle", "THROTTLE", [3]),
        ("{g4}", "Stick Alpha", "Stick alpha", [1]),
        ("{g5}", "Zed", "zed", [1]),
        ("{g6}", "None", "Nothing wired", []),
        ("{g7}", "Ärger", "Ärger", [4]),
        ("{g8}", "Eagle", "eagle", [1]),
        ("{g9}", "Üben", "Zulu", [5]),
        ("{g10}", "Sigma", "ΑΣ", [1]),
        ("{g11}", "Sigma2", "İstanbul", [1]),
    ],
    "empty": [],
    "single": [("{g1}", "Only", "Only one", [1])],
}
device_golden = {name: device_case(devices) for name, devices in DEVICE_CASES.items()}

# The mapped lists.
mp._source_claim = lambda name, guid="": empty
mp.always_forwarded = lambda: {guid_key("{src}")}
mp.wiring.vjoy_dest = lambda vid, itype, vin, short=False: f"vJoy {int(vid)} #{int(vin)}"


def mapped_case(kind, entries):
    """entries: list of (input id, [(vjoy id, vjoy input)])."""
    itype = KIND[kind]
    items = [
        SimpleNamespace(
            input_type=itype,
            input_id=ident,
            maps=[(vid, itype, vin) for vid, vin in maps],
        )
        for ident, maps in entries
    ]
    mp.pairing._items_for_guid = lambda guid: items
    mp.pairing._device_name = lambda guid: "Src"
    expected = mp._module_pair_rows("{src}", "Src", itype)
    # Python's gather order, before its sort: first item of each input.
    seen = set()
    gathered = []
    for ident, maps in entries:
        if ident in seen or not maps:
            continue
        seen.add(ident)
        vid, vin = maps[0]
        row = next(
            r for r in expected if r["identifier"] == ident
        )
        gathered.append(dict(row))
    assert sorted(map(json.dumps, gathered)) == sorted(map(json.dumps, expected))
    return {"kind": kind, "input": gathered, "expected": expected}


MAPPED_CASES = {
    "axes_out_of_order": ("axis", [(5, [(1, 3)]), (2, [(2, 1), (1, 1)]), (9, [(1, 2)]), (2, [(1, 1)]), (1, [(3, 1)])]),
    "buttons_out_of_order": ("button", [(12, [(1, 12)]), (3, [(1, 3)]), (30, [(2, 1)]), (7, [(1, 7)]), (1, [])]),
    "empty": ("axis", []),
}
mapped_golden = {name: mapped_case(kind, entries) for name, (kind, entries) in MAPPED_CASES.items()}

# ---- ViewerDeviceModel ----

vd = _load(
    "viewer_devices",
    "frozen_viewer_devices.py",
    lambda src: src.replace(
        "        self._rows.sort(", "        self._presort = [dict(r) for r in self._rows]\n        self._rows.sort(", 1
    ),
)
from gremlin import device_initialization as di, pairing as pg  # noqa: E402
from gremlin.modules import device_class as dc  # noqa: E402

vd.event_handler = SimpleNamespace(EventListener=lambda: SimpleNamespace(device_change_event=_Sig()))
vd.signal = SimpleNamespace(bindingsChanged=_Sig(), deviceNamesChanged=_Sig())
NAMES: dict[str, str] = {}
MAPS: dict[str, list] = {}
pg.device_label = lambda guid: NAMES.get(str(guid), str(guid))
pg._maps_for_item = lambda item: list(MAPS.get(item, []))
LABEL_FOR_UNMAPPED = {}


def viewer_case(profile_devices, joysticks, physicals, inputs):
    """profile_devices: {guid: [item names]}; joysticks/physicals/inputs: [(guid, name)]."""
    di.joystick_devices = lambda: [SimpleNamespace(device_guid=g, name=n) for g, n in joysticks]
    di.physical_devices = lambda: [SimpleNamespace(device_guid=g, name=n) for g, n in physicals]
    di.input_devices = lambda: [SimpleNamespace(device_guid=g, name=n) for g, n in inputs]
    shared_state.current_profile = SimpleNamespace(
        inputs={g: list(items) for g, items in profile_devices.items()}
    )
    model = vd.ViewerDeviceModel()
    expected = [dict(r) for r in model._rows]
    gathered = [dict(r) for r in model._presort]
    model.deleteLater()
    return {"input": gathered, "expected": expected}


for g, n in [("{a1}", "Stick Alpha"), ("{b2}", "pedals Beta"), ("{c3}", "Zulu"), ("{d4}", "alpha two"),
             ("{e5}", "Ärger"), ("{f6}", "Stick alpha")]:
    NAMES[g] = n
MAPS.update({"i1": [(1, InputType.JoystickButton, 3)], "i2": [(2, InputType.JoystickAxis, 1), (1, None, 0)],
             "i3": [(1, None, 0)], "i4": []})
viewer_golden = {
    "mixed": viewer_case(
        {"{a1}": ["i1"], "{b2}": ["i2"], "{d4}": ["i4"], "{zz}": ["i1"], "{f6}": ["i3"]},
        [("{a1}", "Stick Alpha"), ("{b2}", "pedals Beta"), ("{c3}", "Zulu"), ("{d4}", "alpha two"),
         ("{f6}", "Stick alpha")],
        [("{a1}", "Stick Alpha"), ("{b2}", "pedals Beta"), ("{c3}", "Zulu"), ("{d4}", "alpha two"),
         ("{e5}", "Ärger"), ("{f6}", "Stick alpha"), ("{v7}", "vJoy Device 1")],
        [],
    ),
    "empty": viewer_case({}, [], [], []),
    "only_internal": viewer_case({}, [], [], [("{k8}", "Keyboard")]),
}

# ---- ModuleClaimedInputModel ----

import uuid as _uuid  # noqa: E402

DEVICE = {"axis_ids": [1, 2, 3, 6], "button_count": 8, "hat_count": 2}
DOC: dict = {}
mi.event_handler = SimpleNamespace(EventListener=lambda: SimpleNamespace(device_change_event=_Sig()))
mi.signal = SimpleNamespace(profileChanged=_Sig(), inputItemChanged=_Sig(), configChanged=_Sig())
DEV_STATE = {"present": True}
MAPPING_NAMES: dict = {}


class _Mapping:
    def input_name(self, key):
        itype, ident = key
        if (itype, ident) in MAPPING_NAMES:
            value = MAPPING_NAMES[(itype, ident)]
            if value is None:
                raise KeyError(ident)
            return value
        raise KeyError(ident)


def _device_info(guid):
    if not DEV_STATE["present"]:
        raise RuntimeError("unplugged")
    ids = DEVICE["axis_ids"]
    return SimpleNamespace(
        axis_map=[SimpleNamespace(axis_index=i) for i in ids],
        axis_count=len(ids),
        button_count=DEVICE["button_count"],
        hat_count=DEVICE["hat_count"],
        device_guid=SimpleNamespace(uuid=_uuid.UUID("11111111-2222-3333-4444-555555555555")),
    )


mi.hardware = SimpleNamespace(device_info=_device_info)
mi.DeviceDatabase = lambda: SimpleNamespace(get_mapping=lambda dev: _Mapping())
from gremlin.modules import store as _store  # noqa: E402

_store.read = lambda name, guid="": DOC.get(name, {})
mi._description_from_item = lambda item: f"desc:{item}"
ITEM_NONE = {("button", 3)}


class _Profile:
    def get_input_item(self, uid, input_type, ident, mode):
        kind = {InputType.JoystickAxis: "axis", InputType.JoystickButton: "button", InputType.JoystickHat: "hat"}[input_type]
        return None if (kind, ident) in ITEM_NONE else f"{kind}{ident}@{mode}"


shared_state.current_profile = _Profile()


def claimed_snapshot(model, emitted):
    rows = []
    for i in range(model.rowCount()):
        idx = model.index(i, 0)
        rows.append(
            {
                "kind": model.kindAt(i),
                "hwId": model.hwIdAt(i),
                "deviceIndex": model.deviceIndexAt(i),
                "name": model.nameAt(i),
                "description": model.data(idx, QtCore.Qt.ItemDataRole.UserRole + 5),
                "roleName": model.data(idx, QtCore.Qt.ItemDataRole.UserRole + 1),
                "roleKind": model.data(idx, QtCore.Qt.ItemDataRole.UserRole + 7),
                "roleHw": model.data(idx, QtCore.Qt.ItemDataRole.UserRole + 8),
            }
        )
    return {
        "emitted": list(emitted),
        "rows": rows,
        "count": model.count,
        "outside": [model.deviceIndexAt(-1), model.kindAt(99), model.hwIdAt(99), model.nameAt(-5)],
    }


def run_claimed(steps):
    model = mi.ModuleClaimedInputModel()
    emitted: list[str] = []
    seen_at: list = []

    def tell(name):
        emitted.append(name)
        seen_at.append([name, model.count, model._guid, model._device_name])

    model.guidChanged.connect(lambda: tell("guid"))
    model.deviceNameChanged.connect(lambda: tell("deviceName"))
    model.countChanged.connect(lambda: tell("count"))
    model.modelAboutToBeReset.connect(lambda: tell("aboutToReset"))
    model.modelReset.connect(lambda: tell("reset"))
    model.dataChanged.connect(lambda *a: tell("data"))
    out = []
    for step in steps:
        emitted.clear()
        seen_at.clear()
        op = step["op"]
        rec = {"op": op}
        if op == "world":
            DOC.clear()
            DOC.update(step["doc"])
            DEVICE.update(step["device"])
            DEV_STATE["present"] = step["present"]
            MAPPING_NAMES.clear()
            for kind, ident, value in step["mapping"]:
                MAPPING_NAMES[(KIND[kind], ident)] = value
            rec.update({k: step[k] for k in ("doc", "device", "present", "mapping")})
        elif op == "guid":
            model._set_guid(step["value"])
            rec["value"] = step["value"]
        elif op == "name":
            model._set_device_name(step["value"])
            rec["value"] = step["value"]
        elif op == "mode":
            model.setMode(step["value"])
            rec["value"] = step["value"]
        elif op == "devlist":
            model._device_list_changed()
        elif op == "item":
            model._refresh_one(0)
        elif op == "reload":
            model.reload()
        rec["after"] = claimed_snapshot(model, emitted)
        rec["after"]["at"] = [list(x) for x in seen_at]
        # What Python's labels were for every claimed id, as the backend hands them over.
        rec["claim_rows"] = None
        doc = DOC.get(model._device_name, {}) if model._device_name else {}
        if doc:
            claim = mi.read_claim(doc)
            rec["claim_rows"] = [
                [kind, hid, model._label(kind, hid, claim)]
                for kind in ("axis", "button", "hat")
                for hid in mi.claim_ids(claim, kind)
            ]
        rec["device_shape"] = (
            None
            if not DEV_STATE["present"]
            else {
                "axis_ids": DEVICE["axis_ids"],
                "axis_count": len(DEVICE["axis_ids"]),
                "button_count": DEVICE["button_count"],
                "hat_count": DEVICE["hat_count"],
            }
        )
        out.append(rec)
    model.deleteLater()
    return out


DOC1 = {"Stick": {"claim": {"axes": [1, 2, 5, 6], "buttons": [1, 3, 9, 8], "hats": [1, 2, 3],
                            "friendly": {"axis:2": "Throttle", "button:8": "Fire"}}}}
CLAIMED = {
    "walk": [
        {"op": "world", "doc": DOC1, "device": {"axis_ids": [1, 2, 3, 6], "button_count": 8, "hat_count": 2},
         "present": True, "mapping": [["axis", 1, "Mapped X"], ["button", 1, "Trigger"], ["axis", 6, None],
                                      ["button", 9, "Nine"], ["hat", 1, ""]]},
        {"op": "guid", "value": "unknown"},
        {"op": "guid", "value": "{11111111-2222-3333-4444-555555555555}"},
        {"op": "name", "value": "Stick"},
        {"op": "name", "value": "Stick"},
        {"op": "guid", "value": "{11111111-2222-3333-4444-555555555555}"},
        {"op": "mode", "value": "Combat"},
        {"op": "mode", "value": ""},
        {"op": "mode", "value": "Default"},
        {"op": "item"},
        {"op": "name", "value": "Nobody"},
        {"op": "item"},
        {"op": "name", "value": "Stick"},
        {"op": "world", "doc": DOC1, "device": {"axis_ids": [1, 2, 3, 6], "button_count": 8, "hat_count": 2},
         "present": False, "mapping": []},
        {"op": "devlist"},
        {"op": "guid", "value": "{99999999-2222-3333-4444-555555555555}"},
        {"op": "world", "doc": DOC1, "device": {"axis_ids": [2, 1], "button_count": 3, "hat_count": 1},
         "present": True, "mapping": [["axis", 2, "Second"]]},
        {"op": "devlist"},
        {"op": "devlist"},
        {"op": "reload"},
        {"op": "guid", "value": ""},
        {"op": "guid", "value": "UNKNOWN"},
    ],
}
claimed_golden = {name: run_claimed(steps) for name, steps in CLAIMED.items()}

# ---- DeviceLiveState ----

ls = _load("live_input", "frozen_live_input.py")
from gremlin.ui import rust_install as ri  # noqa: E402

W: dict = {"devices": {}, "running": False, "held": False, "state": [], "runtime": False, "resolve": {}}
ls.threads.assert_main = lambda *a, **k: None
ls.InputModuleRuntime = lambda: SimpleNamespace(event=_Sig())
ls.event_handler = SimpleNamespace(EventListener=lambda: SimpleNamespace(device_change_event=_Sig()))
ls.DeviceLiveState._gremlin_running = lambda self: W["running"]
ls.shared_state = SimpleNamespace(runtime_active=lambda: W["runtime"])


def _live_info(guid):
    spec = W["devices"].get(guid)
    if spec is None:
        raise RuntimeError("no such device")
    ids = spec["axis_ids"]

    class _Map(list):
        pass

    return SimpleNamespace(
        axis_count=spec["axis_count"],
        axis_map=[SimpleNamespace(axis_index=i) for i in ids],
        axis_lookup={int(k): v for k, v in spec["lookup"].items()},
        button_count=spec["buttons"],
        hat_count=spec["hats"],
    )


ls.hardware = SimpleNamespace(device_info=_live_info)


def _vjoy_state(vid, hats=False):
    out = {}
    for kind, ident, value, hx, hy in W["state"]:
        out[(kind, ident)] = SimpleNamespace(value=(hx, hy)) if kind == "hat" else value
    return out


ls.output = SimpleNamespace(vjoy_held=lambda vid: W["held"], vjoy_state=_vjoy_state)


def _resolve(self):
    self._vjoy_id = W["resolve"].get(f"{self._device_name}|{self._guid}", 0)


ls.DeviceLiveState._resolve_vjoy = _resolve


def live_raw_event(spec):
    g = spec["guid"]
    guid = _uuid.UUID(g["uuid"]) if "uuid" in g else (SimpleNamespace(uuid=_uuid.UUID(g["nested"])) if "nested" in g else g["str"])
    ident = spec["identifier"]
    value = spec.get("value")
    if value == "BAD":
        value = object()
    return SimpleNamespace(
        device_guid=guid,
        event_type=KIND[spec["kind"]],
        identifier=ident,
        value=tuple(value) if isinstance(value, list) else value,
        raw_value=spec.get("raw_value"),
        is_pressed=spec.get("pressed", False),
    )


def live_snapshot(live, emitted):
    n = 14
    return {
        "emitted": list(emitted),
        "flush": bool(live._timer.isActive()),
        "poll": bool(live._poll.isActive()),
        "stamp": live._stamp,
        "locked": bool(live.property("locked")),
        "driven": bool(live.property("driven")),
        "guid": live._guid,
        "device_name": live._device_name,
        "live": bool(live._live_while_active),
        "kinds": [live.kindAt(i) for i in range(-1, n)],
        "values": [live.valueAt(i) for i in range(-1, n)],
        "hat_x": [live.hatXAt(i) for i in range(-1, n)],
        "hat_y": [live.hatYAt(i) for i in range(-1, n)],
    }


def run_live(steps):
    live = ls.DeviceLiveState()
    emitted: list[str] = []
    seen_at: list = []

    def tell(name):
        emitted.append(name)
        seen_at.append(
            [name, live._guid, live._stamp, bool(live.property("driven")),
             [live.valueAt(i) for i in range(8)], live._poll.isActive()]
        )

    for name in ("guid", "deviceName", "liveWhileActive", "stamp", "locked", "driven"):
        getattr(live, f"{name}Changed").connect(lambda name=name: tell(name))
    out = [{"op": "start", "locked": bool(live.property("locked")), "after": live_snapshot(live, [])}]
    for step in steps:
        emitted.clear()
        seen_at.clear()
        op = step["op"]
        rec = {"op": op}
        if op == "world":
            W.update(running=step["running"], held=step["held"], state=step["state"],
                     runtime=step["runtime"], resolve=step["resolve"])
            W["devices"] = {g: dict(v) for g, v in step["devices"].items()}
            rec.update({k: step[k] for k in ("running", "held", "state", "runtime", "resolve", "devices")})
        elif op in ("set_guid", "devlist"):
            wanted = step["value"] if op == "set_guid" else live._wanted
            if op == "set_guid":
                live._set_guid(step["value"])
                rec["value"] = step["value"]
            else:
                live._device_list_changed()
            spec = W["devices"].get(wanted)
            if spec is not None:
                ids = spec["axis_ids"]
                rec["device"] = {
                    "axis_count": spec["axis_count"],
                    "axis_ids": [ids[i] if i < len(ids) else i + 1 for i in range(spec["axis_count"])],
                    "lookup": [[int(k), v] for k, v in spec["lookup"].items()],
                    "button_count": spec["buttons"],
                    "hat_count": spec["hats"],
                    "uuid": ls._extract_uuid(wanted),
                }
        elif op == "set_name":
            live._set_device_name(step["value"])
            rec["value"] = step["value"]
        elif op == "set_live":
            live._set_live_while_active(step["value"])
            rec["value"] = step["value"]
        elif op == "set_locked":
            live._set_locked(step["value"])
            rec["value"] = step["value"]
        elif op == "event":
            event = live_raw_event(step["e"])
            try:
                live._on_event(event)
            except Exception as e:  # what the Python slot raised
                rec["raised"] = f"{type(e).__name__}: {e}"
            rec["event"] = list(ri.live_event_args(event))
        elif op == "flush":
            live._timer.stop()
            live._flush_axes()
        elif op == "poll":
            live._poll_output()
        elif op == "run":
            live._on_run_started(True, "")
        rec["after"] = live_snapshot(live, emitted)
        rec["after"]["at"] = [list(x) for x in seen_at]
        out.append(rec)
    live._poll.stop()
    live.deleteLater()
    return out


G1 = "{11111111-2222-3333-4444-555555555555}"
G2 = "{22222222-2222-3333-4444-555555555555}"
D1 = {"axis_count": 3, "axis_ids": [1, 2, 3], "lookup": {7: 2}, "buttons": 4, "hats": 2}
D2 = {"axis_count": 4, "axis_ids": [5, 6], "lookup": {9: 4, 8: 99}, "buttons": 2, "hats": 1}


def world(**kw):
    base = {"op": "world", "running": False, "held": False, "state": [], "runtime": False,
            "resolve": {}, "devices": {G1: D1, G2: D2}}
    base.update(kw)
    return base


def ev(guid, kind, ident, **kw):
    return {"op": "event", "e": {"guid": guid, "kind": kind, "identifier": ident, **kw}}


U1 = {"uuid": "11111111-2222-3333-4444-555555555555"}
N1 = {"nested": "11111111-2222-3333-4444-555555555555"}
S1 = {"str": G1}
S1b = {"str": "{11111111222233334444555555555555}"}
SX = {"str": G2}
LIVE = {
    "input": [
        world(),
        {"op": "set_guid", "value": G1},
        ev(S1, "axis", 1, value=0.5),
        ev(U1, "axis", 2, value=40000),
        ev(N1, "axis", 7, value=None, raw_value=-3.0),
        ev(S1, "axis", 9, value=0.5),
        ev(S1, "axis", 3, value=None, raw_value=0.25),
        ev(S1, "axis", 3, value="BAD"),
        ev(S1, "axis", "BAD", value=0.1),
        {"op": "flush"},
        ev(S1b, "button", 1, pressed=True),
        ev(S1, "button", 4, pressed=True),
        ev(S1, "button", 5, pressed=True),
        ev(S1, "button", 0, pressed=True),
        ev(S1, "button", 1, pressed=False),
        ev(S1, "hat", 1, value=[1, 0]),
        ev(S1, "hat", 2, value=[-1, 1]),
        ev(S1, "hat", 1, value=[0, 0]),
        ev(S1, "hat", 3, value=[1, 1]),
        ev(S1, "hat", 2, value=None),
        ev(S1, "other", 1),
        ev(S1, "button", "2", pressed=True),
        ev(S1, "button", None, pressed=True),
        ev(S1, "button", 2.0, pressed=True),
        ev(S1, "button", 99.0, pressed=True),
        ev(S1, "button", True, pressed=True),
        ev(S1, "hat", "1", value=[1, 0]),
        ev(S1, "hat", 4.0, value=[1, 0]),
        ev(S1, "hat", 1.0, value=[1, 0]),
        ev(S1, "hat", 2.5, value=[1, 0]),
        ev(S1, "axis", 1.0, value=0.5),
        ev(SX, "button", 1, pressed=True),
        {"op": "world", **{k: v for k, v in world(runtime=True).items() if k != "op"}},
        ev(S1, "button", 2, pressed=True),
        {"op": "run"},
        {"op": "world", **{k: v for k, v in world(runtime=False).items() if k != "op"}},
        {"op": "run"},
        ev(S1, "button", 2, pressed=True),
        {"op": "set_locked", "value": True},
        ev(S1, "button", 3, pressed=True),
        {"op": "set_locked", "value": True},
        {"op": "set_locked", "value": False},
        ev(S1, "axis", 1, value=0.75),
        {"op": "flush"},
        {"op": "set_locked", "value": True},
        ev(S1, "axis", 1, value=0.1),
        {"op": "flush"},
        {"op": "set_live", "value": True},
        ev(S1, "button", 3, pressed=True),
        {"op": "set_live", "value": False},
        {"op": "set_guid", "value": G2},
        ev(SX, "axis", 9, value=0.9),
        ev(SX, "axis", 8, value=0.9),
        ev(SX, "axis", 5, value=0.9),
        ev(SX, "axis", 6, value=0.9),
    ],
    "output": [
        world(resolve={"vJoy 1|11111111-2222-3333-4444-555555555555": 1}),
        {"op": "set_live", "value": True},
        {"op": "set_guid", "value": G1},
        {"op": "set_name", "value": "vJoy 1"},
        {"op": "poll"},
        world(running=True, resolve={"vJoy 1|11111111-2222-3333-4444-555555555555": 1}),
        {"op": "poll"},
        world(running=True, held=True, resolve={"vJoy 1|11111111-2222-3333-4444-555555555555": 1},
              state=[["axis", 1, 0.5, 0, 0], ["axis", 3, -1.0, 0, 0], ["button", 1, 1.0, 0, 0],
                     ["button", 4, 0.0, 0, 0], ["hat", 1, 0.0, 1, 0], ["hat", 2, 0.0, 0, -1]]),
        {"op": "poll"},
        {"op": "poll"},
        world(running=True, held=True, resolve={"vJoy 1|11111111-2222-3333-4444-555555555555": 1},
              state=[["axis", 1, 0.5005, 0, 0], ["axis", 3, -1.0, 0, 0], ["button", 1, 1.0, 0, 0],
                     ["hat", 1, 0.0, 1, 0]]),
        {"op": "poll"},
        world(running=True, held=True, resolve={"vJoy 1|11111111-2222-3333-4444-555555555555": 1},
              state=[["axis", 2, 0.5, 0, 0], ["hat", 1, 0.0, 0, 0]]),
        {"op": "poll"},
        ev(S1, "button", 1, pressed=True),
        world(running=False, held=True, resolve={}),
        {"op": "poll"},
        {"op": "set_name", "value": "Stick"},
        {"op": "set_live", "value": False},
        {"op": "set_live", "value": False},
        {"op": "poll"},
    ],
    "unplugged": [
        world(devices={}),
        {"op": "set_guid", "value": G1},
        {"op": "devlist"},
        world(),
        {"op": "devlist"},
        {"op": "devlist"},
        {"op": "set_guid", "value": G1},
        {"op": "set_guid", "value": "00000000-0000-0000-0000-000000000000"},
        {"op": "devlist"},
        {"op": "set_guid", "value": G2},
        {"op": "set_guid", "value": "unknown"},
        {"op": "set_guid", "value": "device {AAAAAAAA-0000-0000-0000-000000000000} here"},
        world(devices={"device {AAAAAAAA-0000-0000-0000-000000000000} here": D1}),
        {"op": "devlist"},
        {"op": "set_guid", "value": ""},
        {"op": "set_name", "value": "x"},
        {"op": "set_name", "value": "x"},
    ],
}
live_golden = {name: run_live(steps) for name, steps in LIVE.items()}
extract_cases = {
    text: ls._extract_uuid(text)
    for text in [
        "{11111111-2222-3333-4444-555555555555}",
        "  {ABCDEF12-2222-3333-4444-555555555555} ",
        "device {AAAAAAAA-0000-0000-0000-000000000000} here",
        "unknown",
        "",
        "{plain}",
        "NOT-A-GUID",
        "xxxxxxxx-2222-3333-4444-555555555555",
        "1111111-2222-3333-4444-555555555555",
        "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeeeee",
    ]
}
axis_scale = {str(v): None for v in []}

guid_keys = {
    text: guid_key(text)
    for text in [
        "{AAAA1111-0000-0000-0000-000000000001}",
        "  {aaaa1111-0000-0000-0000-000000000001} ",
        "AaBb-CcDd",
        "{{x}}",
        "",
        "a-b-c",
        "İ-X",
    ]
}

out = {
    "pair_live": pair_live,
    "devices": device_golden,
    "mapped": mapped_golden,
    "guid_keys": guid_keys,
    "viewer": viewer_golden,
    "claimed": claimed_golden,
    "live_state": live_golden,
    "extract_uuid": extract_cases,
    "probes": {
        "axis": PROBES_AXIS,
        "button": PROBES_BUTTON,
        "hat": PROBES_HAT,
        "vjoy": [[g, i] for g, i in PROBES_VJOY],
    },
}
(_HERE / "golden.json").write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")
print("wrote", _HERE / "golden.json", {k: len(v) for k, v in pair_live.items()})
