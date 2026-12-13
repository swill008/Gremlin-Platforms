# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust parity tests of the "Rust unit tests only" files (PARITY2):
threads, windows_event_hook, device_helpers, process_monitor, trace_targets.

python test/golden_files/make_parity2_expected.py <repo root> test/golden_files/parity2_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Imports only gremlin.threads, windows_event_hook, device_helpers, process_monitor and (with
faked profile/usages/wiring neighbours) trace_targets; never the program. Where PySide6/win32 are not installed the imports are
stubbed (the helpers use none of them for these functions).
"""
import json
import logging
import os
import sys
import tempfile

root, out = sys.argv[1], sys.argv[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="parity_up_")
sys.path.insert(0, root)

import gremlin.windows_event_hook as _hooks

# No keyboard or mouse hook, whatever the modules start on import.
_hooks.enabled = False

import types
import uuid as _uuid

if "dill" not in sys.modules:
    try:
        import dill  # noqa: F401
    except ImportError:
        # Only the two built-in ids gremlin.modules.ids reads from dill.
        _d = types.ModuleType("dill")
        _d.UUID_Keyboard = _uuid.UUID("6f1d2b61-d5a0-11cf-bfc7-444553540000")
        _d.UUID_LogicalDevice = _uuid.UUID("f0af472f-8e17-493b-a1eb-7333ee8543f2")
        sys.modules["dill"] = _d
        _v = types.ModuleType("vigem")
        _v.__path__ = []
        _vi = types.ModuleType("vigem.ids")
        _vi.XBOX_TAB_GUID = "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60"
        sys.modules["vigem"], sys.modules["vigem.ids"] = _v, _vi

try:
    import win32api  # noqa: F401
    import PySide6  # noqa: F401
except ImportError:
    import importlib.abc, importlib.machinery
    from unittest.mock import MagicMock

    class _Stub(importlib.abc.MetaPathFinder, importlib.abc.Loader):
        def find_spec(self, name, path, target=None):
            if name.split(".")[0] in ("win32api", "win32con", "win32gui", "win32process",
                                      "pywintypes", "PySide6", "dill", "win32com"):
                return importlib.machinery.ModuleSpec(name, self, is_package=True)

        def create_module(self, spec):
            m = MagicMock()
            m.__path__ = []
            m.__name__ = spec.name
            m.__spec__ = spec
            return m

        def exec_module(self, m):
            pass

    sys.meta_path.insert(0, _Stub())


import ctypes
import ntpath
import threading
import time
import uuid

logging.disable(logging.CRITICAL)

OUT = {}

# ---------------------------------------------------------------- threads.py
from gremlin import threads


def _threads_scenario(kinds, timeout):
    """kinds: [(name, kind)]; returns (running before, left after shutdown)."""
    release = threading.Event()
    started = []
    for name, kind in kinds:
        own = threading.Event()
        if kind == "stops":
            t = threads.start(name, own.wait, 30, stop=own.set)
        elif kind == "stubborn":
            t = threads.start(name, release.wait, 30)
        elif kind == "stop_noop":
            t = threads.start(name, release.wait, 30, stop=lambda: None)
        elif kind == "stop_raises":
            def boom():
                raise RuntimeError("no")
            t = threads.start(name, release.wait, 30, stop=boom)
        elif kind == "self_ending":
            t = threads.start(name, lambda: None)
            t.join(5)
        started.append(t)
    before = threads.running()
    left = threads.shutdown(timeout)
    release.set()
    for t in started:
        t.join(5)
    assert threads.running() == []
    return before, left


_T_SCEN = [
    {"name": "listed_sorted", "timeout": 0.3,
     "threads": [["zeta", "stops"], ["Alpha", "stops"], ["beta", "stops"], ["\u00e9mile", "stops"],
                 ["10", "stops"], ["9", "stops"], ["a b", "stops"]]},
    {"name": "who_is_left", "timeout": 0.3,
     "threads": [["loop", "stops"], ["stubborn", "stubborn"], ["noop", "stop_noop"],
                 ["raises", "stop_raises"], ["done", "self_ending"], ["Z stubborn", "stubborn"]]},
    {"name": "nothing_left", "timeout": 0.3, "threads": [["a", "stops"], ["b", "self_ending"]]},
    {"name": "empty", "timeout": 0.3, "threads": []},
]
for sc in _T_SCEN:
    before, left = _threads_scenario(sc["threads"], sc["timeout"])
    sc["running_before"] = before
    sc["left"] = left
OUT["threads"] = {
    "prefix": threads.PREFIX,
    "scenarios": _T_SCEN,
    # shutdown's warning line for each time limit (f"{timeout:.0f}"), names as given
    "still_running": [
        {"timeout": t, "text": f"Still running after {t:.0f} s: a, b"}
        for t in (0.0, 0.4, 0.5, 0.6, 1.0, 1.5, 2.0, 2.5, 3.5, 10.0, 0.25)
    ],
}

# --------------------------------------------------- windows_event_hook.py
from gremlin import windows_event_hook as weh
from gremlin.types import MouseButton

_keys, _mice = [], []
weh.g_keyboard_callbacks[:] = [_keys.append]
weh.g_mouse_callbacks[:] = [_mice.append]


class _FakeHook:
    asked = 0

    def rehook_soon(self):
        _FakeHook.asked += 1


weh.KeyboardHook = lambda: _FakeHook()
weh._tick_count = lambda: 1000  # never slow here: the late-key rule runs in the hook callback

KEY_CASES = []
for n_code in (0, 3, -1):
    for w_param in (0x0100, 0x0101, 0x0104, 0x0105, 0x0200):
        for scan in (0, 0x1E, 0x1E1, 541, 0x138):
            for flags in (0, 1, 0x10, 0x11, 0x80):
                for extra in (0, 0x47524D4C, 5):
                    if scan not in (0x1E,) and (flags not in (0, 0x11) or extra == 5):
                        continue
                    if n_code == 3 and (w_param not in (0x0100, 0x0101) or scan != 0x1E):
                        continue
                    KEY_CASES.append((n_code, w_param, scan, flags, extra))
key_out = []
for n_code, w_param, scan, flags, extra in KEY_CASES:
    msg = weh.KBDLLHOOKSTRUCT(0, scan, flags, 1000, extra)
    _keys.clear()
    weh._keyboard_event(n_code, w_param, ctypes.addressof(msg))
    e = _keys[0] if _keys else None
    key_out.append({
        "n_code": n_code, "w_param": w_param, "scan": scan, "flags": flags, "extra": extra,
        "event": None if e is None else {
            "scan_code": e.scan_code, "is_extended": e.is_extended, "is_pressed": e.is_pressed,
            "is_injected": e.is_injected, "is_own": e.is_own},
    })

MOUSE_CASES = []
W = {"move": 0x0200, "ldown": 0x0201, "lup": 0x0202, "rdown": 0x0204, "rup": 0x0205,
     "mdown": 0x0207, "mup": 0x0208, "wheel": 0x020A, "xdown": 0x020B, "xup": 0x020C,
     "unknown": 0x0203, "dbl": 0x0203}
DATA = {
    "plain": 0, "x1": 0x0001 << 16, "x2": 0x0002 << 16, "x_both": 0x0003 << 16,
    "x_low": 0x0001, "up120": 120 << 16, "down": 65416 << 16, "other_wheel": 240 << 16,
    "up120_low": (120 << 16) | 7, "all": 0xFFFFFFFF,
}
for n_code in (0, 1, -1):
    for wname, w in W.items():
        for dname, d in DATA.items():
            if n_code != 0 and not (wname in ("ldown", "wheel", "move") and dname in ("plain", "up120")):
                continue
            MOUSE_CASES.append((n_code, w, d))
mouse_out = []
for n_code, w, d in MOUSE_CASES:
    msg = weh.MSLLHOOKSTRUCT(weh.wintypes.POINT(5, 6), d, 0, 1000, 0)
    _mice.clear()
    weh._mouse_event(n_code, w, ctypes.addressof(msg))
    e = _mice[0] if _mice else None
    mouse_out.append({
        "n_code": n_code, "w_param": w, "mouse_data": d,
        "event": None if e is None else {
            "button": None if e.button_id is None else e.button_id.value,
            "is_pressed": e.is_pressed},
    })

OUT["event_hook"] = {
    "own_key_mark": weh.OWN_KEY_MARK, "slow_key_ms": weh.SLOW_KEY_MS,
    "rehook_every_ms": weh.REHOOK_EVERY_MS, "wm_rehook": weh.WM_REHOOK,
    "keys": key_out, "mouse": mouse_out,
}

# --------------------------------------------------------- device_helpers.py
from gremlin import clock, device_helpers
from gremlin.types import Event, HatDirection, InputType

_now = [0.0]
clock.monotonic = lambda: _now[0]
G1 = "11111111-2222-3333-4444-555555555555"
G2 = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"
_hat = {n: getattr(HatDirection, n) for n in
        ("Center", "North", "NorthEast", "East", "SouthEast", "South", "SouthWest", "West", "NorthWest")}


def _ev(step):
    kind = step["kind"]
    g = uuid.UUID(step["guid"])
    if kind == "axis":
        return Event(InputType.JoystickAxis, step["id"], g, "Default", value=step["value"])
    if kind == "button":
        return Event(InputType.JoystickButton, step["id"], g, "Default", is_pressed=step["value"])
    if kind == "hat":
        return Event(InputType.JoystickHat, step["id"], g, "Default", value=_hat[step["value"]])
    return Event(InputType.Keyboard, (step["id"], False), g, "Default", is_pressed=True)


SIG_SCRIPTS = [
    ("first_value_and_third", [
        (0.0, "axis", G1, 1, 0.0), (1.0, "axis", G1, 1, 0.3), (2.0, "axis", G1, 1, 0.5),
        (3.0, "axis", G1, 1, 0.6), (4.0, "axis", G1, 1, -0.9), (5.0, "axis", G1, 1, 0.0)]),
    ("exact_step_is_not_enough", [
        (0.0, "axis", G1, 1, 0.0), (1.0, "axis", G1, 1, 0.33), (2.0, "axis", G1, 1, 0.5),
        (3.0, "axis", G1, 1, -0.5), (4.0, "axis", G1, 1, -0.17), (5.0, "axis", G1, 1, -0.5)]),
    ("five_seconds_of_silence", [
        (0.0, "axis", G1, 1, 0.0), (1.0, "axis", G1, 1, 0.1), (6.0, "axis", G1, 1, 0.9),
        (6.5, "axis", G1, 1, -0.9), (7.0, "axis", G1, 1, 0.9),
        (12.0, "axis", G1, 1, 0.0), (12.5, "axis", G1, 1, 0.9)]),
    ("silence_is_measured_from_last_sight_not_last_hit", [
        (0.0, "axis", G1, 1, 0.0), (4.0, "axis", G1, 1, 0.1), (8.0, "axis", G1, 1, 0.2),
        (12.0, "axis", G1, 1, 0.9), (16.5, "axis", G1, 1, 0.0), (17.0, "axis", G1, 1, 0.9)]),
    ("axes_and_devices_are_separate", [
        (0.0, "axis", G1, 1, 0.0), (0.5, "axis", G1, 2, 0.9), (1.0, "axis", G2, 1, 0.9),
        (1.5, "axis", G1, 1, 0.9), (2.0, "axis", G1, 2, 0.0), (2.5, "axis", G2, 1, 0.0),
        (3.0, "axis", G2, 1, -0.5)]),
    ("buttons_hats_keys", [
        (0.0, "button", G1, 2, False), (0.5, "button", G1, 2, True),
        (1.0, "hat", G1, 1, "Center"), (1.5, "hat", G1, 1, "North"), (2.0, "hat", G1, 1, "NorthWest"),
        (2.5, "hat", G1, 1, "Center"), (3.0, "key", G1, 30, True)]),
]
sig_out = []
for name, steps in SIG_SCRIPTS:
    device_helpers.JoystickInputSignificant().reset()
    rec = []
    for t, kind, g, i, v in steps:
        _now[0] = t
        step = {"kind": kind, "guid": g, "id": i, "value": v}
        got = device_helpers.JoystickInputSignificant().should_process(_ev(step))
        rec.append({"t": t, **step, "expect": got})
    sig_out.append({"name": name, "steps": rec})

TRACKERS = [
    ("typical", 0.0, 0.1, 0.0, [(0.5, 0.05), (1.0, 0.2), (1.5, 0.25), (2.0, 0.9), (3.0, 1.0), (4.0, 1.0),
                                (5.0, 0.99), (6.0, -0.2), (7.0, -0.1)]),
    ("with_interval", 0.0, 0.2, 1.0, [(0.5, 0.5), (1.0, 0.5), (1.5, 0.6), (2.0, 0.71), (3.0, 0.2),
                                      (4.0, 0.3), (4.5, 0.5), (5.0, 0.5)]),
    ("extrema_and_crossings", -1.0, 0.5, 100.0, [(1.0, -1.0), (2.0, -0.5), (3.0, -1.0), (4.0, 0.0),
                                                 (5.0, 1.0), (6.0, 1.0), (7.0, 0.5), (8.0, -0.5)]),
    ("boundaries", 0.5, 0.25, 2.0, [(1.0, 0.75), (2.0, 0.75), (2.0, 0.75), (4.0, 0.5), (6.0, 0.25),
                                    (8.0, 0.0), (10.0, 0.25)]),
]
trk_out = []
for name, initial, change, interval, steps in TRACKERS:
    _now[0] = 0.0
    tr = device_helpers.AxisChangeSignificanceTracker(initial, change, interval, True)
    rec = []
    for t, v in steps:
        _now[0] = t
        rec.append({"t": t, "value": v, "expect": tr.is_significant_change(v)})
    trk_out.append({"name": name, "initial": initial, "min_change": change,
                    "min_interval": interval, "steps": rec})
OUT["significance"] = {"scripts": sig_out, "trackers": trk_out}

# ------------------------------------------------------- process_monitor.py
import win32com.client

import gremlin.process_monitor as pm

PROCS = [
    "C:\\b\\x.exe", "C:/a/y.exe", "C:\\b\\.\\x.exe", "C:\\b\\x.exe", "c:\\B\\x.exe",
    "C:\\Games\\..\\Games\\g.exe", "\\\\server\\share\\p.exe", "C:\\a\\\\b.exe",
    "D:/Prog Files/z.exe", "C:\\T\u00ebst\\\u00e9.exe", "C:\\\u65e5\u672c\\a.exe", "C:\\Zed\\a.exe",
    "C:\\a\\b\\..\\..\\c.exe", "C:\\X\\", "e:\\Z.EXE", "E:\\z.exe",
]


class _Props:
    def __init__(self, v):
        self.v = v

    def __call__(self, name):
        return types.SimpleNamespace(Value=self.v)


class _Wmi:
    def InstancesOf(self, _):
        return [types.SimpleNamespace(Properties_=_Props(p)) for p in PROCS + [None]]


win32com.client.GetObject = lambda _: _Wmi()
OUT["process_list"] = {"input": PROCS, "output": pm.list_current_processes()}

# ------------------------------------------------------- trace_targets.py
fake_state = types.ModuleType("gremlin.shared_state")
fake_state.current_profile = None
fake_wiring = types.ModuleType("gremlin.modules.wiring")
fake_wiring.dest_label = lambda action, short=False: action.label
sys.modules["gremlin.shared_state"] = fake_state
sys.modules["gremlin.modules.wiring"] = fake_wiring
import gremlin
import gremlin.modules
gremlin.shared_state = fake_state
gremlin.modules.wiring = fake_wiring
from gremlin import trace_targets


class _Act:
    def __init__(self, tag, label="", kids=()):
        self.tag, self.label, self._kids = tag, label, list(kids)

    def get_actions(self):
        return (self._kids, None)


TT_ACTIONS = {
    "v1": ("map-to-vjoy", "vJoy 1 B1"), "v2": ("map-to-vjoy", "vJoy 2 X"),
    "v3": ("map-to-vjoy", "vJoy 3 Hat 1"), "v1b": ("map-to-vjoy", "vJoy 1 B1"),
    "empty": ("map-to-vjoy", ""), "x1": ("map-to-xbox", "Xbox A"), "t1": ("tempo", "tempo"),
    "u\u00e9": ("map-to-vjoy", "vJoy 4 \u00dfx"),
}
TT_ROOTS = {"r1": ["v1", "v2"], "r2": ["v1b", "v3"], "r3": ["empty", "x1"], "r4": ["x1"],
            "r5": ["u\u00e9", "v1"], "r6": []}
D1, D2, D3 = "7e570001-0001-7e57-7e57-000000000001", "11111111-2222-3333-4444-555555555555", \
    "99999999-0000-0000-0000-000000000009"
TT_INPUTS = [
    {"device": D1, "type": "axis", "id": 1, "mode": "Default", "roots": ["r1"]},
    {"device": D1, "type": "axis", "id": 1, "mode": "Other", "roots": ["r2", "r1"]},
    {"device": D1, "type": "button", "id": 2, "mode": "Default", "roots": ["r3"]},
    {"device": D1, "type": "button", "id": 3, "mode": "Default", "roots": ["r4", "r6"]},
    {"device": D1, "type": "hat", "id": 1, "mode": "Default", "roots": ["r5"]},
    {"device": D1, "type": "axis", "id": 7, "mode": "Default", "roots": ["r1"]},
    {"device": D1, "type": "keyboard", "id": 30, "mode": "Default", "roots": ["r1"]},
    {"device": D1, "type": "mouse", "id": 1, "mode": "Default", "roots": ["r1"]},
    {"device": D1, "type": "axis", "id": "x", "mode": "Default", "roots": ["r1"]},
    {"device": D1, "type": "axis", "id": 8, "mode": "Default", "roots": []},
    {"device": D2, "type": "button", "id": 1, "mode": "Default", "roots": ["r2"]},
]
_T = {"axis": InputType.JoystickAxis, "button": InputType.JoystickButton, "hat": InputType.JoystickHat,
      "keyboard": InputType.Keyboard, "mouse": InputType.Mouse}


class _Seq:
    def __init__(self, root):
        self.root_action = root


class _Item:
    def __init__(self, spec):
        self.input_type = _T[spec["type"]]
        self.input_id = spec["id"]
        self.action_sequences = [
            _Seq(_Act("root", "", [_Act(*TT_ACTIONS[a]) for a in TT_ROOTS[r]])) for r in spec["roots"]
        ]


class _Profile:
    inputs = {}


for spec in TT_INPUTS:
    _Profile.inputs.setdefault(uuid.UUID(spec["device"]), []).append(_Item(spec))
fake_state.current_profile = _Profile
queries = []
for d in (D1, D2, D3):
    got = trace_targets.targets(uuid.UUID(d))
    queries.append({"device": d, "expect": sorted([k[0], k[1], v] for k, v in got.items())})
OUT["trace_targets"] = {
    "actions": {k: {"tag": v[0], "label": v[1]} for k, v in TT_ACTIONS.items()},
    "roots": TT_ROOTS, "inputs": TT_INPUTS, "queries": queries,
}

with open(out, "w", encoding="utf-8") as f:
    json.dump(OUT, f, ensure_ascii=False, indent=1)
    f.write("\n")
print("wrote", out, {k: len(json.dumps(v)) for k, v in OUT.items()})
