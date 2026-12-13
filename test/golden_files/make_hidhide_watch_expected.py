# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `hidhide_watch` tests (HH-WATCH).

python test/golden_files/make_hidhide_watch_expected.py <repo root> test/golden_files/hidhide_watch_expected.json
(run with a temporary USERPROFILE; it sets one itself; no driver, registry, process list,
device or hook is touched: gremlin/hidhide_watch.py runs over fakes).

Drives Python's real `gremlin.hidhide_watch` module through scripted scenarios. Each scenario
is a list of steps: `set` changes the fake world (tracing, the driver's state and marks, the
HidHide device rows, the plugged sticks, the saved setup, the games, the Input Tester link),
the others call the module (`start`, `stop`, `install`, `trace_change`, `advance`,
`device_changed`, `check`, `tester_result`). A mini scheduler stands in for `threads.timer`
so timers fire only on `advance` (seconds), in due order. Every step records, in order, every
trace line, timer, fired timer, driver read, tester call, hook connect and debug log line it
caused, plus `running()` and `last_state()`. The Rust test reads this file, replays the same
steps over its own fakes and compares each step.

The module never imports the heavy gremlin modules it reaches for lazily
(hidhide_setup, process_paths, input_tester_link, device_initialization, device_paths,
event_handler): fake modules take their place, so no Qt, driver or process list is loaded."""

import datetime
import importlib
import json
import logging
import os
import pathlib
import sys
import tempfile
import types
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="hhw-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
# isort: split
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
# isort: split
import gremlin  # noqa: E402
from gremlin import hidhide_driver, threads, trace  # noqa: E402

EV: list = []
ENV: dict = {}
HOOKS: list = []
SCHED = {"now": 0.0, "seq": 0, "timers": []}


def raises(name):
    if name in ENV.get("raises", []):
        raise RuntimeError("scripted " + name)


# --- trace ---------------------------------------------------------------------------
trace.enabled = lambda: bool(ENV.get("trace_on"))
trace.hidhide_ticked = lambda: bool(ENV.get("hh_ticked"))
trace.ticked_devices = lambda: [uuid.UUID(u) for u in ENV.get("ticked", [])]
trace.warn = lambda point, control, text: EV.append(["warn", point, control, text])
trace.hidhide = lambda text, warning=False: EV.append(["hidhide", text, bool(warning)])
trace.on_change = lambda cb: HOOKS.append(cb)

# --- the driver ----------------------------------------------------------------------


def read_state():
    EV.append(["read_state"])
    state = ENV.get("state")
    return None if state is None else dict(state)


def take_program_marks():
    marks = ENV.get("marks") or {}
    ENV["marks"] = {}
    return dict(marks)


def list_hid_devices(gaming_only=False):
    EV.append(["list_hid_devices", bool(gaming_only)])
    return [dict(r) for r in ENV.get("rows", [])]


def in_use_once():
    EV.append(["in_use_once"])
    return bool(ENV.get("in_use"))


hidhide_driver.read_state = read_state
hidhide_driver.take_program_marks = take_program_marks
hidhide_driver.list_hid_devices = list_hid_devices
hidhide_driver.in_use_once = in_use_once
hidhide_driver.last_open_error = lambda: int(ENV.get("open_error", 0))
hidhide_driver.open_result = lambda: ENV.get("open_result", "")

# --- the lazily imported modules -----------------------------------------------------


def fake_module(name, **attrs):
    mod = types.ModuleType("gremlin." + name)
    for key, value in attrs.items():
        setattr(mod, key, value)
    sys.modules["gremlin." + name] = mod
    setattr(gremlin, name, mod)
    return mod


def load_games():
    raises("games")
    return [{"name": p, "path": p} for p in ENV.get("games", [])]


def hidhide_managed():
    raises("managed")
    return bool(ENV.get("managed"))


def saved_cloak():
    raises("saved_cloak")
    return ENV.get("saved_cloak")


fake_module(
    "hidhide_setup",
    load_games=load_games,
    hidhide_managed=hidhide_managed,
    saved_cloak=saved_cloak,
    saved_block_list=lambda: ENV.get("saved_block"),
    saved_hidden=lambda: ENV.get("saved_hidden"),
)


def game_path_problems(games, images):
    raises("game_problems")
    EV.append(["game_path_problems", [g["path"] for g in games]])
    return list(ENV.get("game_problems", []))


def started_before(programs, listed, change):
    raises("stale")
    EV.append(["started_before", list(listed)])
    return [
        (s["path"], datetime.datetime.fromisoformat(s["start"]))
        for s in ENV.get("stale", [])
    ]


def stale_text(path, start, change):
    for s in ENV.get("stale", []):
        if s["path"] == path and s["start"] == start.isoformat():
            return s["text"]
    return "?"


fake_module(
    "process_paths",
    running_images=lambda: [],
    running_programs=lambda listed: [],
    game_path_problems=game_path_problems,
    started_before=started_before,
    stale_text=stale_text,
)


def last_hidhide_change():
    change = ENV.get("change")
    if change is None:
        return None
    return (datetime.datetime.fromisoformat(change[0]), change[1])


def tester_changed(what):
    raises("tester_changed")
    EV.append(["tester_changed", what])


def result_text(result):
    EV.append(["result_text", result])
    text, fail = ENV.get("tester_text", ["", False])
    return text, bool(fail)


fake_module(
    "input_tester_link",
    last_hidhide_change=last_hidhide_change,
    hidhide_changed=tester_changed,
    result_text=result_text,
)


def physical_devices():
    raises("physical_sticks")
    return [
        types.SimpleNamespace(
            name=s["name"],
            vendor_id=s["vid"],
            product_id=s["pid"],
            device_guid=types.SimpleNamespace(uuid=uuid.UUID(s["uuid"])),
        )
        for s in ENV.get("sticks", [])
    ]


def hid_instance(device_uuid):
    key = str(device_uuid)
    if key in ENV.get("hid_path_raises", []):
        raise RuntimeError("scripted hid_instance")
    return ENV.get("hid_paths", {}).get(key, "")


fake_module("device_initialization", physical_devices=physical_devices)
fake_module("device_paths", hid_instance=hid_instance)


class Signal:
    def connect(self, fn):
        raises("connect")
        EV.append(["connect", True])

    def disconnect(self, fn):
        raises("connect")
        EV.append(["connect", False])


class Listener:
    device_change_event = Signal()


fake_module("event_handler", EventListener=lambda: Listener())

# --- timers and the debug log ----------------------------------------------------------


class FakeTimer:
    def __init__(self, due, seq, name, fn, args):
        self.due, self.seq, self.name, self.fn, self.args = due, seq, name, fn, args
        self.alive = True

    def cancel(self):
        self.alive = False


def fake_timer(name, seconds, function, *args):
    SCHED["seq"] += 1
    t = FakeTimer(SCHED["now"] + seconds, SCHED["seq"], name, function, args)
    SCHED["timers"].append(t)
    EV.append(["timer", name, float(seconds)])
    return t


threads.timer = fake_timer


def advance(seconds):
    target = SCHED["now"] + seconds
    while True:
        due = [t for t in SCHED["timers"] if t.alive and t.due <= target]
        if not due:
            break
        t = min(due, key=lambda x: (x.due, x.seq))
        t.alive = False
        SCHED["now"] = max(SCHED["now"], t.due)
        EV.append(["fire", t.name])
        t.fn(*t.args)
    SCHED["now"] = target
    SCHED["timers"] = [t for t in SCHED["timers"] if t.alive]


class SysLog(logging.Handler):
    def emit(self, record):
        EV.append(["debug", record.getMessage()])


logging.getLogger("system").addHandler(SysLog())
logging.getLogger("system").setLevel(logging.DEBUG)

hw = importlib.import_module("gremlin.hidhide_watch")

# --- scenarios -----------------------------------------------------------------------

A = "11111111-1111-1111-1111-111111111111"
B = "22222222-2222-2222-2222-222222222222"
C = "33333333-3333-3333-3333-333333333333"
HID_A = "HID\\VID_046D&PID_C216&COL01\\7&AA"
HID_A2 = "HID\\VID_046D&PID_C216&COL02\\7&AB"
HID_B = "HID\\VID_044F&PID_B10A\\8&BB"
HID_C = "HID\\VID_044F&PID_B10A\\8&CC"
GAME = "\\Device\\HarddiskVolume3\\Games\\sim.exe"
TESTER = "\\Device\\HarddiskVolume3\\Gremlin Input Tester.exe"


def base(**extra):
    env = {
        "trace_on": True,
        "hh_ticked": True,
        "ticked": [],
        "state": {"cloak": False, "inverse": False, "apps": [GAME], "devices": []},
        "open_error": 0,
        "open_result": "",
        "in_use": False,
        "marks": {},
        "rows": [],
        "sticks": [],
        "hid_paths": {},
        "hid_path_raises": [],
        "managed": False,
        "saved_cloak": None,
        "saved_block": None,
        "saved_hidden": None,
        "games": [],
        "game_problems": [],
        "change": None,
        "stale": [],
        "tester_text": ["", False],
        "raises": [],
    }
    env.update(extra)
    return env


def S(**env):
    return {"op": "set", "env": env}


def op(name, **args):
    return {"op": name, **args}


def adv(seconds):
    return {"op": "advance", "seconds": seconds}


def state(cloak=False, inverse=False, apps=None, devices=None):
    return {
        "cloak": cloak,
        "inverse": inverse,
        "apps": [GAME] if apps is None else apps,
        "devices": [] if devices is None else devices,
    }


SCENARIOS = []


def scenario(name, env, *steps):
    SCENARIOS.append({"name": name, "env": env, "steps": list(steps)})


scenario(
    "lifecycle: start, first read, no change, changes by the program and by another",
    base(),
    op("start"),
    adv(0),
    adv(5),
    S(state=state(cloak=True), marks={"cloak": True}),
    adv(5),
    S(state=state(cloak=False)),
    adv(5),
    S(state=state(cloak=False, inverse=True), marks={"inverse": False}),
    adv(5),
    S(state=state(inverse=True, apps=[GAME, TESTER]), marks={"apps": [GAME, TESTER.lower()]}),
    adv(5),
    S(state=state(inverse=True, apps=[GAME], devices=[HID_A])),
    adv(5),
    S(
        state=state(cloak=True, inverse=False, apps=[GAME], devices=[HID_A, HID_B]),
        marks={"devices": [HID_B.lower(), HID_A.lower()]},
    ),
    adv(5),
    S(state=state(cloak=True, inverse=False, apps=[GAME], devices=[HID_B, HID_A])),
    adv(5),
    op("stop"),
    adv(10),
)

scenario(
    "install follows tracing on and off",
    base(trace_on=False),
    op("install"),
    S(trace_on=True),
    op("trace_change"),
    adv(0),
    adv(5),
    S(trace_on=False),
    op("trace_change"),
    adv(10),
    S(trace_on=True),
    op("trace_change"),
    adv(0),
    op("start"),
    op("stop"),
    op("stop"),
)

scenario(
    "restart: a timer of an earlier run does nothing",
    base(),
    op("start"),
    op("stop"),
    op("start"),
    adv(0),
    adv(4),
    op("stop"),
    op("start"),
    adv(0),
    adv(5),
)

scenario(
    "what changed: one thing, or settings when more than one",
    base(state=state(devices=[HID_A])),
    op("start"),
    adv(0),
    S(state=state(devices=[HID_A.lower()])),
    adv(5),
    S(state=state(apps=[], devices=[HID_A])),
    adv(5),
    S(state=state(cloak=True, apps=[])),
    adv(5),
    S(state={"cloak": None, "inverse": True, "apps": None, "devices": None}),
    adv(5),
    S(state=state(cloak=True, inverse=True)),
    adv(5),
)

scenario(
    "the driver cannot be read",
    base(state=None, open_error=2, open_result="not installed"),
    op("start"),
    adv(0),
    adv(5),
    S(open_error=5, in_use=True, open_result="in use by another program (HidHide window open)"),
    adv(5),
    S(in_use=False),
    adv(5),
    S(open_error=1, open_result="failed: could not open HidHide (error 1)"),
    adv(5),
    S(state=state(), open_error=0),
    adv(5),
    S(state=None, open_error=2, open_result="not installed"),
    adv(5),
    adv(5),
)

scenario(
    "saved differences are said once each and again after they clear",
    base(
        managed=True,
        saved_cloak=True,
        saved_block=True,
        saved_hidden=[HID_A, HID_B],
        games=[GAME, TESTER],
        state=state(cloak=False, inverse=False, apps=[GAME], devices=[HID_A.lower()]),
    ),
    op("start"),
    adv(0),
    adv(5),
    S(state=state(cloak=True, inverse=True, apps=[GAME, TESTER], devices=[HID_A, HID_B])),
    adv(5),
    S(state=state(cloak=False, inverse=True, apps=[GAME, TESTER], devices=[HID_A, HID_B])),
    adv(5),
    S(managed=False),
    adv(5),
    S(managed=True, saved_cloak=None, saved_block=None, saved_hidden=None, games=[]),
    adv(5),
    S(state={"cloak": None, "inverse": None, "apps": None, "devices": None}, saved_cloak=True),
    adv(5),
)

scenario(
    "ticked sticks must be on the hidden list under their instance path",
    base(
        ticked=[A, B, C],
        sticks=[
            {"uuid": A, "name": "Stick A", "vid": 0x046D, "pid": 0xC216},
            {"uuid": B, "name": "Twin 1", "vid": 0x044F, "pid": 0xB10A},
            {"uuid": C, "name": "Twin 2", "vid": 0x044F, "pid": 0xB10A},
        ],
        hid_paths={A: HID_A, B: HID_B, C: HID_C},
        rows=[
            {"instanceIds": [HID_A, HID_A2], "instanceId": HID_A},
            {"instanceIds": [HID_B], "instanceId": HID_B},
            {"instanceIds": [HID_C]},
        ],
        state=state(devices=[HID_A]),
    ),
    op("start"),
    adv(0),
    adv(5),
    S(state=state(devices=[HID_A, HID_A2, HID_B, HID_C])),
    adv(5),
    S(state=state(devices=[HID_A.lower(), HID_A2.lower()])),
    adv(5),
    S(
        hid_paths={A: HID_A, B: "", C: ""},
        state=state(devices=[HID_A, HID_A2]),
    ),
    adv(5),
    S(
        hid_path_raises=[B],
        sticks=[
            {"uuid": A, "name": "Stick A", "vid": 0x046D, "pid": 0xC216},
            {"uuid": B, "name": "Solo B", "vid": 0x044F, "pid": 0xB10A},
        ],
        ticked=[A, B],
    ),
    adv(5),
    S(
        sticks=[
            {"uuid": A, "name": "Stick A", "vid": None, "pid": 0xC216},
            {"uuid": B, "name": "Solo B", "vid": 0x044F, "pid": 0xB10A},
        ],
    ),
    adv(5),
    S(
        sticks=[
            {"uuid": A, "name": "Stick A", "vid": 0x046D, "pid": 0xC216},
            {"uuid": B, "name": "Solo B", "vid": "x", "pid": 1},
        ],
        hid_path_raises=[A, B],
    ),
    adv(5),
    S(ticked=[C, "44444444-4444-4444-4444-444444444444"], hid_path_raises=[]),
    adv(5),
    S(state={"cloak": False, "inverse": False, "apps": [], "devices": None}, ticked=[A]),
    adv(5),
)

scenario(
    "game paths and programs started before the last HidHide change",
    base(
        games=[GAME, TESTER],
        game_problems=["sim.exe is running from D:\\Other\\sim.exe, which isn't on the list"],
    ),
    op("start"),
    adv(0),
    adv(5),
    S(game_problems=["sim.exe is running from D:\\Other\\sim.exe, which isn't on the list",
                     "Gremlin Input Tester.exe is running from E:\\T\\Gremlin Input Tester.exe, "
                     "which isn't on the list"]),
    adv(5),
    S(change=["2026-12-12T10:00:00", "cloak"],
      stale=[{"path": GAME, "start": "2026-12-12T09:00:00", "text": "sim.exe started 09:00, before the change at 10:00"}]),
    adv(5),
    S(stale=[{"path": GAME, "start": "2026-12-12T09:00:00", "text": "sim.exe started 09:00, before the change at 10:00"},
             {"path": TESTER, "start": "2026-12-12T09:30:00", "text": "tester started 09:30"}]),
    adv(5),
    S(stale=[{"path": GAME, "start": "2026-12-12T09:05:00", "text": "sim.exe started 09:05"}]),
    adv(5),
    S(games=[]),
    adv(5),
    S(games=[GAME], change=None),
    adv(5),
    S(trace_on=False),
    adv(5),
    S(trace_on=True),
    adv(5),
)

scenario(
    "a device change reads the rows again and checks soon",
    base(
        ticked=[A],
        sticks=[{"uuid": A, "name": "Stick A", "vid": 0x046D, "pid": 0xC216}],
        hid_paths={A: HID_A},
        rows=[{"instanceIds": [HID_A]}],
        state=state(devices=[HID_A]),
    ),
    op("device_changed"),
    adv(1),
    op("start"),
    adv(0),
    adv(1),
    op("device_changed"),
    adv(0.25),
    op("device_changed"),
    adv(0.25),
    adv(0.1),
    S(rows=[{"instanceIds": [HID_A, HID_A2]}], state=state(devices=[HID_A2])),
    adv(0.5),
    adv(5),
    op("stop"),
    op("device_changed"),
    adv(5),
    S(trace_on=False),
    op("start"),
    op("device_changed"),
    adv(5),
)

scenario(
    "tester results",
    base(tester_text=["PASS: stick hidden", False]),
    op("tester_result", result={"status": "pass"}),
    op("tester_result", result=None),
    op("tester_result", result={}),
    S(tester_text=["FAIL: stick visible", True]),
    op("tester_result", result={"status": "fail"}),
    S(tester_text=["", False]),
    op("tester_result", result={"status": "none"}),
    S(hh_ticked=False, tester_text=["PASS", False]),
    op("tester_result", result={"status": "pass"}),
    S(hh_ticked=True, trace_on=False),
    op("tester_result", result={"status": "pass"}),
)

scenario(
    "failures are logged and never raised",
    base(games=[GAME], game_problems=["x is running from y, which isn't on the list"],
         change=["2026-12-12T10:00:00", "cloak"],
         stale=[{"path": GAME, "start": "2026-12-12T09:00:00", "text": "stale"}]),
    S(raises=["connect"]),
    op("start"),
    adv(0),
    S(raises=["games"]),
    adv(5),
    S(raises=["game_problems"]),
    adv(5),
    S(raises=["stale"]),
    adv(5),
    S(raises=["tester_changed"], state=state(cloak=True)),
    adv(5),
    S(raises=["managed"], state=state(cloak=False)),
    adv(5),
    S(raises=["saved_cloak"], managed=True, state=state(cloak=True)),
    adv(5),
    S(raises=["physical_sticks"], ticked=[A], state=state(cloak=False)),
    adv(5),
    S(raises=[]),
    op("stop"),
    op("start"),
    S(raises=["connect"]),
    op("stop"),
)

scenario(
    "tracing off or the HidHide row unticked: a check forgets everything",
    base(managed=True, saved_cloak=True),
    op("start"),
    adv(0),
    S(hh_ticked=False),
    adv(5),
    S(hh_ticked=True),
    adv(5),
    adv(5),
    op("check"),
)


def snapshot():
    last = hw.last_state()
    return {"running": hw.running(), "last_state": last}


def run_step(step):
    kind = step["op"]
    if kind == "set":
        ENV.update(step["env"])
    elif kind == "start":
        hw.start()
    elif kind == "stop":
        hw.stop()
    elif kind == "install":
        hw.install()
    elif kind == "trace_change":
        for cb in list(HOOKS):
            cb()
    elif kind == "advance":
        advance(step["seconds"])
    elif kind == "device_changed":
        hw.device_changed()
    elif kind == "check":
        hw._safe_check()
    elif kind == "tester_result":
        hw.tester_result(step["result"])
    else:
        raise ValueError(kind)


out = {"scenarios": []}
for sc in SCENARIOS:
    importlib.reload(hw)
    HOOKS.clear()
    SCHED.update(now=0.0, seq=0, timers=[])
    ENV.clear()
    ENV.update(sc["env"])
    steps = []
    for step in sc["steps"]:
        EV.clear()
        run_step(step)
        row = dict(step)
        row["events"] = [list(e) for e in EV]
        row.update(snapshot())
        steps.append(row)
    hw.stop()
    out["scenarios"].append({"name": sc["name"], "env": sc["env"], "steps": steps})

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
sys.stdout.flush()
os._exit(0)
