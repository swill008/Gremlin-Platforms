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


def _load(name: str, file: str):
    spec = importlib.util.spec_from_file_location(f"gremlin.ui.{name}", _HERE / file)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[f"gremlin.ui.{name}"] = mod
    spec.loader.exec_module(mod)
    return mod


pl = _load("pair_live", "frozen_pair_live.py")
mp = _load("module_pairing", "frozen_module_pairing.py")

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


def run_scenario(steps):
    live = pl.PairLiveThrottle()
    emitted: list[str] = []
    live.stampChanged.connect(lambda: emitted.append("stamp"))
    live.axisStampChanged.connect(lambda: emitted.append("axis"))
    live.buttonStampChanged.connect(lambda: emitted.append("button"))
    live.hatStampChanged.connect(lambda: emitted.append("hat"))
    out = []
    for step in steps:
        emitted.clear()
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
    "probes": {
        "axis": PROBES_AXIS,
        "button": PROBES_BUTTON,
        "hat": PROBES_HAT,
        "vjoy": [[g, i] for g, i in PROBES_VJOY],
    },
}
(_HERE / "golden.json").write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")
print("wrote", _HERE / "golden.json", {k: len(v) for k, v in pair_live.items()})
