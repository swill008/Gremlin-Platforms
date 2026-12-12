# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Drivers backend tests (J2-W4A).

python test/golden_files/make_drivers_backend.py <repo root> test/golden_files/drivers_backend.json
(run with a temporary USERPROFILE; it sets one itself; nothing here runs vJoyConfig, starts
the helper or restarts Windows: `driver_jobs.real_runner` is a scripted fake).

It drives `rust_install._DriversBackend` (the Python class the Rust `RustDriversBackend`
replaces) over scripted vJoyConfig answers and records, per scenario, the commands the
runner was given and what `vjoy_devices()` and `busy_ids()` answer (or the error text)."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="drivers-backend-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ["ProgramFiles"] = r"C:\Program Files"
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import driver_jobs  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

BACKEND = rust_install._DriversBackend
EXE = os.path.join(r"C:\Program Files","vJoy", "x64", "vJoyConfig.exe")


def report(device_id, axes="X Y Z Rx Ry Rz Sl0 Sl1", buttons=128, cont=4, disc=0):
    return (
        "\n\n\n" + "=" * 72 + f"\nDevice:\t\t\t{device_id}" + "\nState:\t\t\tFREE"
        + f"\nButtons:\t\t{buttons}" + f"\nDescrete POVs:\t\t{disc}"
        + f"\nContinous POVs:\t\t{cont}" + f"\nAxes:\t\t\t{axes} - - - - - - - - "
        + "\nFFB Effects:\t\tNone\n\n" + "=" * 72 + "\n"
    )


def listing(*pairs):
    return "".join(f"\nDevice {i}:\tStatus: {w}" for i, w in pairs) + "\n"


SCENARIOS = {
    "two_free": {
        "-t": [0, listing((1, "FREE"), (2, "FREE"))],
        "-t 1": [0, report(1)],
        "-t 2": [0, report(2, axes="X Y Z - - - - -", buttons=32, cont=1)],
    },
    "mixed_states": {
        "-t": [0, listing((1, "FREE"), (2, "OWNED"), (3, "MISSING"), (4, "UNKNOWN"), (5, "BUSY"),
                          (6, "busy"))],
        "-t 1": [0, report(1)], "-t 2": [0, report(2, buttons=8)], "-t 5": [0, report(5, cont=0)],
        "-t 6": [0, report(6, axes="X - Z - - - - -")],
    },
    "none": {"-t": [0, ""]},
    "runner_fails": {"-t": [-1, "no answer after 60 s"]},
    "report_missing": {"-t": [0, listing((1, "FREE"), (2, "FREE"))], "-t 1": [0, report(1)],
                       "-t 2": [-1, "boom"]},
    "report_for_another_device": {"-t": [0, listing((1, "FREE"))], "-t 1": [0, report(2)]},
    "duplicate_line_last_wins": {
        "-t": [0, listing((1, "FREE"), (1, "BUSY"), (2, "OWNED"), (2, "FREE"))],
        "-t 1": [0, report(1)], "-t 2": [0, report(2)],
    },
}

out = []
for name, script in SCENARIOS.items():
    seen = []

    def fake(command, timeout, script=script, seen=seen):
        key = " ".join(command[1:])
        seen.append([command[0], key, timeout])
        if key not in script:
            return -1, "unexpected " + key
        code, text = script[key]
        return code, text

    driver_jobs.real_runner = fake
    entry = {"name": name, "script": script}
    for method in ("vjoy_devices", "busy_ids"):
        seen.clear()
        try:
            got = getattr(BACKEND, method)()
            got = [list(map(lambda v: list(v) if isinstance(v, tuple) else v, d)) for d in got] \
                if method == "vjoy_devices" else list(got)
            entry[method] = {"result": got, "error": None, "commands": [c[:] for c in seen]}
        except Exception as exc:  # noqa: BLE001
            entry[method] = {"result": None, "error": str(exc), "commands": [c[:] for c in seen]}
    out.append(entry)

OUT.write_text(json.dumps({"exe": EXE, "scenarios": out}, indent=1, ensure_ascii=False) + "\n",
               encoding="utf-8")
print(f"wrote {OUT}")
