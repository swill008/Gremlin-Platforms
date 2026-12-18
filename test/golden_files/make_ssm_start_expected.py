# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Screen Saver Mode program wiring (SSM-REAL).

python test/golden_files/make_ssm_start_expected.py <repo root> test/golden_files/ssm_start_expected.json
(it sets a temporary USERPROFILE itself).

Runs the Python model's program calls (`screen_saver_mode_model.start`, `shutdown`, the device
hooks `_before_power_off` and `_after_input`, the arrival retry `_device_arrival`, the tray's
`ssm_enabled`, `set_ssm_enabled`, `turn_displays_off_now`, the helper's answer) and the shutdown
steps of `joystick_gremlin.shutdown_cleanup` that belong to it (S9 the model's shutdown, S11
`device_disable.manager().stop_helper()`, and `_recover_devices` at start, S24), in one session
over the real settings (`Configuration` in a temporary folder). The core manager, the device
disabler, `signal.configChanged`, the event listener's `device_change_event`, the HID device list
and the trace are fakes that record each call: nothing real is touched (no display, no power
setting, no device, no input, no elevated helper). Each step records the calls in order and the
log lines."""

import os
import json
import logging
import pathlib
import sys
import tempfile
import types
from dataclasses import asdict

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="ssm-start-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

# No keyboard or mouse hook in a generator (incident 2026-12-12), before any program import.
import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False

import gremlin  # noqa: E402
from gremlin import screen_saver_mode as real_core, trace  # noqa: E402
from gremlin.ui import screen_saver_mode_model as m  # noqa: E402

calls = []


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append(f"{record.levelname}: {record.getMessage()}")


cap = Capture()
logging.getLogger("system").addHandler(cap)
logging.getLogger("system").setLevel(logging.DEBUG)


class FakeSignal:
    """A Qt signal stand-in: direct connections, called in connection order."""

    def __init__(self, name):
        self.name = name
        self.slots = []

    def connect(self, slot):
        calls.append(["connect", self.name])
        self.slots.append(slot)

    def disconnect(self, slot):
        calls.append(["disconnect", self.name])
        self.slots.remove(slot)

    def emit(self):
        calls.append(["emit", self.name])
        for slot in list(self.slots):
            slot()


config_changed = FakeSignal("configChanged")
m.signal = types.SimpleNamespace(configChanged=config_changed)

device_change = FakeSignal("device_change_event")


class FakeListener:
    def __init__(self):
        self.device_change_event = device_change


fake_event_handler = types.SimpleNamespace(EventListener=FakeListener)
sys.modules["gremlin.event_handler"] = fake_event_handler
gremlin.event_handler = fake_event_handler


class Record:
    def __init__(self, n):
        self.n = n


class Mgr:
    def __init__(self):
        self.s = real_core.Settings()
        self.before = None
        self.after = None

    def settings(self):
        return self.s

    def apply(self, s):
        calls.append(["apply", asdict(s)])
        self.s = s

    def set_wake_devices(self, ids):
        calls.append(["set_wake_devices", list(ids)])

    def set_controller_ignored(self, ids):
        calls.append(["set_controller_ignored", list(ids)])

    def set_device_hooks(self, before_power_off=None, after_input=None):
        calls.append(["set_device_hooks", before_power_off is not None, after_input is not None])
        self.before, self.after = before_power_off, after_input

    def turn_off_now(self):
        calls.append(["turn_off_now"])

    def shutdown(self):
        calls.append(["shutdown"])


mgr = Mgr()
core = types.SimpleNamespace(
    Settings=real_core.Settings, manager=lambda: mgr, hold_now=lambda: ("", "")
)
m._core = lambda: core
sys.modules["gremlin.screen_saver_mode"] = core


class Disabler:
    def __init__(self):
        self.running = False
        self.done = None
        self.pending = []

    def helper_running(self):
        return self.running

    def status_text(self):
        return ""

    def start_helper(self, done):
        calls.append(["start_helper"])
        self.done = done

    def stop_helper(self):
        calls.append(["stop_helper"])

    def enable_pending(self):
        calls.append(["enable_pending"])

    def on_device_arrival(self):
        calls.append(["on_device_arrival"])

    def disable(self, devices):
        calls.append(["disable", [list(d) for d in devices]])
        return Record(len(devices))

    def recover_at_start(self):
        calls.append(["recover_at_start"])


disabler = Disabler()
m._disabler = lambda: disabler
device_disable = types.SimpleNamespace(manager=lambda: disabler)
sys.modules["gremlin.device_disable"] = device_disable
gremlin.device_disable = device_disable

trace.screen_saver = lambda text, *a, **k: calls.append(["trace", text])
trace.register_snapshot = lambda section, provider: calls.append(["register_snapshot", section])
trace.snapshot_changed = lambda section: calls.append(["snapshot_changed", section])

# The HID devices connected now (`hid_report_scan.present`, `device_name`).
from gremlin import hid_report_scan  # noqa: E402

PRESENT = []
hid_report_scan.present = lambda: [
    types.SimpleNamespace(instance_id=i, path="\\\\?\\" + i, description=n) for i, n in PRESENT
]
hid_report_scan.device_name = lambda device: device.description

steps = []


def run(op, fn, args=None):
    calls.clear()
    cap.lines.clear()
    ret = fn()
    if isinstance(ret, Record):
        ret = ["record", ret.n]
    steps.append({"op": op, "args": args or [], "ret": ret, "calls": [list(c) for c in calls], "log": list(cap.lines)})


def set_value(name, value):
    m._set(name, value)


STICK = {"key": "Stick|1", "name": "Stick", "instance_ids": ["HID\\VID_044F&PID_0402\\7&1"], "rate": 125.0,
         "choice": "automatic", "virtual": False, "last_seen": "2026-01-02T03:04:05"}
PEDALS = {"key": "Pedals|2", "name": "Pedals", "instance_ids": ["HID\\VID_044F&PID_0403\\7&2"], "rate": 0,
          "choice": "manual", "virtual": False, "last_seen": ""}
VJOY = {"key": "vJoy|3", "name": "vJoy Device", "instance_ids": ["ROOT\\HIDCLASS\\0000"], "rate": 0,
        "choice": "automatic", "virtual": True, "last_seen": ""}
WAKE = [{"id": "HID\\KBD1", "name": "Keyboard", "kinds": ["keyboard"], "ticked": True}]

# S24 at start: the journal's devices (async in the disabler).
# (`joystick_gremlin._recover_devices` is this one call in a try; joystick_gremlin itself is not
# imported here: importing it is not needed for one call.)
run("recover_at_start", lambda: device_disable.manager().recover_at_start())

# Start with the saved defaults (off): nothing runs, the hooks and the follows are set.
run("start", m.start)
run("before_power_off", m._before_power_off, ["no automatic rows"])
run("after_input", m._after_input)
run("arrival", device_change.emit)

# A change made outside the window (History's Restore) follows configChanged.
set_value(m.ENABLED, True)
set_value(m.OFF_ON, True)
set_value(m.WAKE_PC, WAKE)
run("config_changed", config_changed.emit, ["on, power off on, no devices"])

# An Automatic device: the helper is wanted and starts once.
set_value(m.DEVICES, [STICK, PEDALS, VJOY])
run("config_changed", config_changed.emit, ["automatic device: helper starts"])
run("config_changed", config_changed.emit, ["helper still starting"])
run("before_power_off", m._before_power_off, ["helper not running"])
run("helper_done", lambda: disabler.done(True, ""), ["ok"])
disabler.running = True
run("config_changed", config_changed.emit, ["helper running"])
run("before_power_off", m._before_power_off, ["none connected"])
PRESENT[:] = [("HID\\VID_044F&PID_0402\\7&1", "Stick"), ("HID\\VID_044F&PID_0403\\7&2", "Pedals"),
              ("ROOT\\HIDCLASS\\0000", "vJoy Device")]
run("before_power_off", m._before_power_off, ["stick connected"])
run("after_input", m._after_input)
run("arrival", device_change.emit)

# The tray.
run("ssm_enabled", m.ssm_enabled)
run("set_ssm_enabled", lambda: m.set_ssm_enabled(True), [True])
run("set_ssm_enabled", lambda: m.set_ssm_enabled(False), [False])
run("ssm_enabled", m.ssm_enabled)
run("set_ssm_enabled", lambda: m.set_ssm_enabled(True), [True])
run("turn_displays_off_now", m.turn_displays_off_now)

# Power off displays switched off: what is pending is enabled again (S23).
set_value(m.OFF_ON, False)
run("config_changed", config_changed.emit, ["power off off"])

# A refused helper is not started again by a change (S25, S26).
disabler.running = False
set_value(m.OFF_ON, True)
run("config_changed", config_changed.emit, ["helper wanted again"])
run("helper_done", lambda: disabler.done(False, "Windows didn't get administrator permission. Try again and choose Yes when Windows asks."), ["refused"])
run("config_changed", config_changed.emit, ["after a refusal"])

# A second start (the program calls it once; the follows are not doubled).
run("start", m.start, ["again"])

# Quit: S9 the model's shutdown, S11 the helper's stop.
run("shutdown", m.shutdown)
run("config_changed", config_changed.emit, ["after shutdown"])
run("arrival", device_change.emit, ["after shutdown"])
run("stop_helper", lambda: device_disable.manager().stop_helper())

OUT.write_text(json.dumps({"steps": steps, "devices": [STICK, PEDALS, VJOY], "wake": WAKE}, indent=1) + "\n",
               encoding="utf-8")
import threading  # noqa: E402

print(f"{len(steps)} steps; threads: {[t.name for t in threading.enumerate()]}")
