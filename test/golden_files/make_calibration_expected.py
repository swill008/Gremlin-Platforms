# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Calibration backend tests (J2-W2A).

python test/golden_files/make_calibration_expected.py <repo root> test/golden_files/calibration_expected.json
(run with a temporary USERPROFILE; it sets one itself; the modules folder is a temp
folder and the device list, the driver's axes and the settings are fakes).

For each scenario (module folders as files, connected sticks, axes the driver reports,
older calibration data in the settings) it records what `rust_install._CalibrationBackend`
(over `gremlin.modules.calibration`, `store`, `registry`) answers: `modules()`,
`device_id_key`, `open`, `claimed_axes`, `saved_curve`, `module_file_path`, and the file
after a `write_axes` (the result and the module.json it leaves)."""

import json
import os
import pathlib
import shutil
import sys
import tempfile
from types import SimpleNamespace
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="calibration-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import device_initialization as di  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.modules import calibration, hardware, registry, store  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

A = "{6F1D2B61-D5A0-11CF-BFC7-444553540000}"
B = "{AB1D2B61-D5A0-11CF-BFC7-444553540001}"
C = "{CC1D2B61-D5A0-11CF-BFC7-444553540002}"
ID = lambda g: g.strip("{}").replace("-", "")  # noqa: E731
GOOD = [-100, 0, 0, 30000, True]


def folder(name, module, id_=None):
    """A device folder: module is a dict, text or None (no module.json)."""
    return {"name": name, "module": module, "id": id_}


SCENARIOS = {
    "one_stick_with_folder": {
        "folders": [folder("pJoy Pro", {"device": "pJoy Pro", "direction": "source", "boundGuidLocal": A,
                                         "claim": {"buttons": [1], "axes": [3, 1], "hats": [], "keys": []},
                                         "calibration": {"1": GOOD, "2": [5, 0, 0, 5, True], "3": [-1, 0, 0, 1, False]}}, ID(A))],
        "sticks": [["pJoy Pro", A]], "axes": {A: [2, 1, 9]},
        "config": {A: {"2": [-7, 0, 0, 7, True], "4": [-9, 1, 2, 9, False]}},
    },
    "twins": {
        "folders": [
            folder("pJoy Pro", {"device": "pJoy Pro", "boundGuidLocal": A, "calibration": {"1": [-100, 0, 0, 30000, True]}}, ID(A)),
            folder("pJoy Pro (2)", {"device": "pJoy Pro (2)", "boundGuidLocal": B, "calibration": {"1": [-200, 0, 0, 30000, True]}}, ID(B)),
        ],
        "sticks": [["pJoy Pro", A], ["pJoy Pro (2)", B]], "axes": {A: [1], B: [1, 2]}, "config": {},
    },
    "two_sticks_on_one_file": {
        "folders": [folder("Stick", {"device": "Stick", "direction": "source"})],
        "sticks": [["Stick", A], ["Stick", B]], "axes": {A: [1], B: [1]}, "config": {},
    },
    "internal_input_and_output_names": {
        "folders": [
            folder("Keyboard", {"device": "Keyboard"}, ID(A)),
            folder("OSC", {"device": "OSC"}, ID(B)),
            folder("vJoy Device 1", {"device": "vJoy Device 1", "direction": "dest", "boundGuidLocal": C}, ID(C)),
        ],
        "sticks": [["Keyboard", A], ["OSC", B], ["vJoy Device 1", C], ["No Folder", "{11111111-2222-3333-4444-555555555555}"]],
        "axes": {}, "config": {},
    },
    "missing_and_damaged_files": {
        "folders": [
            folder("Broken Stick", "{ this is not json", ID(A)),
            folder("Empty Stick", None, ID(B)),
            folder("Array Stick", "[1, 2]", ID(C)),
        ],
        "sticks": [["Broken Stick", A], ["Empty Stick", B], ["Array Stick", C]], "axes": {A: [1], B: [1], C: [1]}, "config": {},
    },
    "stick_found_by_name_is_rebound": {
        "folders": [folder("Old Name Stick", {"device": "Old Name Stick", "boundGuidLocal": "{99999999-9999-9999-9999-999999999999}"})],
        "sticks": [["Old Name Stick", A]], "axes": {A: [1, 2, 3]}, "config": {},
    },
    "calibration_entry_is_not_a_table": {
        "folders": [folder("pJoy Pro", {"device": "pJoy Pro", "boundGuidLocal": A, "calibration": [1, 2]}, ID(A))],
        "sticks": [["pJoy Pro", A]], "axes": {A: [1]}, "config": {},
    },
    "calibration_entry_is_not_a_table_with_older_data": {
        "folders": [folder("pJoy Pro", {"device": "pJoy Pro", "boundGuidLocal": A, "calibration": [1, 2]}, ID(A))],
        "sticks": [["pJoy Pro", A]], "axes": {A: [1]},
        "config": {A: {"2": [-7, 0, 0, 7, True], "4": [-9, 1, 2, 9, False]}},
    },
    "sorted_by_lower_case_name": {
        "folders": [
            folder("b stick", {"device": "b stick", "boundGuidLocal": A}, ID(A)),
            folder("A Stick", {"device": "A Stick", "boundGuidLocal": B}, ID(B)),
        ],
        "sticks": [["b stick", A], ["A Stick", B]], "axes": {}, "config": {},
    },
}

WRITES = [
    [[1, -100, -5, 5, 100, True], [2, 0, 0, 0, 50, False]],
    [[1, 100, 0, 0, -100, True]],
    [[1, -100, 50, 0, 100, True]],
    [],
]
PROBE_AXES = [1, 2, 3, 4, 5]


def make_files(root, folders):
    for f in folders:
        d = root / f["name"]
        d.mkdir(parents=True)
        if f["id"]:
            (d / "device.json").write_text(json.dumps({"id": f["id"], "name": f["name"]}), encoding="utf-8")
        m = f["module"]
        if m is None:
            continue
        (d / "module.json").write_text(m if isinstance(m, str) else json.dumps(m, indent=2), encoding="utf-8")


def saved(backend, key, guid, axis):
    """What the Rust window's adapter gets: a raising call is logged and reads as the
    default curve (`PyCalibrationBackend::call`)."""
    try:
        return list(backend.saved_curve(key, guid, axis))
    except Exception:
        return [-32768, 0, 0, 32767, True]


def run(name, sc):
    root = tmp / name
    mods = root / "modules"
    mods.mkdir(parents=True)
    make_files(mods, sc["folders"])
    sticks = [SimpleNamespace(name=n, device_guid=g, is_virtual=False) for n, g in sc["sticks"]]
    axes = {g: v for g, v in sc["axes"].items()}

    def device_info(device_id):
        key = ID(str(device_id).upper()).lower()
        for g, v in axes.items():
            if ID(g).lower() == key.replace("-", ""):
                return SimpleNamespace(axis_count=len(v), axis_map=[SimpleNamespace(axis_index=i) for i in v])
        raise ValueError("not connected")

    cfg = Configuration()
    import uuid
    # The settings are one object for the whole run: back to nothing stored.
    for g in (A, B, C):
        for axis in PROBE_AXES:
            cfg.init_calibration(uuid.UUID(g), axis)
            cfg.set_calibration(uuid.UUID(g), axis, (-32768, 0, 0, 32767, True))
    for g, per_axis in sc["config"].items():
        for axis, curve in per_axis.items():
            import uuid
            cfg.init_calibration(uuid.UUID(g), int(axis))
            cfg.set_calibration(uuid.UUID(g), int(axis), tuple(curve))
    with (
        mock.patch.object(store, "folder", lambda: mods),
        mock.patch.object(di, "physical_devices", lambda: sticks),
        mock.patch.object(di, "vjoy_devices", lambda: []),
        mock.patch.object(di, "output_vjoy_devices", lambda: []),
        mock.patch.object(calibration, "physical_devices", lambda: sticks),
        mock.patch.object(hardware, "device_info", device_info),
    ):
        try:
            registry._cache_clear()  # type: ignore[attr-defined]
        except Exception:
            pass
        backend = rust_install._CalibrationBackend()
        rows = backend.modules()
        out = {"rows": [list(r) for r in rows]}
        keys = [r[2] for r in rows] + ["nothing", "  "]
        out["probe"] = {}
        for key in keys:
            entry = {
                "path": backend.module_file_path(key),
                "open": None, "claimed": backend.claimed_axes(key),
            }
            o = backend.open(key)
            if o is not None:
                entry["open"] = [o[0], [list(a) for a in o[1]]]
            guid = next((r[3] for r in rows if r[2] == key), A)
            entry["saved"] = {str(a): saved(backend, key, str(guid).strip("{}"), a) for a in PROBE_AXES}
            out["probe"][key] = entry
        out["id_keys"] = {f"{n}|{g}": backend.device_id_key(n, g) for n, g in sc["sticks"]}
        out["id_keys"]["pJoy Pro|"] = backend.device_id_key("pJoy Pro", "")
        writes = []
        for key in [r[2] for r in rows][:2] + ["nothing"]:
            for w in WRITES:
                path = next((r[4] for r in rows if r[2] == key), "")
                before = pathlib.Path(path).read_bytes() if path and pathlib.Path(path).exists() else None
                try:
                    ok = backend.write_axes(key, [tuple(a) for a in w])
                except Exception:
                    ok = False  # `PyCalibrationBackend::call`: a raising call is false
                after = None
                if path and pathlib.Path(path).exists():
                    try:
                        after = json.loads(pathlib.Path(path).read_text(encoding="utf-8"))
                    except ValueError:
                        after = "unreadable"
                writes.append({"key": key, "axes": w, "ok": bool(ok), "after": after})
        out["writes"] = writes
    # Forget the older data again for the next scenario.
    return out


def main():
    result = {}
    for name, sc in SCENARIOS.items():
        result[name] = {"input": sc, "expected": run(name, sc)}
        cfg = Configuration()
    OUT.write_text(json.dumps(result, indent=1, sort_keys=True), encoding="utf-8")
    shutil.rmtree(tmp, ignore_errors=True)


main()
