# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Input Monitor capture (J2W5-FEED-OWNER).

python test/golden_files/make_input_monitor_expected.py <repo root> test/golden_files/input_monitor_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Drives the real `gremlin.input_monitor` (record, entries, version, clear, the name and value
texts) over real `gremlin.types.Event`s, with its clock and time module replaced by fakes the
script sets (so the stamps and the axis timing are exact), the alias owner and the key-name
table replaced by fixed tables, and `dest_label` by the action's own text. Records the state
after every step. A stamp is written as <T>."""

import json
import os
import pathlib
import sys
import tempfile
import types as pytypes
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="inputmon-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import input_monitor as im  # noqa: E402
from gremlin import common, device_aliases  # noqa: E402
from gremlin.types import Event, HatDirection, InputType  # noqa: E402
import dill  # noqa: E402

TIME = {"now": 0.0, "mono": 0.0}
im.clock = pytypes.SimpleNamespace(monotonic=lambda: TIME["mono"], now=lambda: TIME["now"])
im.time = pytypes.SimpleNamespace(strftime=lambda fmt: "12:34:56", time=lambda: TIME["now"])

ALIASES = {
    "11111111-2222-3333-4444-555555555555": "Throttle (Left)",
    "22222222-2222-3333-4444-555555555555": "",
}
device_aliases.shown_name = lambda guid: ALIASES.get(str(guid))
common.key_from_code = lambda scan, ext: pytypes.SimpleNamespace(
    name={(30, False): "A", (28, True): "Enter (numpad)"}.get((scan, ext), "")
)
# gremlin.modules.wiring reads the settings (the Rust owner) when imported: a stand-in module.
sys.modules["gremlin.modules.wiring"] = pytypes.SimpleNamespace(
    dest_label=lambda action, short=False: getattr(action, "dest", "")
)

GUIDS = {
    "keyboard": str(dill.UUID_Keyboard),
    "virtual": str(dill.UUID_Virtual),
    "osc": "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
    "alias": "11111111-2222-3333-4444-555555555555",
    "empty_alias": "22222222-2222-3333-4444-555555555555",
    "unknown": "99999999-2222-3333-4444-555555555555",
}
HATS = {h.name: h for h in HatDirection}


def build_event(spec):
    kind = spec["type"]
    guid = uuid.UUID(GUIDS[spec["device"]])
    mode = spec.get("mode", "Default")
    if kind == "axis":
        return Event(InputType.JoystickAxis, spec["id"], guid, mode, value=float(spec["value"]))
    if kind == "button":
        return Event(InputType.JoystickButton, spec["id"], guid, mode, is_pressed=spec["pressed"])
    if kind == "key":
        return Event(InputType.Keyboard, (spec["scan"], spec["ext"]), guid, mode, is_pressed=spec["pressed"])
    if kind == "hat":
        return Event(InputType.JoystickHat, spec["id"], guid, mode, value=HATS[spec["hat"]])
    if kind == "virtual":
        return Event(InputType.VirtualButton, spec["id"], guid, mode, is_pressed=spec["pressed"])
    if kind == "mouse":
        return Event(InputType.Mouse, spec["id"], guid, mode, is_pressed=spec["pressed"])
    raise ValueError(kind)


class FakeAction:
    def __init__(self, name, dest):
        self.name = name
        self.dest = dest


def build_callback(spec):
    if spec["kind"] == "script":
        return lambda *a: None
    actions = [FakeAction(a["name"], a["dest"]) for a in spec["actions"]]
    root = pytypes.SimpleNamespace(get_actions=lambda: (actions, None))

    class CB:
        _binding = pytypes.SimpleNamespace(root_action=root)

    return CB()


def kind_of(entry):
    return entry[0]


def snap():
    entries = im.entries()
    return [[k, t.replace("12:34:56", "<T>", 1)] for k, t in entries]


results = []


def step(spec):
    op = spec["op"]
    extra = {}
    if "mono" in spec:
        TIME["mono"] = spec["mono"]
    if "now" in spec:
        TIME["now"] = spec["now"]
    if op == "enable":
        im.set_enabled(spec["on"])
    elif op == "record":
        im.record(build_event(spec["event"]), [build_callback(c) for c in spec.get("callbacks", [])], spec.get("paused", False))
    elif op == "clear":
        im.clear()
    elif op == "version":
        pass
    elif op == "entries":
        extra["entries"] = snap()
    state = {"enabled": im.enabled(), "version": im.version()}
    results.append({"step": spec, "state": state, **extra})


def ev(type_, device, **kw):
    return {"type": type_, "device": device, **kw}


B = [{"kind": "binding", "actions": [{"name": "Map to vJoy", "dest": "vJoy 1 · Button 3"}, {"name": "Tempo", "dest": ""}]}]
script = [
    {"op": "enable", "on": True},
    {"op": "record", "now": 1700000000.123, "mono": 1000.0, "event": ev("button", "alias", id=3, pressed=True), "callbacks": B},
    {"op": "record", "now": 1700000000.9996, "mono": 1000.01, "event": ev("button", "alias", id=3, pressed=False), "callbacks": [{"kind": "script"}]},
    {"op": "record", "now": 1700000001.001, "mono": 1000.02, "event": ev("button", "unknown", id=4, pressed=True), "callbacks": []},
    {"op": "record", "now": 1700000001.002, "mono": 1000.03, "event": ev("button", "unknown", id=4, pressed=True), "callbacks": [], "paused": True},
    {"op": "record", "now": 1700000001.003, "mono": 1000.04, "event": ev("button", "empty_alias", id=1, pressed=True), "callbacks": [{"kind": "binding", "actions": []}]},
    {"op": "record", "now": 1700000001.004, "mono": 1000.05, "event": ev("key", "keyboard", scan=30, ext=False, pressed=True), "callbacks": [{"kind": "script"}, {"kind": "binding", "actions": [{"name": "Macro", "dest": ""}]}]},
    {"op": "record", "now": 1700000001.005, "mono": 1000.06, "event": ev("key", "keyboard", scan=28, ext=True, pressed=False), "callbacks": []},
    {"op": "record", "now": 1700000001.006, "mono": 1000.07, "event": ev("key", "keyboard", scan=1, ext=False, pressed=True), "callbacks": []},
    {"op": "record", "now": 1700000001.007, "mono": 1000.08, "event": ev("hat", "alias", id=1, hat="NorthEast"), "callbacks": B},
    {"op": "record", "now": 1700000001.008, "mono": 1000.09, "event": ev("virtual", "virtual", id=2, pressed=True), "callbacks": []},
    {"op": "record", "now": 1700000001.009, "mono": 1000.10, "event": ev("mouse", "keyboard", id=1, pressed=True), "callbacks": []},
    {"op": "record", "now": 1700000001.010, "mono": 1000.11, "event": ev("button", "osc", id=7, pressed=True), "callbacks": []},
    {"op": "record", "now": 1700000001.011, "mono": 1000.12, "event": ev("hat", "alias", id=2, hat="Center", mode="Other mode"), "callbacks": []},
    {"op": "entries"},
]
# axis rounding and the interval
axis_values = [0.5, -0.25, 0.0625, 0.0005, 0.0015, 0.9995, -0.0, 1.0, 0.00025, -1.0, 0.1235, 0.3125, float("nan"), float("inf"), float("-inf")]
mono = 2000.0
for i, value in enumerate(axis_values):
    mono += 0.2
    script.append({"op": "record", "now": 1700000100.0 + i * 0.25, "mono": mono, "event": ev("axis", "alias", id=1 + i % 3, value=value if value == value and abs(value) != float("inf") else str(value)), "callbacks": []})
script.append({"op": "entries"})
# several writes within the interval: the newest waits, then entries() records it
script += [
    {"op": "clear", "mono": 3000.0},
    {"op": "record", "now": 1700000200.001, "mono": 3000.5, "event": ev("axis", "alias", id=1, value=0.1), "callbacks": []},
    {"op": "record", "now": 1700000200.002, "mono": 3000.55, "event": ev("axis", "alias", id=1, value=0.2), "callbacks": []},
    {"op": "record", "now": 1700000200.003, "mono": 3000.56, "event": ev("axis", "alias", id=2, value=0.3), "callbacks": []},
    {"op": "record", "now": 1700000200.004, "mono": 3000.57, "event": ev("axis", "alias", id=2, value=0.4), "callbacks": []},
    {"op": "record", "now": 1700000200.005, "mono": 3000.58, "event": ev("axis", "alias", id=1, value=0.5), "callbacks": []},
    {"op": "version"},
    {"op": "entries", "mono": 3000.59},
    {"op": "version"},
    {"op": "record", "now": 1700000200.006, "mono": 3000.60, "event": ev("axis", "alias", id=1, value=0.6), "callbacks": []},
    {"op": "record", "now": 1700000200.007, "mono": 3000.75, "event": ev("axis", "alias", id=1, value=0.7), "callbacks": []},
    {"op": "record", "now": 1700000200.008, "mono": 3000.76, "event": ev("axis", "alias", id=1, value=0.8), "callbacks": []},
    {"op": "record", "now": 1700000200.009, "mono": 3000.90, "event": ev("axis", "alias", id=1, value=0.9), "callbacks": []},
    {"op": "entries"},
    {"op": "enable", "on": False},
    {"op": "clear"},
    {"op": "entries"},
    # a new capture just after the clock's origin: the first axis value waits (last time 0.0)
    {"op": "clear", "mono": 0.0},
    {"op": "record", "now": 1700000300.0, "mono": 0.05, "event": ev("axis", "alias", id=1, value=0.05), "callbacks": []},
    {"op": "version"},
    {"op": "entries"},
]
for spec in script:
    step(spec)

# The wrap: 5005 buttons; the newest 5000 are kept.
im.clear()
version_after_clear = im.version()
TIME["now"] = 1700000400.0
for i in range(5005):
    TIME["mono"] = 4000.0 + i
    im.record(build_event(ev("button", "alias", id=1 + i, pressed=bool(i % 2))), [], False)
kept = snap()
wrap = {"count": len(kept), "first": kept[0], "last": kept[-1], "version": im.version(), "version_after_clear": version_after_clear}
OUT.write_text(json.dumps({"results": results, "wrap": wrap}, indent=1, ensure_ascii=False), encoding="utf-8")
print("wrote", OUT)
