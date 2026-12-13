# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the Python Trace tab models (TraceTree, TraceLines, TraceView,
TraceSwitch and the Program snapshot in gremlin/ui/trace_model.py) do for scripted scenarios
over a fake `gremlin.trace`. The Rust rules in trace_window.rs replay the same scenarios.

Run from the repo root with the Poetry venv Python:
    python native/crates/ui/src/trace_window/testdata/gen_golden.py
The Python model is read from `frozen_trace_model.py` beside this file."""

# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, ANN205, ANN401, E402, E501, I001, F401

from __future__ import annotations

import importlib.util
import json
import os
import sys
import tempfile
import types
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE
while not (ROOT / "gremlin").is_dir():
    ROOT = ROOT.parent
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="h16_home_")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.config  # noqa: E402
import gremlin.shared_state  # noqa: E402
import gremlin.util  # noqa: E402


def load_model():
    frozen = HERE / "frozen_trace_model.py"
    path = frozen if frozen.exists() else ROOT / "gremlin" / "ui" / "trace_model.py"
    spec = importlib.util.spec_from_file_location("frozen_trace_model", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules["frozen_trace_model"] = mod
    spec.loader.exec_module(mod)
    return mod


tm = load_model()

OSC_AREAS = ("receive", "inputs", "output", "feedback", "setup")
OSC_AREA_NAMES = {
    "receive": "Receive", "inputs": "Inputs", "output": "Output",
    "feedback": "Feedback", "setup": "Setup and files",
}


class FakePath:
    def __init__(self, fake, name):
        self.fake, self.name = fake, name

    def with_name(self, name):
        return FakePath(self.fake, name)

    def is_file(self):
        return self.fake.s["main"] if self.name == "trace.log" else self.fake.s["older"] is not None

    def stat(self):
        if self.name == "trace.log":
            raise OSError
        if self.fake.s["older"] == "error":
            raise OSError
        return types.SimpleNamespace(st_size=self.fake.s["older"])

    @property
    def parent(self):
        return "LOGS"

    def __str__(self):
        return "LOGS/" + self.name


class FakeTrace:
    RAW, WIRING, OUTPUT, BLOCKED, EVENT = "RAW", "WIRING", "OUTPUT", "BLOCKED", "EVENT"
    HIDHIDE, SCREEN_SAVER, WINDOW, OSC = "HIDHIDE", "SCREEN SAVER", "WINDOW", "OSC"
    TIMING, OUT_OF_STEP = "TIMING", "OUT OF STEP"
    FILE_NAME = "trace.log"
    MAX_MB_CHOICES = (5, 10, 25, 50, 100, 250)
    AXIS_RATE_CHOICES = (10, 8, 6, 4, 3, 2, 1)
    OSC_AREAS = OSC_AREAS
    OSC_AREA_NAMES = OSC_AREA_NAMES

    def __init__(self):
        self.callbacks = []
        self.run_hint = [None]
        self.calls = []
        self.s = {
            "enabled": False, "since": None, "now": 1000.0, "notice": "", "lines": [],
            "version": 0, "size": 0, "main": False, "older": None, "max_mb": 5,
            "axis_rate": 10.0, "keep_on": False, "ticks": {}, "oos": set(),
            "hidhide": False, "ss": False, "window": False, "timing": False,
            "osc": set(), "clear_error": "", "devices": [],
        }

    # state the model reads
    def enabled(self):
        return self.s["enabled"]

    def since(self):
        return self.s["since"]

    def notice(self):
        return self.s["notice"]

    def file_size(self):
        return self.s["size"]

    def file_path(self):
        return FakePath(self, "trace.log")

    def max_mb(self):
        return self.s["max_mb"]

    def axis_rate(self):
        return self.s["axis_rate"]

    def version(self):
        return self.s["version"]

    def lines(self):
        return [tuple(x) for x in self.s["lines"]]

    def keep_on(self):
        return self.s["keep_on"]

    def device_ticks(self, uid):
        row = self.s["ticks"].get(uid, {})
        return {
            "all": row.get("all", False), "axis": set(row.get("axis", ())),
            "button": set(row.get("button", ())), "hat": set(row.get("hat", ())),
        }

    def ticked_devices(self):
        return [u for u, r in self.s["ticks"].items()
                if r.get("all") or r.get("axis") or r.get("button") or r.get("hat")]

    def oos_ticked(self, uid):
        return uid in self.s["oos"]

    def hidhide_ticked(self):
        return self.s["hidhide"]

    def screen_saver_ticked(self):
        return self.s["ss"]

    def window_ticked(self):
        return self.s["window"]

    def timing_ticked(self):
        return self.s["timing"]

    def osc_ticked(self):
        return [a for a in OSC_AREAS if a in self.s["osc"]]

    def on_change(self, cb):
        self.callbacks.append(cb)

    def fire(self):
        for cb in list(self.callbacks):
            cb()

    # what the model changes
    def set_enabled(self, on):
        self.calls.append(["set_enabled", on])
        self.s["enabled"] = on
        self.s["since"] = self.s["now"] if on else None
        self.fire()

    def set_keep_on(self, on):
        self.calls.append(["set_keep_on", on])
        self.s["keep_on"] = on

    def set_device(self, dev, on):
        self.calls.append(["set_device", dev, on])
        row = self.s["ticks"].setdefault(dev, {})
        row["all"] = on
        if not on:
            row["axis"], row["button"], row["hat"] = [], [], []

    def set_tick(self, dev, kind, index, on):
        self.calls.append(["set_tick", dev, kind, index, on])
        row = self.s["ticks"].setdefault(dev, {})
        cur = set(row.get(kind, ()))
        (cur.add if on else cur.discard)(index)
        row[kind] = sorted(cur)

    def set_oos(self, dev, on):
        self.calls.append(["set_oos", dev, on])
        (self.s["oos"].add if on else self.s["oos"].discard)(dev)

    def set_hidhide(self, on):
        self.calls.append(["set_hidhide", on])
        self.s["hidhide"] = on

    def set_screen_saver(self, on):
        self.calls.append(["set_screen_saver", on])
        self.s["ss"] = on

    def set_window(self, on):
        self.calls.append(["set_window", on])
        self.s["window"] = on

    def set_timing(self, on):
        self.calls.append(["set_timing", on])
        self.s["timing"] = on

    def set_osc(self, area, on):
        self.calls.append(["set_osc", area, on])
        (self.s["osc"].add if on else self.s["osc"].discard)(area)

    def set_osc_all(self, on):
        self.calls.append(["set_osc_all", on])
        self.s["osc"] = set(OSC_AREAS) if on else set()

    def clear_notice(self):
        self.calls.append(["clear_notice"])
        self.s["notice"] = ""

    def clear_view(self):
        self.calls.append(["clear_view"])
        self.s["lines"] = []
        self.s["version"] += 1

    def clear_file(self):
        self.calls.append(["clear_file"])
        if self.s["clear_error"]:
            return self.s["clear_error"]
        self.s["lines"] = []
        self.s["version"] += 1
        self.s["size"], self.s["main"], self.s["older"] = 0, False, None
        return ""

    def set_max_mb(self, text):
        self.calls.append(["set_max_mb", text])
        try:
            n = int(text)
        except ValueError:
            return "Max size must be a whole number of MB."
        if not 1 <= n <= 1000:
            return "Max size must be 1 to 1000 MB."
        self.s["max_mb"] = n
        return ""

    def set_axis_rate(self, text):
        self.calls.append(["set_axis_rate", text])
        try:
            r = float(text)
        except ValueError:
            return "Axis lines must be a number per second."
        if not 0.1 <= r <= 50.0:
            return "Axis lines must be 0.1 to 50 per second."
        self.s["axis_rate"] = r
        return ""


class FakeDatetime:
    @staticmethod
    def fromtimestamp(t):
        return types.SimpleNamespace(strftime=lambda fmt: f"T{t:.0f}")


OPENED: list = []
CLIP: list = []


class FakeGui:
    class QDesktopServices:
        @staticmethod
        def openUrl(url):
            OPENED.append(url.toLocalFile())

    class QGuiApplication:
        @staticmethod
        def clipboard():
            return types.SimpleNamespace(setText=lambda text: CLIP.append(text))


def snapshot_view(view):
    tree = [
        [r["kind"], r["text"], r["target"], r["check"], r["count"], r["expanded"],
         r["device"], r["control"], r["index"]]
        for r in view._tree._rows
    ]
    return {
        "tracing": view.tracing, "keepOn": view.keepOn, "sinceText": view.sinceText,
        "notice": view.notice, "hidhide": view.hidhide, "deviceCount": view.deviceCount,
        "controlCount": view.controlCount, "lineCount": view.lineCount,
        "shownCount": view.shownCount, "fileText": view.fileText,
        "fileDetail": view.fileDetail, "hasFile": view.hasFile,
        "clearError": view.clearError, "maxMbChoices": view.maxMbChoices,
        "maxMbText": view.maxMbText, "maxMb": view.maxMb, "maxMbError": view.maxMbError,
        "axisRateChoices": view.axisRateChoices, "axisRateText": view.axisRateText,
        "axisRateError": view.axisRateError, "pointNames": view.pointNames,
        "points": view.points, "pointsText": view.pointsText, "find": view.find,
        "warningsOnly": view.warningsOnly,
        "tree": tree, "lines": [list(r) for r in view._lines.rows],
    }


def run_view(scenario):
    fake = FakeTrace()
    tm.trace = fake
    tm._SIGNALS = None
    devices = []
    targets_by_dev = {}
    tm.connected_devices = lambda: [tuple(d) for d in devices]
    tm.targets = lambda uid: {
        (k.split(":")[0], int(k.split(":")[1])): v
        for k, v in targets_by_dev.get(uid, {}).items()
    }
    tm.time = types.SimpleNamespace(time=lambda: fake.s["now"])
    tm.datetime = FakeDatetime
    tm.QtGui = FakeGui
    view = tm.TraceView()
    switch = tm.TraceSwitch()
    events: list = []
    view.changed.connect(lambda: events.append("view.changed"))
    view.linesAdded.connect(lambda: events.append("linesAdded"))
    switch.changed.connect(lambda: events.append("switch.changed"))
    tree, lines = view._tree, view._lines
    tree.dataChanged.connect(lambda a, b, r=None: events.append(["tree.data", a.row(), b.row()]))
    tree.rowsRemoved.connect(lambda p, a, b: events.append(["tree.remove", a, b]))
    tree.rowsInserted.connect(lambda p, a, b: events.append(["tree.insert", a, b]))
    lines.rowsInserted.connect(lambda p, a, b: events.append(["lines.insert", a, b]))
    lines.modelReset.connect(lambda: events.append(["lines.reset"]))
    steps = []
    for op in scenario["ops"]:
        result = None
        kind = op[0]
        if kind == "devices":
            devices[:] = op[1]
        elif kind == "targets":
            targets_by_dev[op[1]] = op[2]
        elif kind == "lines":
            fake.s["lines"].extend(op[1])
            fake.s["version"] += 1
        elif kind == "lines_set":
            fake.s["lines"] = list(op[1])
            fake.s["version"] += 1
        elif kind == "file":
            fake.s.update(op[1])
        elif kind == "env":
            fake.s[op[1]] = op[2]
        elif kind == "ticks":
            fake.s["ticks"][op[1]] = op[2]
        elif kind == "fire":
            fake.fire()
        elif kind == "set":
            setattr(view, op[1], op[2])
        elif kind == "switch":
            if op[1] == "on":
                switch.on = op[2]
            else:
                switch.toggle()
        elif kind == "noticeLine":
            result = view.noticeLine()
        elif kind == "copyShown":
            CLIP.clear()
            view.copyShown()
            result = CLIP[0]
        elif kind == "showFile":
            OPENED.clear()
            view.showFile()
            result = OPENED[0]
        else:
            getattr(view, kind)(*op[1:])
        steps.append({
            "events": events[:], "state": snapshot_view(view), "result": result,
            "calls": fake.calls[:], "switch": switch.on,
        })
        events.clear()
        fake.calls.clear()
    return {"name": scenario["name"], "ops": scenario["ops"], "steps": steps}


DEV_A = ["dev-a", "Alpha Stick", [1, 2, 4], 3, 1]
DEV_B = ["dev-b", "beta pad", [], 0, 0]
DEV_C = ["dev-c", "Gamma", [1], 2, 2]
L1 = ["10:00:00.100", "Alpha Axis 1", "RAW", "0.50", False]
L2 = ["10:00:00.200", "Alpha Button 1", "WIRING", "→ vJoy 1 Button 1", False]
L3 = ["10:00:00.300", "vJoy 1", "OUTPUT", "Button 1 = 1", False]
L4 = ["10:00:00.400", "vJoy 1", "BLOCKED", "Stale write blocked", True]
L5 = ["10:00:00.500", "HidHide", "HIDHIDE", "Hidden Älpha", True]
L6 = ["10:00:00.600", "Timing", "TIMING", "wait 5 ms", False]

VIEW_SCENARIOS = [
    {"name": "tree", "ops": [
        ["reloadTree"],
        ["devices", [DEV_A, DEV_B, DEV_C]],
        ["reloadTree"],
        ["targets", "dev-a", {"axis:1": "→ vJoy 3 X", "button:2": "→ vJoy 1 B2"}],
        ["toggleOpen", "dev-a"],
        ["toggleOpen", "dev-b"],
        ["setTick", "dev-a", "axis", 2, True],
        ["setTick", "dev-a", "button", 3, True],
        ["setTick", "dev-a", "button", 9, True],
        ["setTick", "dev-a", "hat", 1, True],
        ["setOutOfStep", "dev-a", True],
        ["setDevice", "dev-c", True],
        ["toggleOpen", "dev-c"],
        ["setDevice", "dev-b", True],
        ["setHidhide", True], ["setScreenSaver", True], ["setWindow", True],
        ["setTiming", True],
        ["setOsc", "inputs", True], ["setOsc", "setup", True],
        ["setOscAll", True], ["setOscAll", False],
        ["setDevice", "dev-a", False],
        ["toggleOpen", "dev-a"],
        ["devices", [DEV_C]],
        ["reloadTree"],
        ["devices", []],
        ["reloadTree"],
    ]},
    {"name": "lines_and_filters", "ops": [
        ["refresh"],
        ["lines", [L1, L2, L3]],
        ["refresh"], ["refresh"],
        ["lines", [L4, L5, L6]],
        ["refresh"],
        ["noticeLine"],
        ["set", "warningsOnly", True],
        ["noticeLine"],
        ["set", "warningsOnly", True],
        ["set", "warningsOnly", False],
        ["set", "find", "  ALPHA "],
        ["set", "find", "äLPHA"],
        ["set", "find", "vjoy 1 button"],
        ["set", "find", ""],
        ["setPoint", "Raw", False],
        ["setPoint", "Output", False],
        ["setPoint", "Nope", False],
        ["setPoint", "Raw", True],
        ["setPoint", "Wiring", False], ["setPoint", "Event", False],
        ["setPoint", "HidHide", False], ["setPoint", "Screen Saver Mode", False],
        ["setPoint", "Window", False], ["setPoint", "OSC", False],
        ["setPoint", "Timing", False], ["setPoint", "Out of step", False],
        ["setPoint", "Raw", False],
        ["setPoint", "Raw", True], ["setPoint", "Wiring", True], ["setPoint", "Output", True],
        ["setPoint", "Event", True], ["setPoint", "HidHide", True],
        ["setPoint", "Screen Saver Mode", True], ["setPoint", "Window", True],
        ["setPoint", "OSC", True], ["setPoint", "Timing", True],
        ["setPoint", "Out of step", True],
        ["copyShown"],
        ["clearView"],
        ["lines", [L1]],
        ["refresh"],
        ["lines_set", [L2, L3]],
        ["refresh"],
        ["lines_set", [L2, L3, L4]],
        ["refresh"],
    ]},
    {"name": "switch_and_status", "ops": [
        ["refresh"],
        ["env", "now", 1010.0],
        ["set", "tracing", True],
        ["env", "now", 1075.0],
        ["refresh"],
        ["env", "now", 4700.0],
        ["refresh"],
        ["switch", "toggle"],
        ["switch", "on", True],
        ["switch", "on", False],
        ["set", "keepOn", True],
        ["set", "keepOn", False],
        ["env", "notice", "Trace file is full"],
        ["refresh"],
        ["dismissNotice"],
        ["env", "size", 3 * 1024 * 1024 + 123456],
        ["file", {"main": True, "older": 2048}],
        ["refresh"],
        ["env", "size", 900],
        ["file", {"main": False, "older": "error"}],
        ["refresh"],
        ["file", {"main": False, "older": None}],
        ["refresh"],
        ["env", "size", 5000],
        ["file", {"main": True, "older": None}],
        ["refresh"],
        ["showFile"],
        ["file", {"main": False, "older": None}],
        ["showFile"],
        ["fire"],
    ]},
    {"name": "options", "ops": [
        ["setMaxMb", "25 MB"], ["setMaxMb", " 100 "], ["setMaxMb", "0"],
        ["setMaxMb", "abc"], ["setMaxMb", "1000 MB"], ["setMaxMb", "7"],
        ["setAxisRate", "2 per second"], ["setAxisRate", "0.5"], ["setAxisRate", "0"],
        ["setAxisRate", "x"], ["setAxisRate", "50"], ["setAxisRate", "0.1 per second"],
        ["env", "axis_rate", 0.25], ["refresh"],
        ["env", "axis_rate", 1234567.0], ["refresh"],
        ["env", "axis_rate", 0.00001234], ["refresh"],
        ["env", "axis_rate", 12.5], ["refresh"],
        ["lines", [L1]], ["refresh"],
        ["env", "clear_error", "trace.log: in use"],
        ["clearFile"],
        ["dismissClearError"],
        ["env", "clear_error", ""],
        ["file", {"main": True, "older": 10, "size": 4096}],
        ["clearFile"],
    ]},
]


class FakeConfig:
    store: dict = {}

    def value(self, *key):
        v = FakeConfig.store.get(tuple(key), "")
        if isinstance(v, Exception):
            raise v
        return v


def snapshot_cases():
    out = []
    fake = FakeTrace()
    tm.trace = fake
    gremlin.config.Configuration = FakeConfig
    vfile = Path(tempfile.mkdtemp(prefix="h16_ver_")) / "version.json"
    gremlin.util.resource_path = lambda name: str(vfile)
    cases = [
        dict(version="1.2.3", build="abc123", fpath="C:\\p\\My Profile.xml", has_profile=True,
             run_hint=None, running_profile=False, wnr=True, level="ALL",
             devices=2, flags=["hidhide", "window"], osc=["inputs", "feedback"], keep=True),
        dict(version="1.2.3", build="", fpath="", has_profile=True, run_hint=True,
             running_profile=False, wnr=False, level="Off", devices=0, flags=[], osc=[],
             keep=False),
        dict(version="9", build="x", fpath=None, has_profile=False, run_hint=False,
             running_profile=True, wnr="yes", level=None, devices=1,
             flags=["ss", "timing"], osc=["receive"], keep=False),
    ]
    for case in cases:
        gremlin.util.get_code_version = lambda c=case: c["version"]
        if case["build"]:
            vfile.write_text(json.dumps({"commit": case["build"]}), encoding="utf-8")
        elif vfile.exists():
            vfile.unlink()
        profile = (
            types.SimpleNamespace(fpath=case["fpath"]) if case["has_profile"] else None
        )
        gremlin.shared_state.running_profile = profile if case["running_profile"] else None
        gremlin.shared_state.current_profile = profile if not case["running_profile"] else None
        fake.run_hint[0] = case["run_hint"]
        FakeConfig.store = {
            ("global", "general", "log-when-not-responding"): case["wnr"],
            ("global", "general", "log-level"):
                case["level"] if case["level"] is not None else KeyError("x"),
        }
        fake.s["ticks"] = {f"d{i}": {"all": True} for i in range(case["devices"])}
        fake.s.update(hidhide="hidhide" in case["flags"], ss="ss" in case["flags"],
                      window="window" in case["flags"], timing="timing" in case["flags"],
                      osc=set(case["osc"]), keep_on=case["keep"])
        out.append({"case": case, "lines": tm._program_snapshot()})
    return out


def size_cases():
    sizes = [0, 1, 1023, 1024, 1536, 1024 * 1024 - 1, 1024 * 1024, 5 * 1024 * 1024 + 52428,
             123456789]
    secs = [-5, 0, 7, 59.9, 60, 61, 3599, 3600, 3661, 86400 + 5]
    return {
        "size": [[s, tm._size_text(s)] for s in sizes],
        "running": [[s, tm._running_text(s)] for s in secs],
        "check": [[n, t, tm._check(n, t)] for n in (-1, 0, 1, 2, 3, 5) for t in (-1, 0, 1, 3)],
    }


def main():
    golden = {
        "view": [run_view(s) for s in VIEW_SCENARIOS],
        "snapshot": snapshot_cases(),
        "pure": size_cases(),
    }
    out = HERE / "golden.json"
    out.write_text(json.dumps(golden, ensure_ascii=False, indent=1), encoding="utf-8")
    print("wrote", out)


if __name__ == "__main__":
    main()
