# ruff: noqa
# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Golden record of `gremlin/input_tester_link.py` for the Rust owner
`native/crates/os_win/src/input_tester_link.rs` (gap INPUT-TESTER-LINK).

    set USERPROFILE=%TEMP%\\tl_home
    python test/golden_files/make_input_tester_link_expected.py <repo root> <out.json>

The run drives Python's real module over a temporary folder. Its process start, window raise,
watch timer, device-change signal, HidHide trace line and every source of facts (HidHide, the
sticks, vJoy, Xbox) are replaced by recorders and fakes (fake modules in `sys.modules`); no
real program is started, no device read, no hook installed. Each scenario is a list of steps
(`ops`); after each step the file records what the call answered, the files in the tester
folder, every start, raise, hook call, trace line, hook of the device signal, armed timer and
log line since the previous step. The Rust test replays the same `ops` over its fakes.

Paths are written with `<ROOT>` for the temporary folder. The run ends with `os._exit(0)`.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import types
from pathlib import Path

if len(sys.argv) != 3:
    sys.exit("usage: make_input_tester_link_expected.py <repo root> <out.json>")
ROOT_REPO = Path(sys.argv[1]).resolve()
OUT = Path(sys.argv[2])
profile = os.environ.get("USERPROFILE", "")
if "tl_home" not in profile and not profile.lower().startswith(tempfile.gettempdir().lower()):
    sys.exit("Run with USERPROFILE set to a temporary folder.")
os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["GREMLIN_TESTS"] = "1"
sys.path.insert(0, str(ROOT_REPO))
os.chdir(ROOT_REPO)

import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False  # before any program import

import logging  # noqa: E402
import threading  # noqa: E402
import uuid  # noqa: E402
from datetime import datetime  # noqa: E402

TMP = Path(tempfile.mkdtemp(prefix="tl-gen-")).resolve()
APP = TMP / "app"
DATA = TMP / "data"
APP.mkdir()
DATA.mkdir()
EXE = APP / "Gremlin Input Tester.exe"
sys.frozen = True  # type: ignore[attr-defined]
sys.executable = str(APP / "gremlin.exe")


def norm(text: str) -> str:
    root = str(TMP)
    bare = root[2:]  # a volume path (\\Device\\HarddiskVolume3\\...) has no drive
    text = text.replace(root.replace("\\", "\\\\"), "<ROOT>").replace(root, "<ROOT>")
    return text.replace(bare.replace("\\", "\\\\"), "<ROOT2>").replace(bare, "<ROOT2>")


# --- the fakes (modules the link imports as it goes) -----------------------------------------


class Raise(Exception):
    pass


F: dict = {}  # the facts now


def fact(key, default=None):
    value = F.get(key, default)
    if value == "raise":
        raise Raise(key)
    return value


def saved(key):
    value = F.get("saved", {}).get(key)
    if value == "raise":
        raise Raise(key)
    return value


hs = types.ModuleType("gremlin.hidhide_setup")
hs.hidhide_managed = lambda: bool(fact("managed", False))
hs.saved_cloak = lambda: saved("cloak")
hs.saved_block_list = lambda: saved("block")
hs.saved_hidden = lambda: saved("hidden")


def _games():
    value = saved("games")
    return [{"path": p} for p in value] if value else []


hs.load_games = _games

hd = types.ModuleType("gremlin.hidhide_driver")
hd.read_state = lambda: fact("driver")
hd.list_hid_devices = lambda _all=False: fact("rows", [])

TRACED: list = []
hw = types.ModuleType("gremlin.hidhide_watch")
hw.last_state = lambda: F.get("watch")
hw.tester_result = lambda result: TRACED.append(json.loads(json.dumps(result)))


class Dev:
    def __init__(self, spec):
        self.spec = spec

    @property
    def name(self):
        return self.spec["name"]

    @property
    def vendor_id(self):
        if self.spec.get("bad"):
            raise Raise("bad")
        return self.spec["vid"]

    @property
    def product_id(self):
        return self.spec["pid"]

    @property
    def device_guid(self):
        return Guid(self.spec)

    @property
    def vjoy_id(self):
        if self.spec.get("bad"):
            raise Raise("bad")
        return self.spec["id"]


