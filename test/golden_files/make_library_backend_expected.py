# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Device Library backend (LIB-VIEW).

python test/golden_files/make_library_backend_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here).

It rebuilds the module-folder layout of `native/crates/app/src/library_store/testdata/library_store.json`
(two sticks, a twin pair, a vJoy, the Keyboard, a gone stick, a damaged file; the device list is
faked), points the Device Library at a temporary folder, and calls
`rust_install._DeviceLibraryBackend`, Python's own backend class of the Device Library window, for
every method: the reads, each change (rename, describe, save, keep, export, import, delete, remove,
tidy, Copy, Change vJoy Output, Swap, Restore, Undo) and the refusals. Each answer is recorded as
JSON the way `python.rs::json_of_py` reads it (a dict is an object, a list or tuple an array,
anything else its `str()`), with the temporary folders as <modules>, <library>, <profiles> and
<root>, the library list's text and the file names under the library folder after each write.
Keys come from a counter (`prefix-00000001`...), time from a clock the Rust test sets the same."""

import datetime
import hashlib
import json
import os
import pathlib
import re
import shutil
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libbe-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
from gremlin import clock, device_initialization, shared_state, util  # noqa: E402
from gremlin import device_library, library_copy, library_swap  # noqa: E402
from gremlin.modules import hardware, store  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

LAYOUT = json.loads(
    (ROOT / "native/crates/app/src/library_store/testdata/library_store.json").read_text("utf-8")
)["layout"]
shared_state.current_profile = None
modules = tmp / "modules"
modules.mkdir()
for f in LAYOUT:
    p = modules / f["path"]
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_bytes(bytes.fromhex(f["data"]))
util.modules_dir = lambda: modules
library = tmp / "library"
library.mkdir()
device_library.folder = lambda: library
profiles = tmp / "profiles"
profiles.mkdir()
util.profiles_dir = lambda: profiles
exports = tmp / "exports"
exports.mkdir()
shutil.copy(
    ROOT / "native/crates/app/src/library_store/testdata/e2e_in.xml", profiles / "e2e.xml"
)

LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
RIGHT_ID = "12345678-1234-1234-1234-1234567890ab"
TWIN_A = "aaaaaaaa-0000-0000-0000-000000000001"
TWIN_B = "aaaaaaaa-0000-0000-0000-000000000002"
VJOY_ID = "33333333-3333-3333-3333-333333333333"


def dev(name, guid, buttons=0, axes=0, hats=0, virtual=False, vjoy_id=0, axis_map=None):
    return types.SimpleNamespace(
        name=name, device_guid=guid, button_count=buttons, axis_count=axes, hat_count=hats,
        is_virtual=virtual, vjoy_id=vjoy_id,
        axis_map=[types.SimpleNamespace(axis_index=i) for i in (axis_map or [])],
    )


STICKS = [
    dev("Left stick", LEFT_ID, 5, 3, 1, axis_map=[1, 2, 3]),
    dev("Right stick", RIGHT_ID, 6, 2, 1, axis_map=[1, 2]),
    dev("Twin stick", TWIN_A, 4, 2, 0, axis_map=[2, 4]),
    dev("Twin stick", TWIN_B, 4, 2, 0),
]
VJOYS = [dev("vJoy Device", VJOY_ID, 8, 8, 4, virtual=True, vjoy_id=1)]
device_initialization.physical_devices = lambda: list(STICKS)
device_initialization.vjoy_devices = lambda: list(VJOYS)
_all = lambda: STICKS + VJOYS  # noqa: E731


def _info(guid):
    for d in _all():
        if str(d.device_guid).lower() == str(guid).strip().lower():
            return d
    raise ValueError("not connected")


hardware.device_info = _info
hardware.device_connected = lambda guid: any(
    str(d.device_guid).lower() == str(guid).strip().lower() for d in _all()
)

# Time: 2026-12-11 10:30:00 UTC (the Rust test's virtual clock starts there) plus what the
# script adds before each call.
T0 = 1_796_985_000
NOW = [float(T0)]
clock.now = lambda: NOW[0]
device_library._now = lambda: datetime.datetime.fromtimestamp(NOW[0], datetime.timezone.utc).replace(tzinfo=None)
COUNTER = [0]


def _new_key(prefix):
    COUNTER[0] += 1
    return f"{prefix}-{COUNTER[0]:08x}"


device_library._new_key = _new_key
_store_stamp = lambda *_a, **_k: "2026-07-MAR_04_05_06"  # noqa: E731
store.archive_stamp = _store_stamp

be = rust_install._DeviceLibraryBackend()


def jsonable(value):
    if value is None or isinstance(value, (bool, int, str)):
        return value
    if isinstance(value, float):
        return value
    if isinstance(value, dict):
        return {str(k): jsonable(v) for k, v in value.items()}
    if isinstance(value, (list, tuple)):
        return [jsonable(v) for v in value]
    return str(value)


def norm(value):
    text = json.dumps(value)
    for real, name in (
        (str(modules), "<modules>"), (str(library), "<library>"), (str(profiles), "<profiles>"),
        (str(exports), "<exports>"), (str(tmp), "<root>"),
    ):
        for form in (real.replace("\\", "\\\\\\\\"), real, real.replace("\\", "\\\\"), real.replace("\\", "/")):
            text = text.replace(form, name)
    for name in ("<modules>", "<library>", "<profiles>", "<exports>"):
        text = text.replace(name + "\\\\", name + "/")
    return json.loads(STAMP.sub("<stamp>", text))


STAMP = re.compile(r"\d{4}-\d\d-[A-Z]{3}_\d\d_\d\d_\d\d")


def lib_files():
    """The library folder: the list's text, every pack's name (bytes are not stable), the rest by sha1."""
    out = {}
    for p in sorted(library.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(library).as_posix()
        if p.name == "library.json":
            # The list's text is kept as its sha1 (the whole text with LIBBE_FULL=1, to see a difference).
            text = norm(p.read_text("utf-8"))
            out[rel] = text if os.environ.get("LIBBE_FULL") else hashlib.sha1(text.encode("utf-8")).hexdigest()
        elif p.suffix == ".gmap":
            out[rel] = "pack"
        else:
            out[rel] = hashlib.sha1(p.read_bytes()).hexdigest()
    return out


def tree():
    return {
        STAMP.sub("<stamp>", p.relative_to(modules).as_posix()): hashlib.sha1(p.read_bytes()).hexdigest()
        for p in sorted(modules.rglob("*"))
        if p.is_file() and p.name != "device.json"
    }


calls: list[dict] = []


def rec(method, *args, at=None, files=False, put=None):
    if at is not None:
        NOW[0] = T0 + at
    try:
        out = jsonable(getattr(be, method)(*args))
    except Exception as exc:  # noqa: BLE001
        out = {"raised": f"{type(exc).__name__}: {exc}"}
    if method == "recorded_since":
        # History's entries hold the list's whole text twice: only how many came is kept.
        out = {"count": len(out)}
    calls.append(
        {
            "method": method, "args": norm(list(args)), "at": NOW[0] - T0, "out": norm(out),
            "library": lib_files() if files else None, "modules": tree() if files else None,
            # Files the Rust test writes before the call (the ones the script made by hand).
            "put": {norm(k): v.hex() for k, v in (put or {}).items()},
        }
    )
    return out


def key_of(name):
    for row in be.devices():
        if row["name"] == name:
            return row["key"]
    return ""


# ---- reads ----
rec("has", "history", at=0)
rec("has", "forget")
rec("has", "vjoy_ids")
rec("has", "undo_change")
rec("has", "nothing")
rec("settings")
rec("devices")
rec("last_change")
rec("size_bytes")
rec("search", "left")
rec("search", "")
rec("tidy_preview", 0)
rec("vjoy_ids")
rec("saved_profiles_using", [LEFT_ID], "")
rec("saved_profiles_using", [], "")
rec("open_profile_row", [LEFT_ID], False)
rec("responsive_enter")
rec("responsive_exit")
rec("responsive_exit")
rec("note_seen", [LEFT_ID, RIGHT_ID, "unknown"], files=True)
rec("devices", at=5)

LEFT = key_of("Left stick")
RIGHT = key_of("Right stick")
KEYBOARD = key_of("Keyboard")
for name in ("Left stick", "Right stick", "Twin stick", "Keyboard", "vJoy 1", "Gone stick", "Broken"):
    k = key_of(name)
    if k:
        rec("inputs", k)
        rec("photo", k)
rec("inputs", "nothing")
rec("device_photo", "")
rec("device_photo", "Left stick")
rec("device_photo", "Nothing")

# ---- refusals before any setup exists ----
rec("rename", "nothing", "x", at=10)
rec("rename", LEFT, "", at=10)
rec("describe", "nothing", "x")
rec("keep", "nothing")
rec("removal_plan", "nothing")
rec("removal_plan", KEYBOARD)
rec("removal_plan", LEFT)
rec("remove_device", LEFT)
rec("remove_device", "nothing")
rec("delete", "nothing")
rec("delete_saved_setups", KEYBOARD)
rec("delete_saved_setups", "nothing")
rec("delete_many", [])
rec("delete_many", ["nothing", KEYBOARD])
rec("export_setup", "nothing", str(exports / "n.gmap"))
rec("export_current", "nothing", str(exports / "n.gmap"))
rec("plan_copy", "nothing", "Right stick", RIGHT_ID, ["setup"], [], [])
rec("copy", "nothing", "Right stick", RIGHT_ID, ["setup"], [], [])
rec("restore_to_stick", "nothing")
rec("undo_last")
rec("undo_change", {})
rec("plan_swap", ["Left stick", LEFT_ID], ["Left stick", LEFT_ID], ["setup"], [])
rec("plan_swap", ["Left stick", LEFT_ID], ["Right stick", RIGHT_ID], ["setup", "bindings"], [str(profiles / "e2e.xml")])
rec("plan_swap", ["Left stick", LEFT_ID], ["Right stick", RIGHT_ID], ["setup", "bindings"], [str(profiles / "missing.xml")])
rec("plan_output", "Left stick", LEFT_ID, [[1, 2]], False, [str(profiles / "e2e.xml")])
rec("plan_output", "Left stick", LEFT_ID, [], False, [])
rec("change_output", "Left stick", LEFT_ID, [[1, 2]], False, [])

# ---- saves ----
def key_by_guid(guid):
    for r in be.devices():
        if r["guid"].lower() == guid.lower():
            return r["key"]
    return ""


rec("save_setup", "Left stick", LEFT_ID, [], at=20, files=True)
rec("save_setup", "Left stick", LEFT_ID, [str(profiles / "e2e.xml")], at=30, files=True)
rec("save_setup", "Right stick", RIGHT_ID, [str(profiles / "missing.xml")], at=35, files=True)
rec("save_setup", "Right stick", RIGHT_ID, [], at=40, files=True)
rec("save_setup", "", "", [], at=41)
rec("devices", at=45)
LEFT = key_by_guid(LEFT_ID)
RIGHT = key_by_guid(RIGHT_ID)
row = next(r for r in be.devices() if r["key"] == LEFT)
S1, S2 = row["setups"][0]["key"], row["setups"][1]["key"]
rec("rename", S1, "Left base", at=50, files=True)
rec("rename", S1, "   ", at=50)
rec("rename", LEFT, "Left stick renamed", at=51, files=True)
rec("devices", at=51)
rec("rename", LEFT, "Left stick", at=52, files=True)
rec("describe", S1, "the base setup", at=55, files=True)
rec("describe", LEFT, "a device", at=56, files=True)
rec("search", "base")
rec("search", "left")
rec("search", "device")
rec("inputs", LEFT)
rec("inputs", RIGHT)
rec("photo", S1)
rec("photo", S2)
rec("device_photo", "Left stick")
rec("export_setup", S1, str(exports / "base"), at=60, files=True)
rec("export_setup", S2, str(exports / "second.gmap"), at=61, files=True)
rec("export_setup", S1, str(modules / "inside.gmap"), at=62)
rec("export_current", LEFT, str(exports / "current"), at=63, files=True)
rec("export_current", KEYBOARD, str(exports / "kb.gmap"), at=64)
rec("import_pack", str(exports / "base.gmap"), at=70, files=True)
rec("import_pack", str(exports / "nothing.gmap"), at=71)
(exports / "bad.gmap").write_bytes(b"not a zip")
rec("import_pack", str(exports / "bad.gmap"), at=72, put={str(exports / "bad.gmap"): b"not a zip"})
rec("import_pack", str(exports / "second.gmap"), at=73, files=True)
# A pack of a device the Library doesn't know: a row of its own, Remove from Library takes it.
import json as _json
import zipfile as _zip

with _zip.ZipFile(exports / "base.gmap") as zin, _zip.ZipFile(exports / "phantom.gmap", "w", _zip.ZIP_DEFLATED) as zout:
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "gmap.json":
            head = _json.loads(data)
            head.update({"device": "Phantom stick", "id": "name:Phantom stick", "madeBy": "Pat", "note": "a note"})
            data = _json.dumps(head).encode("utf-8")
        zout.writestr(item.filename, data)
rec("import_pack", str(exports / "phantom.gmap"), at=75, files=True, put={str(exports / "phantom.gmap"): (exports / "phantom.gmap").read_bytes()})
PHANTOM = next((r["key"] for r in be.devices() if r["name"] == "Phantom stick"), "")
rec("devices", at=76)
rec("removal_plan", PHANTOM)
rec("settings")
rec("set_settings", {"keep": 3, "default_parts": ["setup", "bindings"]}, at=80, files=True)
rec("settings")
rec("keep", S1, at=85)
rec("save_setup", "Left stick", LEFT_ID, [], at=90, files=True)
rec("devices", at=95)

# ---- Copy, Change vJoy Output, Swap, Restore, Undo ----
rec("plan_copy", S1, "Right stick", RIGHT_ID, ["setup", "device_map", "bindings"], [str(profiles / "e2e.xml")], [], at=100)
rec("plan_copy", S1, "Right stick", RIGHT_ID, ["setup"], [], [])
rec("plan_copy", LEFT, "Right stick", RIGHT_ID, ["setup", "bindings"], [str(profiles / "e2e.xml")], ["Default"])
rec("plan_copy", LEFT, "Right stick", RIGHT_ID, ["setup"], [], [])
rec("plan_copy", S1, "Right stick", RIGHT_ID, [], [], [])
rec("plan_copy", S1, "Nobody", "", ["setup"], [], [])
rec("copy", S1, "Right stick", RIGHT_ID, ["setup", "device_map", "appearance"], [str(profiles / "e2e.xml")], [], at=110, files=True)
rec("last_change")
rec("devices", at=111)
rec("undo_last", at=120, files=True)
rec("last_change")
rec("undo_last", at=121, files=True)
rec("copy", LEFT, "Right stick", RIGHT_ID, ["setup", "bindings"], [str(profiles / "e2e.xml")], [], at=125, files=True)
rec("copy", S1, "Twin stick", TWIN_A, ["setup"], [], [], at=130, files=True)
rec("copy", S1, "Right stick", RIGHT_ID, ["bindings"], [str(profiles / "missing.xml")], [], at=131, files=True)
rec("plan_swap", ["Left stick", LEFT_ID], ["Right stick", RIGHT_ID], ["setup", "device_map", "appearance", "calibration", "bindings"], [str(profiles / "e2e.xml")], at=140)
rec("swap", ["Left stick", LEFT_ID], ["Right stick", RIGHT_ID], ["setup", "device_map", "appearance", "calibration", "bindings"], [str(profiles / "e2e.xml")], at=150, files=True)
rec("last_change")
last = be.api.library.last_change()
rec("undo_change", last, at=160, files=True)
rec("swap", ["Twin stick", TWIN_A], ["Twin stick", TWIN_B], ["setup"], [], at=165, files=True)
rec("swap", ["Left stick", LEFT_ID], ["Nobody", ""], ["setup"], [], at=166)
rec("plan_output", "Left stick", LEFT_ID, [[1, 3]], False, [str(profiles / "e2e.xml")], at=170)
rec("change_output", "Left stick", LEFT_ID, [[1, 3]], False, [str(profiles / "e2e.xml")], at=175, files=True)
rec("last_change")
rec("undo_last", at=180, files=True)
rec("restore_to_stick", S1, at=185, files=True)
autos = [s["key"] for r in be.devices() for s in r["setups"] if s["origin"] == "autosave"]
if autos:
    rec("restore_to_stick", autos[0], at=190, files=True)
    rec("keep", autos[-1], at=192, files=True)
rec("devices", at=195)

# ---- deletes and tidy ----
rec("tidy_preview", 0, at=200)
rec("tidy_preview", 12)
rec("tidy", [], at=205)
rec("tidy", [S1], at=206, files=True)
many = [s["key"] for r in be.devices() for s in r["setups"] if s["origin"] == "autosave" and not s["own"]][:2]
rec("tidy", many, at=207, files=True)
rec("tidy_preview", 0, at=208)
rec("delete", S2, at=210, files=True)
rec("delete", S2, at=211)
rec("delete_saved_setups", RIGHT, at=212, files=True)
rec("delete_saved_setups", KEYBOARD)
rec("delete_many", [S1, "nothing"], at=215, files=True)
rec("removal_plan", RIGHT)
rec("remove_device", RIGHT, at=220, files=True)
rec("remove_device", PHANTOM, at=221, files=True)
rec("delete", LEFT, at=222, files=True)
rec("remove_device", key_of("Gone stick") or "nothing", at=225, files=True)
rec("devices", at=230)
rec("search", "")
rec("size_bytes")
rec("last_change")
rec("started", at=240)
rec("recorded_since", 0.0)
rec("begin_group", "Group", at=241)
rec("end_group", "")
rec("split_ratio", "deviceLibrary", 0.4)
rec("save_split", "deviceLibrary", 0.55)
rec("split_ratio", "deviceLibrary", 0.4)
rec("track", "x")
rec("untrack", 1)

OUT.write_text(json.dumps({"calls": calls}, indent=1), encoding="utf-8")
print("ok", len(calls), "calls", OUT)
sys.stdout.flush()
os._exit(0)
