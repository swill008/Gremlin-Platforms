# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected History entries of the Device Library's changes (LIB-HIST).

python test/golden_files/make_library_history_expected.py <checkout with gremlin_ui.pyd> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here, before any program import).

The same layout as `make_library_backend_expected.py` (the module folder of
`native/crates/app/src/library_store/testdata/library_store.json`, faked device list, a temporary
Library folder), driven through Python's own Device Library backend class
(`rust_install._DeviceLibraryBackend`), with History (`gremlin.history`, its Restore
`history_restore.restore`) and the window's Undo and Redo steps (`library_undo.Steps`): each change
kind the Library records (save, rename, describe, settings, import, keep, tidy, delete, Delete Saved
Setups, delete of several, Remove from Library), and after each its Undo and its Redo. After every
step: the step's answer, Edit's Undo and Redo texts, the Device Library History entries the step
added (newest first: title, area, kind, the entry it restores, subject, before, after; the list's
text as the sha1 of its normalised text, a kept pack copy as "<kept>.gmap") and the files under the
Library folder. Last, History's own Restore of an older entry (the device's description) (later changes stay) and the whole
list of Library entries. Keys come from a counter, time from a clock the Rust test sets the same.
"""

import datetime
import hashlib
import json
import os
import pathlib
import re
import shutil
import sys
import tempfile
import threading
import types

REPO = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2]).resolve()
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO))
os.chdir(REPO)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libhist-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["GREMLIN_OFFLINE"] = "1"
(tmp / "home").mkdir()

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False
from gremlin import clock, device_initialization, shared_state, util  # noqa: E402
from gremlin import device_library, history, history_restore, library_undo  # noqa: E402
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

# 2026-12-11 10:30:00 UTC (the Rust test's virtual clock starts there) plus each step's time.
T0 = 1_796_985_000
NOW = [float(T0)]
clock.now = lambda: NOW[0]
device_library._now = lambda: datetime.datetime.fromtimestamp(NOW[0], datetime.timezone.utc).replace(tzinfo=None)
COUNTER = [0]


def _new_key(prefix):
    COUNTER[0] += 1
    return f"{prefix}-{COUNTER[0]:08x}"


device_library._new_key = _new_key
store.archive_stamp = lambda *_a, **_k: "2026-07-MAR_04_05_06"

be = rust_install._DeviceLibraryBackend()
steps = library_undo.Steps()

STAMP = re.compile(r"\d{4}-\d\d-[A-Z]{3}_\d\d_\d\d_\d\d")


def jsonable(value):
    if value is None or isinstance(value, (bool, int, float, str)):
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


def text_sha(text):
    """A list's text in an entry: the sha1 of its normalised text (None: no list)."""
    if text is None:
        return None
    return hashlib.sha1(norm(text).encode("utf-8")).hexdigest()


def lib_files():
    """The Library folder: the list as the sha1 of its normalised text, packs by name."""
    out = {}
    for p in sorted(library.rglob("*")):
        if not p.is_file():
            continue
        rel = p.relative_to(library).as_posix()
        if p.name == "library.json":
            out[rel] = text_sha(p.read_text("utf-8"))
        elif p.suffix == ".gmap":
            out[rel] = "pack"
        else:
            out[rel] = hashlib.sha1(p.read_bytes()).hexdigest()
    return out


def library_entries():
    """History's Device Library entries, oldest first."""
    history.flush()
    return [e for e in reversed(history.entries()) if e.get("kind") == "library"]


def side_of(side, ids):
    if not isinstance(side, dict):
        return side
    out = {}
    for key, value in side.items():
        if key == "text":
            out[key] = text_sha(value)
        elif key == "files":
            out[key] = [
                {
                    **item,
                    "keptFile": ("<kept>" + pathlib.Path(item["keptFile"]).suffix)
                    if item.get("keptFile")
                    else "",
                }
                for item in value
            ]
        else:
            out[key] = value
    return out


def shown_entry(entry, ids):
    return norm(
        {
            "title": entry.get("title"),
            "area": entry.get("area"),
            "kind": entry.get("kind"),
            "at": float(entry.get("at") or 0) - T0,
            "of": ids.index(entry["of"]) if entry.get("of") in ids else entry.get("of"),
            "restore": entry.get("restore"),
            "subject": entry.get("subject"),
            "before": side_of(entry.get("before"), ids),
            "after": side_of(entry.get("after"), ids),
        }
    )


calls: list[dict] = []