class Guid:
    def __init__(self, spec):
        self.spec = spec
        self.uuid = self.spec.get("uuid", "")

    def __str__(self):
        return self.spec["guid"]


def _stick_rows(dev, rows):
    if dev.spec.get("rows_raise"):
        raise Raise("rows")
    return [rows[i] for i in dev.spec.get("rows", []) if i < len(rows)]


hw._stick_rows = _stick_rows

di = types.ModuleType("gremlin.device_initialization")
di.physical_devices = lambda: [Dev(s) for s in fact("physical", [])]
di.vjoy_devices = lambda: [Dev(s) for s in fact("vjoy", [])]

im = types.ModuleType("gremlin.input_monitor")


def _device_name(uid):
    value = F.get("names", {}).get(str(uid))
    if value is None or value == "raise":
        raise Raise("name")
    return value


im.device_name = _device_name

tt = types.ModuleType("gremlin.trace_targets")


class _Targets:
    def __init__(self, texts):
        self.texts = texts

    def values(self):
        return self.texts


def _targets(uid):
    value = F.get("targets", {}).get(str(uid), [])
    if value == "raise":
        raise Raise("targets")
    return _Targets(value)


tt.targets = _targets

SIGNAL_EVENTS: list = []


class _Signal:
    def connect(self, _slot):
        if F.get("connect_fail") == "connect":
            raise Raise("connect")
        SIGNAL_EVENTS.append(True)

    def disconnect(self, _slot):
        if F.get("connect_fail") == "disconnect":
            raise Raise("disconnect")
        SIGNAL_EVENTS.append(False)


eh = types.ModuleType("gremlin.event_handler")
eh.EventListener = lambda: types.SimpleNamespace(device_change_event=_Signal())

out_mod = types.ModuleType("gremlin.modules.output")


def _plugged():
    value = F.get("xbox", {}).get("plugged", [])
    if value == "raise":
        raise Raise("plugged")
    return list(value)


def _slot(pad):
    xbox = F.get("xbox", {})
    if xbox.get("slot_raise"):
        raise Raise("slot")
    return xbox.get("slots", {}).get(str(pad))


out_mod.plugged_xbox_pads = _plugged
out_mod.xbox_slot = _slot


class _Modules(dict):
    pass


def _refresh_modules():
    out_mod._xbox_modules = _Modules({p: object() for p in F.get("xbox", {}).get("modules", [])})


util_mod = types.ModuleType("gremlin.util")
util_mod.data_folder = lambda: str(DATA)

import gremlin  # noqa: E402
import gremlin.modules  # noqa: E402

for name, module in {
    "hidhide_setup": hs,
    "hidhide_driver": hd,
    "hidhide_watch": hw,
    "device_initialization": di,
    "input_monitor": im,
    "trace_targets": tt,
    "event_handler": eh,
    "util": util_mod,
}.items():
    sys.modules[f"gremlin.{name}"] = module
    setattr(gremlin, name, module)
sys.modules["gremlin.modules.output"] = out_mod
gremlin.modules.output = out_mod  # type: ignore[attr-defined]

from gremlin import input_tester_link as link  # noqa: E402

# --- the recorders --------------------------------------------------------------------------

NOW = ["2026-01-02T03:04:05"]


class FixedDT(datetime):
    @classmethod
    def now(cls, tz=None):
        return cls.fromisoformat(NOW[0])


link.datetime = FixedDT  # type: ignore[assignment]

STARTS: list = []
RAISES: list = []
HOOK_CALLS = [0]
TIMERS: list = []
LOGS: list = []
NEXT_START = [None]
RAISER_FAIL = [False]
PROCS: list = []
HOOK_ACTION = [None]


class Proc:
    def __init__(self, pid):
        self.pid = pid
        self.code = None

    def poll(self):
        return self.code


