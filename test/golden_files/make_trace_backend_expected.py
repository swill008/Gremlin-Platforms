# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Trace tab backend tests (J2-W5).

python test/golden_files/make_trace_backend_expected.py <repo root> test/golden_files/trace_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; it reads and writes only its own
temporary folder).

Runs the calls the Rust Trace tab models make on `rust_install._TraceBackend` over the real
`gremlin.trace` (its settings in a temporary profile, its file in a temporary logs folder, a
fixed program clock, TZ=XYZ-5) with `trace_targets` faked, and records every answer.
Paths of the temporary folder are written as <ROOT>."""

import json
import os
import pathlib
import sys
import tempfile
import time
import uuid

os.environ["TZ"] = "XYZ-5"
ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="tracebk-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
time.tzset() if hasattr(time, "tzset") else None

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock, trace, trace_targets, util  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

logs = tmp / "logs"
logs.mkdir()
util.logs_dir = lambda: logs
clock.now = lambda: 1700000000.25
trace._reset_for_tests()

A = uuid.UUID("11111111-2222-3333-4444-555555555555")
B = uuid.UUID("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
DEVICES = [(A, "Alpha Stick", [1, 2, 3], 12, 1), (B, "beta pedals", [1, 2], 0, 0)]
TARGETS = {A: {("axis", 1): "→ vJoy 1 X", ("button", 3): "→ vJoy 1 Button 3"}, B: {}}
trace_targets.connected_devices = lambda: list(DEVICES)
trace_targets.targets = lambda uid: dict(TARGETS.get(uid, {}))
backend = rust_install._TraceBackend()


def mark(text):
    return str(text).replace(str(tmp), "<ROOT>")


out = {
    "devices": [[str(u), n, a, b, h] for u, n, a, b, h in DEVICES],
    "targets": {str(u): [[k[0], k[1], v] for k, v in t.items()] for u, t in TARGETS.items()},
}


def state():
    return {
        "enabled": backend.enabled(), "since": backend.since(), "max_mb": backend.max_mb(),
        "axis_rate": backend.axis_rate(), "keep_on": backend.keep_on(),
        "file_size": backend.file_size(), "main_is_file": backend.main_is_file(),
        "older_is_file": backend.older_is_file(), "older_size": backend.older_size(),
        "notice": backend.notice(), "file_path": mark(backend.file_path()),
        "lines": [list(l) for l in backend.lines()],
        "hidhide": backend.hidhide_ticked(), "screen_saver": backend.screen_saver_ticked(),
        "window": backend.window_ticked(), "timing": backend.timing_ticked(),
        "osc": backend.osc_ticked(),
    }


def ticks(uid):
    return {"ticks": list(backend.device_ticks(uid)), "oos": backend.oos_ticked(uid)}


out["initial"] = state()
out["now"] = {"hms": backend.local_hms(1700000000.25)}  # now() is time.time(): not recorded

# --- Max size and Axis lines
sizes = []
for text in ["10", "10.0", " 25 ", "0", "1000", "1001", "abc", "", "5.5", "1e1", "nan", "inf", "-3", "1_0"]:
    sizes.append({"text": text, "result": backend.set_max_mb(text), "max_mb": backend.max_mb()})
out["max_mb"] = sizes
rates = []
for text in ["5", "0.1", "0.05", "50", "50.1", " 2.5 ", "abc", "1e1", "nan", "-1", "0.1234", ""]:
    rates.append({"text": text, "result": backend.set_axis_rate(text), "axis_rate": backend.axis_rate()})
out["axis_rate"] = rates

# --- ticks
steps = []
a, b = str(A), str(B)
for label, call in [
    ("set_device_on", lambda: backend.set_device(a, True)),
    ("set_tick_off_clears_all", lambda: backend.set_tick(a, "axis", 2, False)),
    ("set_tick_axis_1", lambda: backend.set_tick(a, "axis", 1, True)),
    ("set_tick_axis_3", lambda: backend.set_tick(a, "axis", 3, True)),
    ("set_tick_button_5", lambda: backend.set_tick(a, "button", 5, True)),
    ("set_tick_hat_0", lambda: backend.set_tick(a, "hat", 0, True)),
    ("set_tick_bad_kind", lambda: backend.set_tick(a, "wheel", 0, True)),
    ("set_tick_bad_device", lambda: backend.set_tick("not a uuid", "axis", 0, True)),
    ("set_tick_b", lambda: backend.set_tick(b, "button", 1, True)),
    ("set_oos_a", lambda: backend.set_oos(a, True)),
    ("set_oos_bad", lambda: backend.set_oos("nope", True)),
    ("set_device_off", lambda: backend.set_device(a, False)),
    ("set_oos_off", lambda: backend.set_oos(a, False)),
    ("set_hidhide", lambda: backend.set_hidhide(True)),
    ("set_screen_saver", lambda: backend.set_screen_saver(True)),
    ("set_window", lambda: backend.set_window(True)),
    ("set_timing", lambda: backend.set_timing(True)),
    ("set_osc_inputs", lambda: backend.set_osc("inputs", True)),
    ("set_osc_receive", lambda: backend.set_osc("receive", True)),
    ("set_osc_bad", lambda: backend.set_osc("nothing", True)),
    ("set_osc_inputs_off", lambda: backend.set_osc("inputs", False)),
    ("set_osc_all_on", lambda: backend.set_osc_all(True)),
    ("set_osc_all_off", lambda: backend.set_osc_all(False)),
    ("set_hidhide_off", lambda: backend.set_hidhide(False)),
    ("keep_on", lambda: backend.set_keep_on(True)),
]:
    call()
    steps.append({"step": label, "a": ticks(a), "b": ticks(b), "bad": ticks("zzz"),
                  "flags": {k: v for k, v in state().items()
                            if k in ("hidhide", "screen_saver", "window", "timing", "osc", "keep_on")}})
out["ticks"] = steps

# --- the view and the file
view = []
backend.set_enabled(True)
view.append({"step": "on", **state()})
backend.clear_view()
view.append({"step": "view_cleared", "lines": [list(l) for l in backend.lines()]})
view.append({"step": "clear_file", "result": backend.clear_file(), **state()})
backend.clear_notice()
view.append({"step": "notice_cleared", "notice": backend.notice()})
backend.set_enabled(False)
view.append({"step": "off", **state()})
out["view"] = view
out["version_moves"] = {"v": backend.version() >= 0}

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
