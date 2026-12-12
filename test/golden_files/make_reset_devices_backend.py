# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Reset Devices backend tests (J2-W4A).

python test/golden_files/make_reset_devices_backend.py <repo root> test/golden_files/reset_devices_backend.json
(run with a temporary USERPROFILE; it sets one itself; nothing here lists, resets or
elevates anything real: the enumerator, the presence check, the runner, the clock, the
process list, the trace and the Input Tester link are the fakes gremlin/device_reset.py and
gremlin/device_reset_log.py take).

It drives `rust_install._ResetDevicesBackend` (the Python class the Rust
`RustResetBackend` replaces) and records what each method answers:
 * `list_devices(hidden, names)` over fixed HID rows and profile device names, as tuples;
 * `reset(devices)`: the entries it returns (or the text it raises with), the ids the runner
   was sent, the system.log lines, the HIDHIDE trace lines and the expected.json writes;
 * `running_games(games)` over a fake process list;
 * `report_back(device)`: the system.log line."""

import json
import logging
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="reset-backend-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import device_reset as dr  # noqa: E402
from gremlin import device_reset_log as drl  # noqa: E402
from gremlin import process_paths  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

BACKEND = rust_install._ResetDevicesBackend

out = {}

# ------------------------------------------------------------------ list_devices
ROWS = [
    {"hid_id": "HID\\VID_046D&PID_C216&IG_00\\7&1", "usb_id": "USB\\VID_046D&PID_C216\\A1",
     "bus_id": "USB\\ROOT_HUB30\\4&1", "bus_desc": "USB Root Hub", "name": "Logitech Pad",
     "windows_name": "USB Input Device", "vid": 0x046D, "pid": 0xC216},
    {"hid_id": "HID\\VID_046D&PID_C216&IG_01\\7&2", "usb_id": "usb\\vid_046d&pid_c216\\a1",
     "bus_id": "", "bus_desc": "", "name": "", "windows_name": "", "vid": 0x046D, "pid": 0xC216},
    {"hid_id": "HID\\VID_231D&PID_0200\\8&1", "usb_id": "USB\\VID_231D&PID_0200\\B2",
     "bus_id": "USB\\ROOT_HUB30\\4&1", "bus_desc": "", "name": "VKB Gladiator",
     "windows_name": "VKBsim Gladiator", "vid": 0x231D, "pid": 0x0200},
    {"hid_id": "HID\\VID_1234&PID_BEAD\\9&1", "usb_id": "USB\\VID_1234&PID_BEAD\\C3",
     "bus_id": "", "bus_desc": "", "name": "vJoy Device", "windows_name": "", "vid": 0x1234,
     "pid": 0xBEAD},
    {"hid_id": "HID\\VIGEM\\1", "usb_id": "USB\\VID_045E&PID_028E\\D4",
     "bus_id": "ROOT\\ViGEmBus\\0000", "bus_desc": "Virtual Gamepad Emulation Bus",
     "name": "Xbox 360 Controller", "windows_name": "", "vid": 0x045E, "pid": 0x028E},
    {"hid_id": "HID\\VID_045E&PID_02FF\\1", "usb_id": "USB\\VID_045E&PID_02FF\\D6",
     "bus_id": "", "bus_desc": "", "name": "Xbox One Controller", "windows_name": "Xbox",
     "vid": 0x045E, "pid": 0x02FF},
    {"hid_id": "HID\\BTH\\1", "usb_id": "BTHENUM\\DEV_1", "bus_id": "", "bus_desc": "",
     "name": "Bluetooth Pad", "windows_name": "", "vid": 1, "pid": 2},
    {"hid_id": "HID\\VID_3344&PID_0002\\1", "usb_id": "USB\\VID_3344&PID_0002\\E7",
     "name": "zeta pad", "windows_name": "Zeta (Windows)", "vid": 0x3344, "pid": 2},
    {"hid_id": "HID\\VID_3344&PID_0003\\1", "usb_id": "USB\\VID_3344&PID_0003\\E8",
     "name": "Alpha Pad", "windows_name": "Alpha Stick", "vid": 0x3344, "pid": 3},
]
LIST_CASES = [
    {"hidden": [], "names": {}, "profile": []},
    {"hidden": ["hid\\vid_231d&pid_0200\\8&1", ""], "names": {}, "profile": []},
    {"hidden": [], "names": {}, "profile": ["VKB GLADIATOR", ""]},
    {"hidden": [], "names": {}, "profile": ["zeta (windows)", "alpha stick"]},
    {"hidden": ["HID\\VID_046D&PID_C216&IG_01\\7&2"], "profile": ["nothing"],
     "names": {"usb\\vid_231d&pid_0200\\b2": "My Gladiator", "x": ""}},
    {"hidden": [], "profile": [],
     "names": {"HID\\VID_3344&PID_0002\\1": "Renamed Zeta", "USB\\VID_3344&PID_0003\\E8": "ÄArea"}},
]
out["rows"] = ROWS
out["list"] = []
for case in LIST_CASES:
    dr.set_enumerator(lambda: [dict(r) for r in ROWS])
    rust_install._profile_device_names = lambda case=case: list(case["profile"])
    try:
        got = BACKEND.list_devices(list(case["hidden"]), dict(case["names"]))
    finally:
        dr.set_enumerator(None)
    out["list"].append({**case, "devices": [list(t) for t in got]})


# ----------------------------------------------------------------------- reset
class FakeClock:
    def __init__(self, start):
        self.t = start

    def monotonic(self):
        return self.t

    def sleep(self, seconds):
        self.t += seconds


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


handler = Lines()
logging.getLogger("system").addHandler(handler)
logging.getLogger("system").setLevel(logging.DEBUG)


class FakeTrace:
    def __init__(self, enabled, ticked):
        self._e, self._t, self.lines = enabled, ticked, []

    def enabled(self):
        return self._e

    def hidhide_ticked(self):
        return self._t

    def hidhide(self, text, warning=False):
        self.lines.append([text, warning])


class FakeLink:
    def __init__(self, running, exists, fail=None):
        self._r, self._x, self.fail, self.written = running, exists, fail, 0

    def running(self):
        if self.fail == "running":
            raise RuntimeError("boom running")
        return self._r

    def expected_file(self):
        class P:
            def __init__(s, x):
                s.x = x

            def exists(s):
                return s.x

        return P(self._x)

    def write_expected(self):
        if self.fail == "write":
            raise RuntimeError("boom write")
        self.written += 1


A, B, C = "USB\\VID_1&PID_1\\A", "USB\\VID_2&PID_2\\B", "usb\\vid_3&pid_3\\c"


def dev(usb, hid=(), name="", windows="", vid=1, pid=2, hidden=False, in_profile=False):
    return [usb, list(hid), name, windows, vid, pid, hidden, in_profile]


SCENARIOS = []


def scenario(name, devices, runner, absent_before=(), present=None, tracing=(False, False),
             link=(False, False, None)):
    """runner: ["codes", {usb: code}] | ["cancel"] | ["timeout"] | ["none"] | ["error", text].
    present: {instance upper: [[from, to or None], ...]} seconds after the runner ran."""
    SCENARIOS.append({
        "name": name, "devices": devices, "runner": runner,
        "absent_before": [a.upper() for a in absent_before], "present": present or {},
        "tracing": list(tracing), "link": list(link),
    })


scenario("empty", [], ["codes", {}])
scenario("all_ok_named", [dev(A, name="Pad A"), dev(B, windows="Win B")], ["codes", {A: 0, B: 0}])
scenario("one_absent_before", [dev(A, name="Pad A"), dev(B, name="Pad B")], ["codes", {A: 0}],
         absent_before=[B])
scenario("restart_and_failed", [dev(A, name="Pad A"), dev(B), dev(C, name="Pad C")],
         ["codes", {A: 3010, B: 5, C.upper(): 0}], tracing=(True, True))
scenario("trace_on_but_not_ticked", [dev(A, name="Pad A")], ["codes", {A: 0}], tracing=(True, False))
scenario("cancelled", [dev(A, name="Pad A"), dev(B)], ["cancel"], absent_before=[B])
scenario("timed_out", [dev(A, name="Pad A")], ["timeout"], tracing=(True, True))
scenario("runner_none", [dev(A, name="Pad A")], ["none"])
scenario("back_after_a_gap", [dev(A, name="Pad A")], ["codes", {A: 0}], present={A.upper(): [[0.75, None]]})
scenario("never_back", [dev(A, name="Pad A")], ["codes", {A: 0}], present={A.upper(): []})
scenario("hid_ids_watched", [dev(A, hid=["HID\\ONE", "HID\\TWO"], name="Pad A")], ["codes", {A: 0}],
         present={"HID\\TWO": [[0.0, 0.0], [2.0, None]]})
scenario("tester_running", [dev(A, name="Pad A")], ["codes", {A: 0}], link=(True, False, None))
scenario("expected_file_exists", [dev(A, name="Pad A")], ["codes", {A: 0}], link=(False, True, None))
scenario("link_fails_reading", [dev(A, name="Pad A")], ["codes", {A: 0}], link=(True, True, "running"))
scenario("link_fails_writing", [dev(A, name="Pad A")], ["codes", {A: 0}], link=(True, True, "write"))
scenario("runner_raises", [dev(A, name="Pad A")], ["error", "boom runner"])

out["reset"] = []
for sc in SCENARIOS:
    fake = FakeClock(1000.0)
    dr.clock.monotonic = fake.monotonic
    dr.clock.sleep = fake.sleep
    sent = []
    ran = {"at": None}

    def present(instance, sc=sc, fake=fake, ran=ran):
        if ran["at"] is None:
            return instance.upper() not in sc["absent_before"]
        spans = sc["present"].get(instance.upper())
        if spans is None:
            return True
        now = fake.t - ran["at"]
        return any(a <= now and (b is None or now < b) for a, b in spans)

    def runner(ids, sc=sc, sent=sent, fake=fake, ran=ran):
        sent.append(list(ids))
        ran["at"] = fake.t
        kind = sc["runner"][0]
        if kind == "cancel":
            raise dr.Cancelled()
        if kind == "timeout":
            raise TimeoutError("pnputil did not finish in time")
        if kind == "none":
            return None
        if kind == "error":
            raise RuntimeError(sc["runner"][1])
        return dict(sc["runner"][1])

    handler.lines.clear()
    trace = FakeTrace(*sc["tracing"])
    link = FakeLink(*sc["link"])
    drl.trace = trace
    drl.input_tester_link = link
    dr.set_presence(present)
    dr.set_runner(runner)
    entries, error = None, None
    try:
        entries = [list(e) for e in BACKEND.reset([tuple(d) for d in sc["devices"]])]
    except Exception as exc:  # noqa: BLE001
        error = str(exc)
    finally:
        dr.set_presence(None)
        dr.set_runner(None)
    out["reset"].append({
        **sc, "sent": sent, "entries": entries, "error": error,
        "log": handler.lines[:], "trace_lines": trace.lines, "written": link.written,
    })

# ------------------------------------------------------------- running_games
PROCS = [
    ("C:\\Games\\Sim.exe", None), ("C:\\Other\\Sim.exe", None), ("c:\\games\\SIM.EXE", None),
    ("C:\\Games\\Race.exe", None), ("D:\\x\\y.exe", None),
]


def fake_programs(names=None):
    wanted = None if names is None else {process_paths._name(n) for n in names if n}
    if wanted is not None and not wanted:
        return []
    return [(p, s) for p, s in PROCS if wanted is None or process_paths._name(p) in wanted]


process_paths.running_programs = fake_programs
GAME_SETS = [
    [r"C:\Games\Sim.exe"],
    [r"C:\Games\Sim.exe", r"C:\games\race.exe", ""],
    [r"C:\Games\Sim.exe", r"c:/games/sim.exe"],
    [r"E:\nothing.exe"],
    [],
    [""],
]
out["processes"] = [list(p) for p in PROCS]
out["games"] = [{"games": g, "result": BACKEND.running_games(g)} for g in GAME_SETS]

# ------------------------------------------------------------------ report_back
out["back"] = []
for d in [dev(A, name="Pad A"), dev(B, windows="Win B"), dev(C), dev("")]:
    handler.lines.clear()
    BACKEND.report_back(tuple(d))
    out["back"].append({"device": d, "log": handler.lines[:]})

OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}")