def starter(exe, args):
    STARTS.append([norm(exe), [norm(a) for a in args]])
    mode = NEXT_START[0]
    NEXT_START[0] = None
    if mode is not None and mode.startswith("fail:"):
        raise OSError(mode[5:])
    if mode == "none":
        return None
    proc = Proc(1000 + len(PROCS) + 1)
    PROCS.append(proc)
    return proc


def raiser(pid):
    RAISES.append(pid)
    if RAISER_FAIL[0]:
        raise Raise("raise")


class FakeTimer:
    def __init__(self, name, delay, fn, args):
        self.name, self.delay, self.fn, self.args = name, delay, fn, args
        self.cancelled = False
        self.fired = False

    def cancel(self):
        # a timer that has run is not cancelled by a later cancel(), as threading.Timer
        if not self.fired:
            self.cancelled = True


def fake_timer(name, delay, fn, *args):
    t = FakeTimer(name, delay, fn, args)
    TIMERS.append(t)
    return t


link.threads.timer = fake_timer  # type: ignore[assignment]


class Capture(logging.Handler):
    def emit(self, record):
        LOGS.append([record.levelname.lower(), norm(record.getMessage())])


syslog = logging.getLogger("system")
syslog.setLevel(logging.DEBUG)
syslog.addHandler(Capture())
syslog.propagate = False


def hook():
    HOOK_CALLS[0] += 1
    action = HOOK_ACTION[0]
    if action == "launch_fresh":
        HOOK_ACTION[0] = None
        RESULTS.append(("inner_launch", link.launch(True)))


RESULTS: list = []


def reset():
    link._reset_for_tests()
    link._result_hooks.clear()
    link._connected = False
    link.set_starter(starter)
    link.set_raiser(raiser)
    for p in (DATA / "tester").glob("*") if (DATA / "tester").is_dir() else []:
        p.unlink()
    if (DATA / "tester").is_file():
        (DATA / "tester").unlink()
    elif (DATA / "tester").is_dir():
        (DATA / "tester").rmdir()
    if EXE.exists():
        EXE.unlink()
    F.clear()
    F.update(BASE_FACTS)
    NOW[0] = "2026-01-02T03:04:05"
    STARTS.clear()
    RAISES.clear()
    TRACED.clear()
    SIGNAL_EVENTS.clear()
    TIMERS.clear()
    LOGS.clear()
    PROCS.clear()
    HOOK_CALLS[0] = 0
    NEXT_START[0] = None
    RAISER_FAIL[0] = False
    HOOK_ACTION[0] = None
    RESULTS.clear()
    _refresh_modules()


BASE_FACTS = {
    "managed": True,
    "driver": {"cloak": True, "inverse": False, "apps": [], "devices": ["HID\\VID_231D&PID_0200\\8&1"]},
    "saved": {"cloak": True, "block": False, "hidden": [], "games": []},
    "rows": [
        {"instanceIds": ["HID\\VID_231D&PID_0200\\8&1"], "instanceId": "HID\\VID_231D&PID_0200\\8&1"},
        {"instanceId": "HID\\VID_046D&PID_C216\\7&1"},
        {"instanceIds": [], "instanceId": ""},
    ],
    "physical": [
        {"name": "VKBsim Gladiator", "vid": 0x231D, "pid": 0x0200, "guid": "{AAAA0000-0000-0000-0000-000000000001}",
         "uuid": str(uuid.UUID(int=1)), "rows": [0]},
        {"name": "Logitech Pad", "vid": 0x046D, "pid": 0xC216, "guid": "BBBB0000-0000-0000-0000-000000000002",
         "uuid": str(uuid.UUID(int=2)), "rows": [1, 2]},
    ],
    "vjoy": [
        {"id": 1, "guid": "{CCCC0000-0000-0000-0000-000000000001}", "vid": 0x1234, "pid": 0xBEAD},
        {"id": 2, "guid": "{CCCC0000-0000-0000-0000-000000000002}"},
    ],
    "names": {str(uuid.UUID(int=1)): "Gladiator", str(uuid.UUID(int=2)): "raise"},
    "targets": {str(uuid.UUID(int=1)): ["Map to vJoy 1 Button 3", "vJoy   1 axis"], str(uuid.UUID(int=2)): []},
    "xbox": {"plugged": [1], "modules": [1, 2], "slots": {"1": 0}},
}


