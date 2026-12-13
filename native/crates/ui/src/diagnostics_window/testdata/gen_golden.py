# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the Python Diagnostics model (gremlin/ui/diagnostics.py) and
red debug mode's `is_active` / `normalize_level` (gremlin/ui/debug_mode.py,
gremlin/log_level.py) do over fakes. The Rust rules in diagnostics_window.rs replay it.

Run from the repo root with the Poetry venv Python:
    python native/crates/ui/src/diagnostics_window/testdata/gen_golden.py
The models are read from `frozen_*.py` beside this file."""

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
import gremlin.diagnostics  # noqa: E402
import gremlin.log_feed  # noqa: E402
import gremlin.log_level  # noqa: E402
import gremlin.threads  # noqa: E402
import gremlin.trace  # noqa: E402

APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def load(name):
    frozen = HERE / f"frozen_{name}.py"
    path = frozen if frozen.exists() else ROOT / "gremlin" / "ui" / f"{name}.py"
    spec = importlib.util.spec_from_file_location(f"frozen_{name}", path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[f"frozen_{name}"] = mod
    spec.loader.exec_module(mod)
    return mod


diag = load("diagnostics")
dbg = load("debug_mode")

STATE = {"fail_collect": False, "fail_start": False, "jobs": [], "collects": [], "starts": []}


def fake_collect(include):
    STATE["collects"].append(include)
    if STATE["fail_collect"]:
        raise RuntimeError("collect broke")
    return "plan"


def fake_failure_text(dest, exc=None):
    return f"Could not save {Path(dest).name}"


def fake_save(plan, dest):
    return True, "saved"


def fake_start(name, fn, *args):
    if STATE["fail_start"]:
        raise RuntimeError("no thread")
    STATE["starts"].append([name, Path(args[1]).name])
    STATE["jobs"].append((fn, args))


def snapshot(model):
    return {"busy": model.busy, "message": model.message}


def run_diag(scenario):
    for k in ("fail_collect", "fail_start"):
        STATE[k] = False
    STATE["jobs"].clear()
    STATE["collects"].clear()
    STATE["starts"].clear()
    diag.diagnostics.collect = fake_collect
    diag.diagnostics.failure_text = fake_failure_text
    diag.diagnostics.save = fake_save
    gremlin.threads.start = fake_start
    model = diag.Diagnostics()
    events: list = []
    model.busyChanged.connect(lambda: events.append("busyChanged"))
    model.saved.connect(lambda ok, msg: events.append(["saved", ok, msg]))
    steps = []
    for op in scenario["ops"]:
        result = None
        if op[0] == "save":
            try:
                result = model.saveAsync(op[1], op[2])
            except Exception as exc:
                result = f"raised: {type(exc).__name__}: {exc}"
        elif op[0] == "flag":
            STATE[op[1]] = op[2]
        elif op[0] == "run_job":
            fn, args = STATE["jobs"].pop(0)
            fn(*args)
            APP.processEvents()
        elif op[0] == "finish":  # a result for a job (worker's done) with chosen values
            model._finish(op[1], op[2])
        else:
            raise AssertionError(op)
        steps.append({
            "events": events[:], "state": snapshot(model), "result": result,
            "collects": STATE["collects"][:], "starts": STATE["starts"][:],
        })
        events.clear()
        STATE["collects"].clear()
        STATE["starts"].clear()
    return {"name": scenario["name"], "ops": scenario["ops"], "steps": steps}


SCENARIOS = [
    {"name": "save_flow", "ops": [
        ["save", "out", True],
        ["save", "other", False],
        ["run_job"],
        ["save", "dir/out.ZIP", False],
        ["run_job"],
        ["save", "plain.txt", True],
        ["run_job"],
        ["save", ".zip", False],
        ["save", "a.", False],
        ["run_job"],
        ["save", "a.", False],
        ["run_job"],
    ]},
    {"name": "failures", "ops": [
        ["flag", "fail_collect", True],
        ["save", "x", True],
        ["flag", "fail_collect", False],
        ["flag", "fail_start", True],
        ["save", "y", True],
        ["flag", "fail_start", False],
        ["save", "", True],
        ["save", "   ", True],
        ["save", "ok", True],
        ["finish", False, "Could not write"],
    ]},
]

CFG = {"store": {}}


class FakeConfig:
    def exists(self, *key):
        return tuple(key) in CFG["store"]

    def value(self, *key):
        return CFG["store"][tuple(key)]


def debug_cases():
    gremlin.config.Configuration = FakeConfig
    out = []
    key = ("global", "general", "log-level")
    for feed in (False, True):
        for tracing in (False, True):
            for stored in (None, "ALL", "all", " Debug ", "Warn", "info", "Off", "bogus",
                           "", "ERROR", "WARNING", "wArNiNg"):
                CFG["store"] = {} if stored is None else {key: stored}
                gremlin.log_feed.active = lambda f=feed: f
                gremlin.trace.enabled = lambda t=tracing: t
                out.append({
                    "feed": feed, "trace": tracing, "stored": stored,
                    "active": dbg.is_active(),
                })
    return out


def normalize_cases():
    values = [None, "", " ", "ALL", "all", "All", " debug ", "DEBUG", "Warn", "warn", "WARN",
              "warning", "Warning", "wArNiNg", "info", "INFO", "Off", "off", "OFF", "error",
              "Error", "critical", "bogus", "0", "ß", "éRROR"]
    return [[v, gremlin.log_level.normalize_level(v)] for v in values]


def main():
    golden = {
        "diagnostics": [run_diag(s) for s in SCENARIOS],
        "debug_active": debug_cases(),
        "normalize": normalize_cases(),
    }
    out = HERE / "golden.json"
    out.write_text(json.dumps(golden, ensure_ascii=False, indent=1), encoding="utf-8")
    print("wrote", out)


if __name__ == "__main__":
    main()
