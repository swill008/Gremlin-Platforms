# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Screen Saver Mode window backend tests (J2-W5).

python test/golden_files/make_ssm_backend_expected.py <repo root> test/golden_files/ssm_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself).

Runs the calls the Rust Screen Saver Mode model makes on `rust_install._ScreenSaverBackend`
over the real settings (`Configuration`) and the Python model `screen_saver_mode_model`, with
the core manager, the device disabler, the device scan, the power request list, the keyboard
and mouse list and the trace faked (nothing real is touched: no display, no power setting, no
device, no input). Each step records the answer, the calls the fakes saw and the log lines.
A second part records the state snapshot lines the model hands the trace."""

import os
os.environ["TZ"] = "XYZ-5"
import json
import logging
import os
import pathlib
import sys
import tempfile
import types
from dataclasses import asdict, dataclass, field

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="ssm-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import hid_report_scan, power_requests, screen_saver_mode as real_core, trace  # noqa: E402
from gremlin.ui import rust_install, screen_saver_mode_model as m  # noqa: E402

calls = []


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


cap = Capture()
logging.getLogger("system").addHandler(cap)
logging.getLogger("system").setLevel(logging.DEBUG)


class Mgr:
    def __init__(self):
        self.s = real_core.Settings()
        self.status_value = real_core.Status()
        self.fail = set()
        self.detect_ok = True
        self.remaining = 0

    def _maybe(self, name):
        if name in self.fail:
            raise RuntimeError(f"{name} failed")

    def settings(self):
        return self.s

    def apply(self, s):
        self._maybe("apply")
        calls.append(["apply", asdict(s)])
        self.s = s

    def set_wake_devices(self, ids):
        calls.append(["set_wake_devices", list(ids)])

    def set_controller_ignored(self, ids):
        calls.append(["set_controller_ignored", list(ids)])

    def status(self):
        self._maybe("status")
        return self.status_value

    def test_remaining(self):
        self._maybe("test_remaining")
        return self.remaining

    def start_test(self, seconds):
        self._maybe("start_test")
        calls.append(["start_test", seconds])

    def cancel_test(self):
        self._maybe("cancel_test")
        calls.append(["cancel_test"])

    def set_press_listener(self, f):
        self._maybe("detection")
        calls.append(["set_press_listener", f is not None])

    def set_activity_listener(self, f):
        calls.append(["set_activity_listener", f is not None])

    def start_detection(self):
        calls.append(["start_detection"])
        return self.detect_ok

    def stop_detection(self):
        calls.append(["stop_detection"])


class Win:
    rows = []
    fail = False

    def input_devices(self):
        if Win.fail:
            raise RuntimeError("no list")
        return list(Win.rows)


mgr = Mgr()
core = types.SimpleNamespace(
    Settings=real_core.Settings, manager=lambda: mgr, WindowsApi=Win,
    hold_now=lambda: ("fullscreen", "game.exe"),
)
m._core = lambda: core


class Disabler:
    def __init__(self):
        self.running = False
        self.text = ""
        self.fail = False
        self.done = None
        self.names = {}

    def helper_running(self):
        if self.fail:
            raise RuntimeError("disabler failed")
        return self.running

    def status_text(self):
        if self.fail:
            raise RuntimeError("disabler failed")
        return self.text

    def start_helper(self, done):
        calls.append(["start_helper"])
        self.done = done

    def enable_pending(self):
        if self.fail:
            raise RuntimeError("enable failed")
        calls.append(["enable_pending"])

    def journal(self):
        names = self.names
        return types.SimpleNamespace(
            entries={k: {"name": v} for k, v in names.items()},
            not_enabled=lambda: list(names),
        )


disabler = Disabler()
m._disabler = lambda: disabler

trace_lines = []
trace.screen_saver = lambda text, *a, **k: calls.append(["trace", text])
trace.register_snapshot = lambda section, provider: calls.append(["register_snapshot", section])
trace.snapshot_changed = lambda section: calls.append(["snapshot_changed", section])
trace.recent_lines = lambda: list(trace_lines)

backend = rust_install._ScreenSaverBackend()
steps = []


def run(op, args, fn, *, setup=None):
    calls.clear()
    cap.lines.clear()
    try:
        ret = fn()
        error = None
    except Exception as exc:  # recorded, not hidden
        ret, error = None, f"{type(exc).__name__}: {exc}"
    steps.append({
        "op": op, "args": args, "setup": setup, "ret": ret, "error": error,
        "calls": [list(c) for c in calls], "log": [list(l) for l in cap.lines],
    })


S = m
run("setup", [], backend.setup)
for name in m.NAMES:
    run("value", [name], lambda name=name: backend.value(name))

for name, value in [
    (m.ENABLED, True), (m.SAVER_WAIT, 120), (m.OFF_WAIT, 90000), (m.SAVER_WAIT, -5),
    (m.DEVICES_WAIT, 30), (m.DEVICES_WAIT, 0), (m.CONTROLLER_MOVEMENT, 7),
    (m.CONTROLLER_HOLD, 61), (m.HOLD_FULLSCREEN, False), (m.ENABLED, "yes"),
    ("no-such-setting", 1), (m.DEVICES, "not a list"),
]:
    run("set", [name, value], lambda n=name, v=value: backend.set(n, json.dumps(v)))
    run("value", [name], lambda n=name: backend.value(n))

run("changed", [], backend.changed)
run("snapshot_changed", [], backend.snapshot_changed)
run("set_ignored_names", ["programs", ["a.exe", "b.exe"]], lambda: backend.set_ignored_names("programs", ["a.exe", "b.exe"]))
run("set_ignored_names", ["system", ["Audio"]], lambda: backend.set_ignored_names("system", ["Audio"]))

DEVICE_ROWS = [
    {"key": "Stick|1", "name": "Stick", "instance_ids": ["HID\\VID_044F&PID_0402\\7&1"], "rate": 125.0,
     "choice": "automatic", "virtual": False, "last_seen": "2026-01-02T03:04:05"},
    {"key": "Pedals|2", "name": "Pedals", "instance_ids": ["HID\\VID_044F&PID_0403\\7&2"], "rate": 0,
     "choice": "manual", "virtual": False, "last_seen": ""},
    {"key": "vJoy|3", "name": "vJoy Device", "instance_ids": ["ROOT\\HIDCLASS\\0000"], "rate": 0,
     "choice": "automatic", "virtual": True, "last_seen": ""},
    {"nonsense": True},
]
run("save_devices", [DEVICE_ROWS], lambda: backend.save_devices(json.dumps(DEVICE_ROWS)))
run("save_devices", ["same"], lambda: backend.save_devices(json.dumps(DEVICE_ROWS)))
run("value", [m.DEVICES], lambda: backend.value(m.DEVICES))
mgr.fail = {"apply"}
WAKE = [
    {"id": "HID\\KBD1", "name": "Keyboard", "kinds": ["keyboard"], "ticked": True, "how": "key"},
    {"id": "HID\\MOU1", "name": "Mouse", "kinds": ["mouse"], "ticked": False, "how": ""},
    {"id": "", "name": "no id", "kinds": [], "ticked": True, "how": ""},
]
run("save_wake", [WAKE], lambda: backend.save_wake(json.dumps(WAKE)))
run("save_wake", ["bad json"], lambda: backend.save_wake("{not json"))
mgr.fail = set()
run("changed", ["with wake and devices"], backend.changed)
run("value", [m.WAKE_PC], lambda: backend.value(m.WAKE_PC))

# trace, log
run("trace", ["a line"], lambda: backend.trace("a line"))
for level in ("warning", "info", "error", "nonsense"):
    run("log", [level, f"text {level}"], lambda l=level: backend.log(l, f"text {l}"))
run("log_exception", ["could not start", "RuntimeError: no thread"], lambda: backend.log_exception("could not start", "RuntimeError: no thread"))

# status
run("status", ["default"], backend.status)
mgr.status_value = real_core.Status(
    enabled=True, listening=True, idle_s=12.5, saver_wait_s=300, saver_fired=True,
    off_remaining_s=33.0, hold="fullscreen", hold_program="game.exe",
    last_away={"off_s": 61.0, "wakes": 2, "start": 1.0, "end": 62.0, "devices_off": 1, "devices_back": 1},
    program_input_per_min=4, problem="x",
)
run("status", ["filled"], backend.status)
mgr.fail = {"status"}
run("status", ["raises"], backend.status)
mgr.fail = set()
mgr.remaining = 4
run("test_remaining", [4], backend.test_remaining)
mgr.remaining = -2
run("test_remaining", [-2], backend.test_remaining)
mgr.fail = {"test_remaining"}
run("test_remaining", ["raises"], backend.test_remaining)
mgr.fail = set()
disabler.names = {"id1": "Stick", "id2": ""}
run("pending_device_names", [], backend.pending_device_names)
disabler.names = {}
trace_lines[:] = ["l1", "l2"]
run("trace_lines", [], backend.trace_lines)
run("second_of_day", [1700000000.5], lambda: backend.second_of_day(1700000000.5))
run("monotonic_is_float", [], lambda: isinstance(backend.monotonic(), float))
run("now_local_is_six_ints", [], lambda: len(backend.now_local()) == 6)

# tests and retry
run("start_test", [], backend.start_test)
run("cancel_test", [], backend.cancel_test)
mgr.fail = {"start_test", "cancel_test"}
run("start_test", ["raises"], backend.start_test)
run("cancel_test", ["raises"], backend.cancel_test)
mgr.fail = set()
run("retry_devices", [], backend.retry_devices)
disabler.fail = True
run("retry_devices", ["raises"], backend.retry_devices)
disabler.fail = False

# the helper (settings now: enabled true, power off on, an Automatic device)
# The settings changes above started the helper (it was wanted); it reports it runs.
run("helper_reports", ["ok"], lambda: disabler.done(True, ""))
run("helper_message", ["not running"], backend.helper_message)
disabler.text = "the helper was refused"
run("helper_message", ["status text"], backend.helper_message)
disabler.text = ""
disabler.running = True
run("helper_message", ["running"], backend.helper_message)
disabler.fail = True
run("helper_message", ["raises"], backend.helper_message)
disabler.fail = False
disabler.running = False
run("ensure_helper", ["starts"], backend.ensure_helper)
run("helper_message", ["starting"], backend.helper_message)
run("ensure_helper", ["already starting"], backend.ensure_helper)
run("helper_reports", ["refused"], lambda: disabler.done(False, "Windows said no"))
run("done_refused_then_ensure", [], backend.ensure_helper)
run("try_again", ["after a refusal"], backend.try_again)
run("helper_reports", ["ok again"], lambda: disabler.done(True, ""))
run("ensure_helper", ["running now"], lambda: (setattr(disabler, "running", True), backend.ensure_helper())[1])
run("ensure_helper", ["not wanted"], lambda: (backend.set(m.ENABLED, "false"), backend.ensure_helper())[1])
backend.set(m.ENABLED, "true")
disabler.running = False

# wake tab
run("wake_manager", [], backend.wake_manager)
run("wake_tab", [True], lambda: backend.wake_tab(True))
mgr.detect_ok = False
run("wake_tab", ["no detection"], lambda: backend.wake_tab(True))
mgr.detect_ok = True
run("wake_tab", [False], lambda: backend.wake_tab(False))
mgr.fail = {"detection"}
run("wake_tab", ["raises"], lambda: backend.wake_tab(True))
mgr.fail = set()

# the scans
real_scan = hid_report_scan.scan
DR = hid_report_scan.DeviceRate
for label, outcome in [
    ("found", [DR("Stick", "HID\\A", 1, 4, 125.0), DR("Pedals", "HID\\B", 1, 4, 80.5)]),
    ("none", []),
    ("raises", RuntimeError("bus gone")),
]:
    def fake_scan(seconds, stop=None, outcome=outcome):
        calls.append(["scan", seconds])
        if isinstance(outcome, Exception):
            raise outcome
        return outcome
    hid_report_scan.scan = fake_scan
    run("scan_devices", [label], lambda: backend.scan_devices(lambda: False))
def fake_scan_stopped(seconds, stop=None):
    calls.append(["scan", seconds])
    return [DR("Stick", "HID\\A", 1, 4, 125.0)]


hid_report_scan.scan = fake_scan_stopped
run("scan_devices", ["stopped"], lambda: backend.scan_devices(lambda: True))
hid_report_scan.scan = real_scan

Dev = types.SimpleNamespace
Win.rows = [Dev(physical_id="HID\\KBD1", name="Keyboard", kinds=["keyboard"]), Dev(physical_id="", name=None, kinds=None)]
run("input_devices", ["two"], backend.input_devices)
Win.fail = True
run("input_devices", ["raises"], backend.input_devices)
Win.fail = False

Req = lambda **k: types.SimpleNamespace(**{"name": "", "path": "", "kinds": [], "ignored": False, "kind": "PROCESS", "detail": "", "also_awake": False, **k})
real_list, real_split, real_set = power_requests.list_requests, power_requests.split, power_requests.set_ignored
programs = [Req(name="a.exe", path="C:\\a.exe", kinds=["DISPLAY"], also_awake=True), Req(name="Audio", kind="DRIVER", detail="x")]
power_requests.split = lambda items: ([items[0]], [items[1]])
for label, result in [
    ("ok", types.SimpleNamespace(ok=True, error="", programs=programs)),
    ("refused", types.SimpleNamespace(ok=False, error="denied", programs=[])),
    ("refused_no_text", types.SimpleNamespace(ok=False, error=None, programs=[])),
    ("raises", RuntimeError("no powercfg")),
]:
    def fake_list(result=result):
        if isinstance(result, Exception):
            raise result
        return result
    power_requests.list_requests = fake_list
    for which in ("programs", "system"):
        run("list_requests", [which, label], lambda w=which: backend.list_requests(w))
power_requests.list_requests, power_requests.split = real_list, real_split
for label, outcome in [("ok", (True, "")), ("refused", (False, "no")), ("raises", RuntimeError("x"))]:
    def fake_set(name, ignored, kind="PROCESS", outcome=outcome):
        calls.append(["set_ignored", name, ignored, kind])
        if isinstance(outcome, Exception):
            raise outcome
        return outcome
    power_requests.set_ignored = fake_set
    run("set_ignored", ["a.exe", True, "PROCESS", label], lambda: backend.set_ignored("a.exe", True, "PROCESS"))
power_requests.set_ignored = real_set

# the state snapshot as the model hands it to the trace
snapshots = []
for label, setup in [
    ("saved", {}),
    ("off_waits", {m.SAVER_WAIT: 0, m.OFF_WAIT: 600, m.ENABLED: False}),
]:
    for k, v in setup.items():
        m._set(k, v)
    snapshots.append({"label": label, "setup": setup, "lines": m.snapshot_lines()})

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(
    json.dumps({"steps": steps, "snapshots": snapshots, "wake": WAKE, "devices": DEVICE_ROWS},
               indent=1, ensure_ascii=False, default=str) + "\n",
    encoding="utf-8",
)
print("wrote", OUT, len(steps), "steps")