def result_json_path() -> Path:
    return DATA / "tester" / "result.json"


def expected_path() -> Path:
    return DATA / "tester" / "expected.json"


def listing():
    folder = DATA / "tester"
    if folder.is_file():
        return "FILE"
    if not folder.is_dir():
        return None
    return sorted(p.name for p in folder.iterdir())


def read_expected():
    try:
        return norm(expected_path().read_bytes().decode("utf-8"))
    except OSError:
        return None


def jsonable(value):
    return json.loads(json.dumps(value, default=str))


def run_op(op: dict):
    kind = op["op"]
    if kind == "facts":
        F.update(op["set"])
        _refresh_modules()
        return None
    if kind == "now":
        NOW[0] = op["t"]
        return None
    if kind == "built":
        if op["on"]:
            EXE.write_bytes(b"x")
        elif EXE.exists():
            EXE.unlink()
        return None
    if kind == "launch":
        return link.launch(op.get("fresh", False))
    if kind == "result":
        path = result_json_path()
        path.parent.mkdir(parents=True, exist_ok=True)
        if "hex" in op:
            path.write_bytes(bytes.fromhex(op["hex"]))
        else:
            path.write_bytes(op["text"].encode("utf-8"))
        os.utime(path, (op["mtime"], op["mtime"]))
        return None
    if kind == "result_remove":
        result_json_path().unlink()
        return None
    if kind == "result_dir":
        result_json_path().parent.mkdir(parents=True, exist_ok=True)
        result_json_path().mkdir()
        return None
    if kind == "result_dir_remove":
        result_json_path().rmdir()
        return None
    if kind == "exit":
        PROCS[-1].code = 0
        return None
    if kind == "tick":
        live = [t for t in TIMERS if not t.cancelled and not t.fired]
        if not live:
            return "no timer"
        timer = live[-1]
        timer.fired = True
        timer.fn(*timer.args)
        return None
    if kind == "poll":
        link.poll_once()
        return None
    if kind == "device_changed":
        link.device_changed()
        return None
    if kind == "hidhide_changed":
        link.hidhide_changed(op["what"]) if "what" in op else link.hidhide_changed()
        return None
    if kind == "record":
        when = datetime.fromisoformat(op["when"]) if op.get("when") else None
        if "what" in op:
            link.record_hidhide_change(op["what"], when)
        else:
            link.record_hidhide_change(when=when)
        return None
    if kind == "stop":
        link.stop_watch()
        return None
    if kind == "hook":
        link.on_result_changed(hook)
        return None
    if kind == "hook_action":
        HOOK_ACTION[0] = op["action"]
        return None
    if kind == "next_start":
        NEXT_START[0] = op["mode"]
        return None
    if kind == "raiser_fail":
        RAISER_FAIL[0] = op["on"]
        return None
    if kind == "remove_expected":
        expected_path().unlink()
        return None
    if kind == "block_dir":
        (DATA / "tester").parent.mkdir(exist_ok=True)
        if (DATA / "tester").is_dir():
            for p in (DATA / "tester").glob("*"):
                p.unlink()
            (DATA / "tester").rmdir()
        (DATA / "tester").write_bytes(b"x")
        return None
    if kind == "unblock_dir":
        (DATA / "tester").unlink()
        return None
    if kind == "last_result":
        result = link.last_result()
        if result is None:
            return None
        # keys and the text fields only (a NaN is not JSON)
        return {
            "keys": list(result),
            "text": {k: v for k, v in result.items() if isinstance(v, str)},
        }
    if kind == "running":
        return link.running()
    if kind == "tester_path":
        value = link.tester_path()
        return norm(str(value)) if value else None
    if kind == "last_change":
        change = link.last_hidhide_change()
        return [change[0].isoformat(), change[1]] if change else None
    if kind == "build":
        try:
            return jsonable(json.loads(norm(json.dumps(link.build_expected()))))
        except Raise as exc:
            return f"raised {exc}"
    if kind == "write":
        return link.write_expected()
    raise ValueError(kind)


