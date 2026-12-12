# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Export / Import Device backend (J2-W8).

python test/golden_files/make_pack_backend_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here; needs the built
gremlin_ui.pyd for the History facade).

It rebuilds the module-folder layout of `native/crates/app/src/library_store/testdata/library_store.json`
(two sticks, a twin pair, a vJoy, the Keyboard, a gone stick, a damaged file; the device list is
faked) and calls `rust_install._DevicePackBackend`, Python's own backend class of the window, for
the reads, an export (assemble and save, plan and write), a describe and a preview of a pack,
an import with its Restore Import and an import as a new device. It records each answer (paths
as "<root>/..." and "<modules>/..."), the file tree after each write (sha1) and the packs
Python made (hex), which the Rust test reads back."""

import hashlib
import json
import os
import pathlib
import re
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="packbe-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import device_initialization, shared_state, util  # noqa: E402
from gremlin.modules import hardware  # noqa: E402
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
exports = tmp / "exports"
exports.mkdir()
util.export_dir = lambda: exports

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

# The clock the Rust test's fake store also reads (2026-03-07 04:05:06): archive names then
# collide the same way ("module <stamp>.json", "<stamp>_2.json", ...).
from gremlin.modules import store as _store  # noqa: E402

_store.archive_stamp = lambda *_a, **_k: "2026-07-MAR_04_05_06"

be = rust_install._DevicePackBackend()


def norm(value):
    """Temp paths as <modules> / <exports> / <root>."""
    text = json.dumps(value)
    for real, name in ((str(modules), "<modules>"), (str(exports), "<exports>"), (str(tmp), "<root>")):
        for form in (real.replace("\\", "\\\\\\\\"), real, real.replace("\\", "\\\\"), real.replace("\\", "/")):
            text = text.replace(form, name)
    text = text.replace("<modules>\\\\", "<modules>/").replace("<exports>\\\\", "<exports>/")
    return json.loads(STAMP.sub("<stamp>", text))


STAMP = re.compile(r"\d{4}-\d\d-[A-Z]{3}_\d\d_\d\d_\d\d")


def tree():
    return {
        STAMP.sub("<stamp>", p.relative_to(modules).as_posix()): hashlib.sha1(p.read_bytes()).hexdigest()
        for p in sorted(modules.rglob("*"))
        if p.is_file() and p.name != "device.json"
    }


calls: list[dict] = []


JSON_OUT = {
    "match_device", "known_devices", "read_module", "describe_zip", "apply_zip", "import_as_new",
    "preview_import", "preview_new", "undo_import", "save_pack", "write_pack",
}


def rec(method, *args, **kw):
    try:
        out = getattr(be, method)(*args)
        if method in JSON_OUT:
            out = json.loads(out)
    except Exception as exc:  # noqa: BLE001
        out = {"raised": f"{type(exc).__name__}: {exc}"}
    calls.append({"method": method, "args": norm(list(args)), "out": norm(out), "tree": tree() if kw.get("tree") else None})
    return out


names = [
    ("Left stick", LEFT_ID), ("Left stick", ""), ("Right stick", RIGHT_ID), ("Twin stick", TWIN_A),
    ("Twin stick", TWIN_B), ("Twin stick", ""), ("Gone stick", ""), ("Nobody", ""),
    ("vJoy 1", ""), ("Keyboard", ""), ("Broken", ""),
]
for n, g in names:
    rec("shown_name_of", n, g)
    rec("module_file", n, g)
    rec("direction_for", n, g)
    rec("match_device", n, None)
    rec("match_device", n, g)
rec("known_devices")
for s in ["Left stick", "My  Left stick!", "", "a/b", "CON"]:
    rec("folder_name_for", s)
broken = str(modules / "Broken" / "module.json")
left = str(be.module_file("Left stick", LEFT_ID))
rec("damage_of", broken)
rec("damage_of", left)
rec("is_file", left)
rec("is_file", broken + "x")
rec("is_inside", left)
rec("is_inside", str(exports / "a.gmap"))
rec("file_size", left)
rec("file_size", broken + "x")
for n, g in [("Left stick", LEFT_ID), ("Right stick", RIGHT_ID), ("Broken", ""), ("Nobody", "")]:
    rec("export_refusal", str(be.module_file(n, g)))
    rec("read_module", str(be.module_file(n, g)))
doc = json.loads(be.read_module(left))
rec("named_refs", json.dumps(doc))
rec("shown_photo_ref", "Left stick", LEFT_ID, json.dumps(doc))
rec("resolve", "Left stick", LEFT_ID, "pictures/photo.jpg")
rec("resolve", "Left stick", LEFT_ID, "nope.png")
rec("profile_inputs", LEFT_ID)
rec("can_undo_import")

packs = {}
# Export: assemble then save; plan then write.
for label, name, guid in [("left", "Left stick", LEFT_ID), ("right", "Right stick", RIGHT_ID)]:
    notes = json.dumps({"author": "Pat", "note": f"{label} pack"})
    built, handle = rec("assemble", name, None, notes, guid)
    if built is None:
        dest = exports / f"{label}.gmap"
        rec("save_pack", handle, str(dest))
        if dest.is_file():
            packs[label] = dest.read_bytes()
    planned, handle = rec("plan_pack", name, None, notes, guid)
    if planned is None:
        dest = exports / f"{label}-plan.gmap"
        rec("write_pack", handle, str(dest))
for name, guid in [("Nobody", ""), ("Twin stick", ""), ("Broken", "")]:
    rec("assemble", name, None, "{}", guid)
    rec("plan_pack", name, None, "{}", guid)
rec("export_failure", str(exports / "missing" / "x.gmap"), "it did not work")
rec("export_failure", str(exports / "ok.gmap"), "fallback")

# Import.
left_pack = exports / "left.gmap"
rec("describe_zip", str(left_pack))
rec("describe_zip", str(exports / "nothing.gmap"))
rec("describe_zip", broken)
all_items = []
described = json.loads(be.describe_zip(str(left_pack)))
all_items = [i["id"] for sec in described.get("sections", []) for i in sec.get("items", [])]
calls.append({"method": "_items", "args": [], "out": all_items, "tree": None})
sel = json.dumps({"items": [i for i in all_items if i], "outputs": {}, "createLogical": False})
rec("preview_import", str(left_pack), "Right stick", sel, RIGHT_ID)
rec("preview_import", str(left_pack), "Nobody", sel, "")
rec("preview_new", str(left_pack), "Brand new", sel)
before_import = tree()
rec("apply_zip", str(left_pack), "Right stick", sel, RIGHT_ID, tree=True)
rec("can_undo_import")
rec("undo_import", False, tree=True)
rec("can_undo_import")
rec("apply_zip", str(left_pack), "Right stick", json.dumps({"items": []}), RIGHT_ID, tree=True)
rec("apply_zip", str(exports / "nothing.gmap"), "Right stick", sel, RIGHT_ID, tree=True)
rec("apply_zip", str(left_pack), "", sel, "", tree=True)
rec("apply_zip", str(left_pack), "vJoy 1", sel, "", tree=True)
rec("apply_zip", str(left_pack), "Right stick", sel, RIGHT_ID, tree=True)
rec("drop_import_undo")
rec("can_undo_import")
rec("undo_import", False, tree=True)
# A pack of a device this PC has no folder for: the same pack with another name and id.
import zipfile
fresh = exports / "fresh.gmap"
with zipfile.ZipFile(left_pack) as zin, zipfile.ZipFile(fresh, "w", zipfile.ZIP_DEFLATED) as zout:
    for info in zin.infolist():
        data = zin.read(info.filename)
        if info.filename in ("gmap.json", "module.json"):
            text = (
                data.decode("utf-8")
                .replace("97B77B4007D811F08028444553540000", "ABCDEF01000000000000000000000001")
                .replace("97B77B40-07D8-11F0-8028-444553540000", "ABCDEF01-0000-0000-0000-000000000001")
                .replace("Left stick", "Fresh stick")
            )
            data = text.encode("utf-8")
        zout.writestr(info, data)
packs["fresh"] = fresh.read_bytes()
rec("describe_zip", str(fresh))
rec("preview_new", str(fresh), "", sel)
rec("import_as_new", str(fresh), "", sel, tree=True)
rec("can_undo_import")
rec("undo_import", True, tree=True)
rec("import_as_new", str(fresh), "", sel, tree=True)
rec("apply_zip", str(fresh), "Right stick", sel, "", tree=True)
rec("undo_import", False, tree=True)
rec("import_as_new", str(left_pack), "Left stick", sel, tree=True)
rec("import_as_new", str(left_pack), "Brand new", json.dumps({"items": []}), tree=True)
rec("import_as_new", str(left_pack), "", sel, tree=True)
doc = {
    "about": "Made by make_pack_backend_expected.py from today's Python; see its docstring.",
    "calls": calls,
    "packs": {k: v.hex() for k, v in packs.items()},
    "before_import": before_import,
}
OUT.write_text(json.dumps(doc, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}: {len(calls)} calls, packs {sorted(packs)}")

sys.stdout.flush()
os._exit(0)  # the History owner keeps the process alive