def record(op, args, at, run, note=True):
    NOW[0] = T0 + at
    had = len(library_entries())
    since = library_undo.started()
    try:
        out = jsonable(run())
    except Exception as exc:  # noqa: BLE001
        out = {"raised": f"{type(exc).__name__}: {exc}"}
    noted = steps.note(since) if note else None
    found = library_entries()
    ids = [e["id"] for e in found]
    added = [shown_entry(e, ids) for e in reversed(found[had:])]
    calls.append(
        {
            "op": op,
            "args": norm(jsonable(list(args))),
            "at": at,
            "out": norm(out),
            "noted": noted,
            "undoText": steps.undo_text(),
            "redoText": steps.redo_text(),
            "added": added,
            "library": lib_files(),
        }
    )
    return out


def change(method, *args, at):
    return record(method, args, at, lambda: getattr(be, method)(*args))


def undo_redo(at):
    record("undo", [], at, steps.undo, note=False)
    record("redo", [], at + 1, steps.redo, note=False)


def key_by_guid(guid):
    for r in be.devices():
        if r["guid"].lower() == guid.lower():
            return r["key"]
    return ""


# ---- saves, names, descriptions, settings ----
change("save_setup", "Left stick", LEFT_ID, [], at=20)
undo_redo(22)
change("save_setup", "Left stick", LEFT_ID, [], at=30)
change("save_setup", "Right stick", RIGHT_ID, [], at=40)
LEFT = key_by_guid(LEFT_ID)
RIGHT = key_by_guid(RIGHT_ID)
row = next(r for r in be.devices() if r["key"] == LEFT)
S1, S2 = row["setups"][0]["key"], row["setups"][1]["key"]
change("rename", S1, "Left base", at=50)
undo_redo(52)
change("rename", S1, "   ", at=54)
change("describe", S1, "the base setup", at=55)
undo_redo(57)
change("describe", LEFT, "a device", at=60)
undo_redo(62)
change("set_settings", {"keep": 3, "default_parts": ["setup", "bindings"]}, at=65)
undo_redo(67)

# ---- export (no entry: the saved setup's own log only) and import ----
change("export_setup", S1, str(exports / "base.gmap"), at=70)
change("import_pack", str(exports / "base.gmap"), at=72)
undo_redo(74)
import zipfile as _zip

with _zip.ZipFile(exports / "base.gmap") as zin, _zip.ZipFile(exports / "phantom.gmap", "w", _zip.ZIP_DEFLATED) as zout:
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "gmap.json":
            head = json.loads(data)
            head.update({"device": "Phantom stick", "id": "name:Phantom stick", "madeBy": "Pat", "note": "a note"})
            data = json.dumps(head).encode("utf-8")
        zout.writestr(item.filename, data)
PHANTOM_BYTES = (exports / "phantom.gmap").read_bytes()
change("import_pack", str(exports / "phantom.gmap"), at=80)
calls[-1]["put"] = {"<exports>/phantom.gmap": PHANTOM_BYTES.hex()}
PHANTOM = next((r["key"] for r in be.devices() if r["name"] == "Phantom stick"), "")

# ---- autosaves (a Copy keeps them; its own Undo is the Copy's, not History's) ----
change("copy", S1, "Right stick", RIGHT_ID, ["setup", "device_map", "appearance"], [str(profiles / "e2e.xml")], [], at=90)
change("copy", S1, "Twin stick", TWIN_A, ["setup"], [], [], at=95)
autos = [s["key"] for r in be.devices() for s in r["setups"] if s["origin"] == "autosave" and not s["own"]]
change("keep", autos[0], at=100)
undo_redo(102)
change("tidy", [autos[-1], S1], at=105)
undo_redo(107)

# ---- deletes ----
change("delete", S2, at=110)
undo_redo(112)
change("delete_saved_setups", RIGHT, at=115)
undo_redo(117)
change("delete_many", [S1, "nothing"], at=120)
undo_redo(122)
change("remove_device", PHANTOM, at=125)
undo_redo(127)
change("delete", "nothing", at=130)

# ---- History's own Restore of an older change: the device's description, while later changes stay ----
found = library_entries()
renamed = next(i for i, e in enumerate(found) if e["title"] == "Edited the description of Left stick")
record("restore", [renamed, "before"], 140, lambda: history_restore.restore(found[renamed]["id"], "before"), note=False)
record("restore", [renamed, "after"], 141, lambda: history_restore.restore(found[renamed]["id"], "after"), note=False)

everything = library_entries()
ids = [e["id"] for e in everything]
assert not any(t.name.lower().startswith(("hook", "keyboard", "mouse")) for t in threading.enumerate()), [
    t.name for t in threading.enumerate()
]
OUT.write_text(
    json.dumps({"calls": calls, "entries": [shown_entry(e, ids) for e in everything]}, indent=1),
    encoding="utf-8",
)
print("ok", len(calls), "calls", len(everything), "entries", OUT)
print("threads", [t.name for t in threading.enumerate()])
sys.stdout.flush()
os._exit(0)