def snapshot(op, ret):
    timers = []
    for t in TIMERS:
        timers.append([t.name, t.delay, list(t.args), t.cancelled, t.fired])
    snap = {
        "ret": ret,
        "files": listing(),
        "expected": read_expected(),
        "starts": [list(s) for s in STARTS],
        "raises": list(RAISES),
        "hooks": HOOK_CALLS[0],
        "traced": list(TRACED),
        "signal": list(SIGNAL_EVENTS),
        "timers": timers,
        "logs": [list(x) for x in LOGS],
        "inner": [list(x) for x in RESULTS],
        "running": link.running(),
        "change": (lambda c: [c[0].isoformat(), c[1]] if c else None)(link.last_hidhide_change()),
    }
    STARTS.clear()
    RAISES.clear()
    TRACED.clear()
    SIGNAL_EVENTS.clear()
    LOGS.clear()
    RESULTS.clear()
    HOOK_CALLS[0] = 0
    # timers keep their state; show only the live count and the new ones' parameters
    snap["timers"] = [[t.name, t.delay, list(t.args), t.cancelled, t.fired] for t in TIMERS]
    return snap


# --- the scenarios --------------------------------------------------------------------------

PASS = json.dumps({"version": 1, "verdict": "pass", "summary": "all good", "rows": []})
FAIL = json.dumps({"verdict": "fail", "summary": "  1 stick visible \u00b7 \u00e9  "})

U1, U2 = str(uuid.UUID(int=1)), str(uuid.UUID(int=2))


def twin_facts(**extra):
    base = {
        "physical": [
            {"name": "Twin", "vid": 1, "pid": 2, "guid": "{DDDD0000-0000-0000-0000-000000000001}",
             "uuid": U1, "rows": [0]},
            {"name": "Twin", "vid": 1, "pid": 2, "guid": "{DDDD0000-0000-0000-0000-000000000002}",
             "uuid": U2, "rows": []},
        ],
    }
    base.update(extra)
    return base


def L(fresh=False):
    return {"op": "launch", "fresh": fresh}


SCENARIOS: list[dict] = []


def scenario(name, ops):
    SCENARIOS.append({"name": name, "ops": ops})


