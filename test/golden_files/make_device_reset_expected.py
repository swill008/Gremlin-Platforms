# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `device_reset` tests (J1-G).

python test/golden_files/make_device_reset_expected.py <repo root> test/golden_files/device_reset_expected.json
(run with a temporary USERPROFILE; it sets one itself; nothing here lists, resets or
elevates anything real: the enumerator, the presence check, the runner and the clock are
the fakes gremlin/device_reset.py takes).

Writes, from gremlin/device_reset.py and gremlin/device_reset_log.py:
 * `list_devices` over fixed HID rows (virtual devices, non-USB rows, duplicates, aliases,
   hidden and profile matches, the sort);
 * `reset` over scripted presence timelines, runner answers and a fake clock (results, the
   ids sent to the runner);
 * `ResetResult.text` for every outcome;
 * `_batch_text`, `_parse_results`, and `_run_batch` with a fake launcher (the script text,
   the results read back);
 * `running_listed_games` over a fake process list;
 * `device_reset_log.outcome_text`, `report` and `report_back` over fakes (system.log lines,
   trace lines, the expected.json calls)."""

import json
import logging
import ntpath
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="reset-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import device_reset as dr  # noqa: E402
from gremlin import device_reset_log as drl  # noqa: E402
from gremlin import process_paths  # noqa: E402


def dev_json(d):
    return {
        "usb_id": d.usb_id, "hid_ids": d.hid_ids, "name": d.name,
        "windows_name": d.windows_name, "vid": d.vid, "pid": d.pid,
        "plugged": d.plugged, "hidden": d.hidden, "in_profile": d.in_profile,
        "vid_pid_text": d.vid_pid_text,
    }


def res_json(r):
    return {
        "usb_id": r.usb_id, "outcome": r.outcome, "code": r.code,
        "back_after": r.back_after, "detail": r.detail, "text": r.text,
    }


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
    {"hid_id": "HID\\VID_045E&PID_028F\\1", "usb_id": "USB\\VID_045E&PID_028F\\D5",
     "bus_id": "x vigem y", "bus_desc": "", "name": "Via bus id", "windows_name": "",
     "vid": 0x045E, "pid": 0x028F},
    {"hid_id": "HID\\BTH\\1", "usb_id": "BTHENUM\\DEV_1", "bus_id": "", "bus_desc": "",
     "name": "Bluetooth Pad", "windows_name": "", "vid": 1, "pid": 2},
    {"hid_id": "", "usb_id": "", "name": "Empty usb id"},
    {"hid_id": "HID\\VID_3344&PID_0001\\1", "usb_id": "USB\\VID_3344&PID_0001\\E6",
     "bus_id": None, "bus_desc": None, "name": None, "windows_name": None, "vid": None,
     "pid": None},
    {"hid_id": "HID\\VID_3344&PID_0002\\1", "usb_id": "USB\\VID_3344&PID_0002\\E7",
     "name": "zeta pad", "windows_name": "Zeta (Windows)", "vid": 0x3344, "pid": 2},
    {"hid_id": "HID\\VID_3344&PID_0003\\1", "usb_id": "USB\\VID_3344&PID_0003\\E8",
     "name": "Alpha Pad", "windows_name": "Alpha Stick", "vid": 0x3344, "pid": 3},
    {"hid_id": "HID\\VID_3344&PID_0003\\1", "usb_id": "USB\\VID_3344&PID_0003\\E8",
     "name": "Alpha Pad", "windows_name": "Alpha Stick", "vid": 0x3344, "pid": 3},
]
LIST_CASES = [
    {"hidden": [], "profile": [], "aliases": None},
    {"hidden": ["hid\\vid_231d&pid_0200\\8&1", ""], "profile": [], "aliases": {}},
    {"hidden": [], "profile": ["VKB GLADIATOR", ""], "aliases": None},
    {"hidden": [], "profile": ["zeta (windows)", "alpha stick"], "aliases": None},
    {"hidden": ["HID\\VID_046D&PID_C216&IG_01\\7&2"], "profile": ["nothing"],
     "aliases": {"usb\\vid_231d&pid_0200\\b2": "My Gladiator", "x": ""}},
    {"hidden": [], "profile": [], "aliases": {"HID\\VID_3344&PID_0002\\1": "Renamed Zeta",
                                              "USB\\VID_3344&PID_0003\\E8": "ÄArea"}},
]
out["list"] = []
for case in LIST_CASES:
    dr.set_enumerator(lambda: [dict(r) for r in ROWS])
    try:
        got = dr.list_devices(case["hidden"], case["profile"], case["aliases"])
    finally:
        dr.set_enumerator(None)
    out["list"].append({"rows": ROWS, **case, "devices": [dev_json(d) for d in got]})

# ---------------------------------------------------------------- ResetResult.text
texts = []
for outcome, code, back, detail in [
    ("ok", 0, 2.44, ""), ("ok", 0, None, ""), ("ok", 0, 0.0, ""), ("ok", 0, 9.96, ""),
    ("restart", 3010, None, ""), ("not_found", None, None, ""), ("declined", None, None, ""),
    ("failed", None, None, ""), ("failed", None, None, "timed out"),
    ("failed", 5, None, ""), ("failed", -2147024891, None, ""), ("failed", 1, None, "x"),
    ("failed", 4294967295, None, ""), ("weird", None, None, ""),
]:
    r = dr.ResetResult("USB\\X", outcome, code, back, detail)
    texts.append({"outcome": outcome, "code": code, "back_after": back, "detail": detail,
                  "text": r.text})
out["result_text"] = texts
out["outcome_codes"] = [[c, dr._outcome(c)] for c in (None, 0, 3010, 1, -1, 5)]


# ----------------------------------------------------------------------- reset()
class FakeClock:
    def __init__(self, start):
        self.t = start
        self.sleeps = 0

    def monotonic(self):
        return self.t

    def sleep(self, seconds):
        self.sleeps += 1
        self.t += seconds


class Cancelled(Exception):
    pass


START = 1000.0
SCENARIOS = []


def scenario(name, items, present, runner, absent_before=()):
    """absent_before: instances (upper case) that are not there before the runner runs.
    present: {instance upper: [[from, to or None], ...]} seconds after the runner ran; a
    missing instance is always there. runner: ["codes", {usb: code}] | ["cancel"] |
    ["timeout"] | ["none"]."""
    SCENARIOS.append({"name": name, "items": items, "present": present, "runner": runner,
                      "absent_before": [a.upper() for a in absent_before]})


A, B, C = "USB\\VID_1&PID_1\\A", "USB\\VID_2&PID_2\\B", "usb\\vid_3&pid_3\\c"
scenario("empty", [], {}, ["codes", {}])
scenario("all_ok_now", [A, B], {}, ["codes", {A: 0, B: 0}])
scenario("one_absent_before", [A, B], {}, ["codes", {A: 0}], absent_before=[B])
scenario("all_absent", [A, B], {}, ["codes", {}], absent_before=[A, B])
scenario("restart_and_failed", [A, B, C], {}, ["codes", {A: 3010, B: 5, C.upper(): 0}])
scenario("no_code_for_one", [A, B], {}, ["codes", {A: 0}])
scenario("cancelled", [A, B], {}, ["cancel"], absent_before=[B])
scenario("cancelled_all_present", [A], {}, ["cancel"])
scenario("timed_out", [A, B], {}, ["timeout"], absent_before=[B])
scenario("runner_none", [A], {}, ["none"])
scenario("back_after_a_gap", [A], {A.upper(): [[0.75, None]]},
         ["codes", {A: 0}])
scenario("back_late", [A, B], {A.upper(): [[3.5, None]],
                              B.upper(): [[6.25, None]]}, ["codes", {A: 0, B: 0}])
scenario("never_back", [A], {A.upper(): []}, ["codes", {A: 0}])
scenario("hid_ids_watched", [{"usb_id": A, "hid_ids": ["HID\\ONE", "HID\\TWO"]}],
         {"HID\\TWO": [[0.0, 0.0], [2.0, None]]}, ["codes", {A: 0}])
scenario("hid_ids_never", [{"usb_id": A, "hid_ids": ["HID\\ONE"]}],
         {"HID\\ONE": [[0.0, 0.0]]}, ["codes", {A: 0}])
scenario("case_of_codes", [C], {}, ["codes", {C.upper(): 0}])

out["reset"] = []
for sc in SCENARIOS:
    fake = FakeClock(START)
    dr.clock.monotonic = fake.monotonic
    dr.clock.sleep = fake.sleep
    sent = []
    ran = {"at": None}

    def present(instance, sc=sc, fake=fake):
        if ran["at"] is None:
            return instance.upper() not in sc["absent_before"]
        spans = sc["present"].get(instance.upper())
        if spans is None:
            return True
        now = fake.t - ran["at"]
        return any(a <= now and (b is None or now < b) for a, b in spans)

    def runner(ids, sc=sc, sent=sent):
        sent.append(list(ids))
        ran["at"] = fake.t
        kind = sc["runner"][0]
        if kind == "cancel":
            raise dr.Cancelled()
        if kind == "timeout":
            raise TimeoutError("pnputil did not finish in time")
        if kind == "none":
            return None
        return dict(sc["runner"][1])

    dr.set_presence(present)
    try:
        items = [
            dr.ResetDevice(usb_id=i["usb_id"], hid_ids=i["hid_ids"])
            if isinstance(i, dict) else i
            for i in sc["items"]
        ]
        results = dr.reset(items, runner)
    finally:
        dr.set_presence(None)
    out["reset"].append({
        "name": sc["name"], "items": sc["items"], "present": sc["present"],
        "absent_before": sc["absent_before"],
        "runner": sc["runner"], "sent": sent,
        "results": [res_json(r) for r in results],
    })

# --------------------------------------------------------------- batch text and run
IDS = ["USB\\VID_1&PID_1\\A", 'USB\\a"b%c&d', "USB\\\u00e4\u00f6\\1", "USB\\x y\\2"]
out["batch_text"] = {
    "ids": IDS,
    "result_path": "C:\\Temp\\gremlin_reset_x\\result.txt",
    "text": dr._batch_text(IDS, "C:\\Temp\\gremlin_reset_x\\result.txt"),
    "other_command": dr._batch_text(["USB\\Q"], "R.txt", "pnputil /remove-device"),
}
out["parse_results"] = []
for text in ["0|0\n1|3010\n2|5\n3|-1\n", "", "garbage\n9|1\n0|x\n0|7", "  1| 4 \r\n0|0\r\n",
             "0|0\n0|9\n", "-1|3\n"]:
    out["parse_results"].append({"text": text, "ids": IDS, "result": dr._parse_results(text, IDS)})

runs = []
for label, body in [
    ("results", "0|0\n1|3010\n2|5\n3|-1\n"),
    ("nothing", ""),
    ("partial", "1|0\n"),
]:
    seen = {}

    def launch(script, folder, body=body, seen=seen):
        with open(script, encoding="mbcs", newline="") as fh:
            seen["script"] = fh.read()
        seen["folder"] = folder
        seen["script_path"] = script
        with open(ntpath.join(folder, "result.txt"), "a", encoding="mbcs") as fh:
            fh.write(body)

    got = dr._run_batch(IDS, launch)
    folder = seen["folder"]
    runs.append({
        "label": label, "ids": IDS, "body": body,
        "script": seen["script"].replace(ntpath.join(folder, "result.txt"), "<result>"),
        "script_name": ntpath.basename(seen["script_path"]),
        "folder_prefix": ntpath.basename(folder)[:14],
        "folder_name_length": len(ntpath.basename(folder)),
        "result": got,
        "folder_gone": not os.path.exists(folder),
    })
out["run_batch"] = runs

# ------------------------------------------------------------- running_listed_games
PROCS = [
    ("C:\\Games\\Sim.exe", None), ("C:\\Other\\Sim.exe", None), ("c:\\games\\SIM.EXE", None),
    ("C:\\Games\\Race.exe", None), ("D:\\x\\y.exe", None),
]
asked = []


def fake_programs(names=None):
    asked.append(None if names is None else sorted(names))
    wanted = None if names is None else {process_paths._name(n) for n in names if n}
    if wanted is not None and not wanted:
        return []
    return [(p, s) for p, s in PROCS if wanted is None or process_paths._name(p) in wanted]


process_paths.running_programs = fake_programs
GAME_SETS = [
    [r"C:\Games\Sim.exe"],
    [{"path": r"C:\Games\Sim.exe"}, {"path": r"C:\games\race.exe"}, {"path": ""}, {}],
    [r"C:\Games\Sim.exe", r"c:/games/sim.exe"],
    [r"E:\nothing.exe"],
    [],
    [""],
]
out["running_listed_games"] = []
for games in GAME_SETS:
    asked.clear()
    got = dr.running_listed_games(games)
    out["running_listed_games"].append({
        "games": games, "result": got, "asked": [a for a in asked],
    })

# ------------------------------------------------------------------- the log module


class Rec:
    def __init__(self, **kw):
        self.__dict__.update(kw)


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


outcome_cases = []
for obj in [
    Rec(text="reset ok text"), Rec(text="", outcome="ok", back_after=2.34),
    Rec(outcome="ok", back_after=None), Rec(outcome="ok", back_after=0.06),
    Rec(outcome="restart"), Rec(outcome="not_found"), Rec(outcome="declined"),
    Rec(outcome="failed", code=5), Rec(outcome="failed"), Rec(outcome=""),
    Rec(outcome="other"), Rec(), Rec(text=5, outcome="ok", back_after=1),
    dr.ResetResult("U", "ok", 0, 1.26), dr.ResetResult("U", "failed", 7),
]:
    outcome_cases.append({
        "text": getattr(obj, "text", None) if isinstance(getattr(obj, "text", None), str) else None,
        "outcome": getattr(obj, "outcome", None), "code": getattr(obj, "code", None),
        "back_after": getattr(obj, "back_after", None),
        "result": drl.outcome_text(obj),
    })
out["outcome_text"] = outcome_cases

report_cases = []
DEVICES = [Rec(usb_id="USB\\A", name="Pad A", windows_name="Win A"),
           Rec(usb_id="USB\\B", name="", windows_name="Win B"),
           Rec(usb_id="USB\\C", name="", windows_name="")]
RESULTS = [dr.ResetResult("USB\\A", "ok", 0, 2.5), dr.ResetResult("USB\\B", "restart", 3010),
           dr.ResetResult("USB\\C", "failed", 5), dr.ResetResult("USB\\D", "not_found")]
for tracing, ticked, link, with_devices, results in [
    (False, False, FakeLink(False, False), True, RESULTS),
    (True, True, FakeLink(True, False), True, RESULTS),
    (True, False, FakeLink(False, True), True, RESULTS),
    (False, True, FakeLink(False, False), False, RESULTS),
    (True, True, FakeLink(False, True), False, []),
    (False, False, FakeLink(True, True, fail="running"), True, RESULTS[:1]),
    (False, False, FakeLink(True, True, fail="write"), True, RESULTS[:1]),
]:
    handler.lines.clear()
    ft = FakeTrace(tracing, ticked)
    drl.trace = ft
    drl.input_tester_link = link
    drl.report(results, DEVICES if with_devices else None)
    report_cases.append({
        "tracing": tracing, "ticked": ticked, "tester_running": link._r,
        "expected_exists": link._x, "fail": link.fail, "with_devices": with_devices,
        "results": [res_json(r) for r in results],
        "log": handler.lines[:], "trace": ft.lines, "written": link.written,
    })
out["report"] = report_cases

back = []
for dev in [Rec(usb_id="USB\\A", name="Pad A"), Rec(usb_id="USB\\B", name="", windows_name="Win B"),
            Rec(usb_id="USB\\C", name="", windows_name=""), Rec()]:
    handler.lines.clear()
    drl.report_back(dev)
    back.append({"usb_id": getattr(dev, "usb_id", ""), "name": getattr(dev, "name", ""),
                 "windows_name": getattr(dev, "windows_name", ""), "log": handler.lines[:]})
out["report_back"] = back


# ------------------------------------------------------- rows from list_hid_devices rows
from gremlin import hidhide_driver as hh  # noqa: E402

H0 = r"HID\VID_046D&PID_C216&IG_00\1"
H1 = r"HID\VID_046D&PID_C216&IG_01\2"
MI = r"USB\VID_046D&PID_C216&MI_00\A"
U0 = r"USB\VID_046D&PID_C216\A"
HUB = r"USB\ROOT_HUB30\4&1"
HX = r"HID\VID_045E&PID_028E\1"
UX = r"USB\VID_045E&PID_028E\B"
BUS = r"ROOT\ViGEmBus\0000"
HO = r"HID\ORPHAN\1"
HV = r"HID\VID_1234&PID_BEAD\1"
UV = r"USB\VID_1234&PID_BEAD\C"
PARENTS = {H0: MI, H1: MI, MI: U0, U0: HUB, HX: UX, UX: BUS, HO: "", HV: UV}
DESCS = {
    MI: "USB Composite Device", U0: "USB Input Device", HUB: "USB Root Hub (USB 3.0)",
    BUS: "Virtual Gamepad Emulation Bus", UX: "Controller (XBOX 360 For Windows)",
    UV: "vJoy Device",
}
GROUPS = [
    {"instanceId": H0, "instanceIds": [H0, H1], "gamingIds": [H0], "name": "Logitech Pad"},
    {"instanceId": HX, "instanceIds": [HX], "name": ""},
    {"instanceId": HO, "instanceIds": [HO], "name": "Orphan"},
    {"instanceId": HV, "instanceIds": [HV], "gamingIds": [], "name": "vJoy"},
    {"instanceId": HV, "instanceIds": [HV], "gamingIds": [HV], "name": None},
]
hh._parent_instance = lambda instance: PARENTS.get(instance, "")
hh._device_description = lambda instance: DESCS.get(instance, "") if instance else ""
out["rows_from_groups"] = {
    "parents": PARENTS, "descriptions": DESCS, "groups": GROUPS,
    "rows": dr._rows_from_groups(GROUPS),
}

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