scenario("not_built", [L(), {"op": "tester_path"}, {"op": "write"}, {"op": "hidhide_changed", "what": "cloak"}])
scenario("start_watch_and_close", [
    {"op": "built", "on": True}, {"op": "tester_path"}, {"op": "hook"}, L(), {"op": "running"},
    {"op": "tick"}, {"op": "result", "text": PASS, "mtime": 100}, {"op": "tick"}, {"op": "tick"},
    {"op": "last_result"}, {"op": "result", "text": FAIL, "mtime": 101}, {"op": "tick"},
    {"op": "exit"}, {"op": "running"}, {"op": "tick"}, {"op": "tick"},
])
scenario("result_already_there", [
    {"op": "built", "on": True}, {"op": "hook"}, {"op": "result", "text": PASS, "mtime": 50}, L(),
    {"op": "tick"}, {"op": "result", "text": PASS.replace("good", "better"), "mtime": 50}, {"op": "tick"},
    {"op": "result_remove"}, {"op": "tick"}, {"op": "result", "text": FAIL, "mtime": 60}, {"op": "tick"},
])
scenario("second_launch_raises_third_fresh", [
    {"op": "built", "on": True}, {"op": "hook"}, L(), L(), {"op": "raiser_fail", "on": True}, L(),
    {"op": "raiser_fail", "on": False}, {"op": "now", "t": "2026-01-02T03:05:06"}, L(True),
    {"op": "tick"}, {"op": "tick"}, L(), {"op": "exit"}, L(), {"op": "tick"},
])
scenario("start_failures", [
    {"op": "built", "on": True}, {"op": "next_start", "mode": "fail:[WinError 5] Access is denied"}, L(),
    {"op": "running"}, {"op": "next_start", "mode": "none"}, L(), {"op": "running"},
    {"op": "tick"}, L(), {"op": "running"},
])
scenario("malformed_results", [
    {"op": "built", "on": True}, {"op": "last_result"},
    {"op": "result", "text": "{not json", "mtime": 1}, {"op": "last_result"},
    {"op": "result", "text": "[1, 2]", "mtime": 2}, {"op": "last_result"},
    {"op": "result", "text": "{}", "mtime": 3}, {"op": "last_result"},
    {"op": "result", "text": "\ufeff{\"verdict\": \"pass\"}", "mtime": 4}, {"op": "last_result"},
    {"op": "result", "hex": "7b2276223a2022ff227d", "mtime": 5}, {"op": "last_result"},
    {"op": "result", "text": "{\"verdict\": NaN}", "mtime": 6}, {"op": "last_result"},
    {"op": "result", "text": "", "mtime": 7}, {"op": "last_result"},
    {"op": "result", "text": "{\"verdict\": \"pass\"}\r\n", "mtime": 8}, {"op": "last_result"},
    {"op": "result", "text": "{\"a\": 1} trailing", "mtime": 9}, {"op": "last_result"},
    {"op": "result_remove"}, {"op": "result_dir"}, {"op": "last_result"},
    L(), {"op": "tick"}, {"op": "result_dir_remove"}, {"op": "tick"},
])
scenario("expected_follows_changes", [
    {"op": "hidhide_changed", "what": "program list"},
    {"op": "built", "on": True}, {"op": "device_changed"}, L(), {"op": "remove_expected"},
    {"op": "device_changed"}, {"op": "now", "t": "2026-01-02T04:00:00"}, {"op": "hidhide_changed", "what": "mode"},
    {"op": "hidhide_changed", "what": "nonsense"}, {"op": "hidhide_changed"},
    {"op": "facts", "set": {"saved": {"cloak": False, "block": True, "hidden": ["x"], "games": ["C:\\G\\g.exe"]}}},
    {"op": "tick"}, {"op": "tick"},
    {"op": "record", "what": "cloak", "when": "2026-03-04T05:06:07.987654"}, {"op": "last_change"}, {"op": "write"},
    {"op": "exit"}, {"op": "device_changed"}, {"op": "hidhide_changed", "what": "cloak"},
    {"op": "remove_expected"}, {"op": "hidhide_changed", "what": "cloak"},
    {"op": "record"}, {"op": "last_change"},
])
scenario("write_fails", [
    {"op": "built", "on": True}, {"op": "block_dir"}, L(), {"op": "write"}, {"op": "unblock_dir"},
    {"op": "facts", "set": {"xbox": {"plugged": [1], "slot_raise": True}}}, {"op": "write"},
    {"op": "build"}, {"op": "facts", "set": {"xbox": {"plugged": [1], "slots": {"1": 3}}}}, {"op": "write"},
    {"op": "facts", "set": {"physical": [dict(BASE_FACTS["physical"][0], rows_raise=True)]}}, {"op": "write"},
    {"op": "build"},
])
scenario("signal_hook", [
    {"op": "built", "on": True}, {"op": "facts", "set": {"connect_fail": "connect"}}, L(), {"op": "exit"},
    {"op": "stop"}, {"op": "facts", "set": {"connect_fail": None}}, L(), {"op": "stop"}, {"op": "stop"},
    L(), {"op": "facts", "set": {"connect_fail": "disconnect"}}, {"op": "stop"}, {"op": "stop"},
    {"op": "facts", "set": {"connect_fail": None}}, {"op": "stop"}, {"op": "stop"},
])
scenario("hook_twice", [
    {"op": "built", "on": True}, {"op": "hook"}, {"op": "hook"}, {"op": "result", "text": PASS, "mtime": 5},
    L(), {"op": "tick"},
])
scenario("start_inside_result_hook", [
    {"op": "built", "on": True}, {"op": "hook"}, L(), {"op": "hook_action", "action": "launch_fresh"},
    {"op": "result", "text": PASS, "mtime": 7}, {"op": "tick"}, {"op": "tick"}, {"op": "result", "text": FAIL, "mtime": 8},
    {"op": "tick"}, {"op": "exit"}, {"op": "tick"},
])
scenario("expected_hidhide_modes", [
    {"op": "built", "on": True},
    {"op": "build"},
    {"op": "facts", "set": {"driver": "raise"}}, {"op": "build"},
    {"op": "facts", "set": {"driver": None, "watch": {"cloak": True, "inverse": True, "apps": [str(EXE), "x"],
                                                       "devices": ["hid\\vid_231d&pid_0200\\8&1"]}}}, {"op": "build"},
    {"op": "facts", "set": {"watch": {"cloak": True, "inverse": True,
                                      "apps": ["\\Device\\HarddiskVolume3" + str(EXE)[2:]],
                                      "devices": ["hid\\vid_231d&pid_0200\\8&1"]}}}, {"op": "build"},
    {"op": "facts", "set": {"watch": {"cloak": False, "inverse": True, "apps": [], "devices": []}}}, {"op": "build"},
    {"op": "facts", "set": {"watch": None, "managed": False, "saved": {"cloak": None, "block": None,
                                                                          "hidden": None, "games": []}}}, {"op": "build"},
    {"op": "facts", "set": {"saved": {"cloak": True, "block": "raise", "hidden": ["HID\\X"], "games": ["G"]}}}, {"op": "build"},
    {"op": "facts", "set": {"saved": {"cloak": True, "block": False, "hidden": "raise", "games": ["G"]}}}, {"op": "build"},
    {"op": "facts", "set": {"saved": {"cloak": True, "block": False, "hidden": ["HID\\VID_231D&PID_0200\\8&1"],
                                      "games": ["C:\\Games\\a.exe", "  " + str(EXE) + "  "]}}}, {"op": "build"},
    {"op": "facts", "set": {"managed": "raise", "driver": {"cloak": True}, "watch": None}}, {"op": "build"},
    {"op": "facts", "set": {"managed": True, "driver": {"cloak": None, "inverse": None, "apps": None, "devices": None}}},
    {"op": "build"},
    {"op": "facts", "set": {"rows": "raise"}}, {"op": "build"},
])
scenario("expected_devices", [
    {"op": "built", "on": True},
    {"op": "facts", "set": twin_facts(vjoy=[{"id": 3, "guid": "{E}"}, {"id": 1, "guid": "x"}])}, {"op": "build"},
    {"op": "facts", "set": {"physical": [
        {"name": "VJOY", "vid": 0x1234, "pid": 0xBEAD, "guid": "{F}", "uuid": U1, "rows": []},
        {"name": "Bad", "vid": 1, "pid": 1, "guid": "{G}", "uuid": U2, "rows": [], "bad": True},
        {"name": "Fine \u00e9", "vid": 5, "pid": 6, "guid": "{{H}}", "uuid": "u3", "rows": [0, 1, 0]},
    ], "names": {"u3": "Named \u00e9\u4e2d"},
        "rows": [{"instanceIds": ["a", "B", "a"], "instanceId": "z"}, {"instanceIds": [], "instanceId": "b"}],
        "targets": {"u3": ["vJoy 007 and vJoy\t12 \u0663\u0664 vJoy x vJoy 7", "vJoy\u00a05", "VJoy 9", "vJoy 0",
                           "vJoy 99999999999999999999999999999999999999999"]}}},
    {"op": "build"},
    {"op": "facts", "set": {"physical": "raise"}}, {"op": "build"},
    {"op": "facts", "set": {"physical": [], "vjoy": "raise"}}, {"op": "build"},
    {"op": "facts", "set": {"vjoy": [{"id": 1, "guid": "{x}", "bad": True}, {"id": 4, "guid": "}{y}{"}]}}, {"op": "build"},
    {"op": "facts", "set": {"xbox": {"plugged": "raise", "modules": [3, 1]}}}, {"op": "build"},
    {"op": "facts", "set": {"xbox": {"plugged": [4, 2], "modules": [2, 9], "slots": {"4": None, "2": 1}}}}, {"op": "build"},
    {"op": "facts", "set": {"xbox": {"plugged": [], "modules": []}}}, {"op": "build"},
])
scenario("fingerprint_change_writes", [
    {"op": "built", "on": True}, L(), {"op": "tick"},
    {"op": "facts", "set": {"saved": {"cloak": False, "block": False, "hidden": [], "games": []}}},
    {"op": "poll"}, {"op": "poll"},
    {"op": "facts", "set": {"managed": "raise"}}, {"op": "poll"}, {"op": "poll"},
    {"op": "facts", "set": {"managed": True}}, {"op": "poll"},
])

# pure functions
APP_IS = [
    ["", "C:\\x"], ["C:\\x", ""], ["C:\\X\\a.exe", "c:/x/./a.exe"], ["  C:\\X\\a.exe ", "C:\\x\\A.EXE"],
    ["\\Device\\HarddiskVolume3\\x\\a.exe", "C:\\x\\a.exe"], ["\\device\\harddiskvolume3\\x\\a.exe", "D:\\X\\A.exe"],
    ["\\Device\\HarddiskVolume3\\x\\b.exe", "C:\\x\\a.exe"], ["C:\\x\\a.exe", "\\Device\\HarddiskVolume3\\x\\a.exe"],
    ["\\Device\\HarddiskVolume3\\y\\x\\a.exe", "C:\\x\\a.exe"], ["\\Device\\Foo", "C:"], ["\\Device\\Foo", "C:\\"],
    ["\\\\srv\\share\\a.exe", "\\\\SRV\\Share\\A.exe"], ["\\Device\\HarddiskVolume3\\a.exe", "\\\\srv\\share\\a.exe"],
    ["relative\\a.exe", "Relative\\.\\a.exe"], ["\\Device\\X\\a", "a"],
]
RESULT_TEXT = [
    None, {}, {"verdict": "pass"}, {"verdict": "fail", "summary": " why "}, {"verdict": "none"}, {"verdict": ""},
    {"verdict": 0, "summary": 0}, {"verdict": 7, "summary": 7}, {"verdict": True, "summary": [1, "a"]},
    {"verdict": None, "summary": None}, {"verdict": "PASS"}, {"verdict": "fail", "summary": "\u00e9\u00a0 x\u2003"},
    {"verdict": ["fail"]}, {"verdict": {"a": 1}, "summary": {"b": 2.5}}, {"summary": "only"}, {"x": 1},
    {"verdict": "pass", "summary": "   "}, {"verdict": 1.0, "summary": 1e20}, {"verdict": False, "summary": "s"},
]

out: dict = {"scenarios": [], "app_is": [], "expect_hidden": [], "result_text": []}
for app, path in APP_IS:
    out["app_is"].append([app, path, link._app_is(app, path)])
for a in (False, True):
    for b in (False, True):
        for c in (False, True):
            for d in (False, True):
                out["expect_hidden"].append([a, b, c, d, link.expect_hidden(a, b, c, d)])
for item in RESULT_TEXT:
    text, fail = link.result_text(item)
    out["result_text"].append([item, text, fail])

for sc in SCENARIOS:
    reset()
    steps = []
    last_expected = [None]
    for op in sc["ops"]:
        op = dict(op)
        # the paths a scenario names are Python's temporary ones: tell the Rust side by name
        ret = run_op(op)
        if isinstance(ret, str):
            ret = norm(ret)
        snap = snapshot(op, ret)
        # the file text only when it changed from the step before ("=" otherwise)
        shown = snap["expected"]
        snap["expected"] = "=" if shown == last_expected[0] and shown is not None else shown
        last_expected[0] = shown
        steps.append(snap)
    out["scenarios"].append({"name": sc["name"], "ops": [json.loads(norm(json.dumps(o))) for o in sc["ops"]],
                             "base_facts": json.loads(norm(json.dumps(BASE_FACTS))), "steps": steps})
    link.stop_watch()

out["apps_text"] = [norm(str(EXE))]
text = json.dumps(out, indent=1, ensure_ascii=False)
OUT.write_text(norm(text) + "\n", encoding="utf-8")
live = [t.name for t in threading.enumerate() if t.name != "MainThread"]
assert not live, live
print(f"{len(SCENARIOS)} scenarios -> {OUT}")  # noqa: T201
sys.stdout.flush()
os._exit(0)
