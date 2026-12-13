"""Computes expected files for the Rust Device Pack import tests (R-PACKIMPORT).

    python test/golden_files/make_pack_import_expected.py <repo root> <output folder>

Run with the Poetry venv Python (a temporary USERPROFILE is set here). For each
scenario it writes the pack (`<name>_pack.gmap`), the target profile as Python saved
it before the import (`<name>_in.xml`), the profile after `device_pack.apply_zip`
(`<name>_profile.xml`), and `<name>.json`: the answer, the module files under the
modules folder after the import (relative path -> text), the pictures (base64) and
the wires plan / item ids / limits Python computes for the same pack.

The rest of the Device Pack import (RUST-PACK-IMPORT-REST) is recorded too: for every
scenario the window's rows (`describe_zip`), the warning (`preview_import`,
`preview_new`) and the driver notes under four driver states; for the `und*` scenarios
the Undo Import steps (the answer, the files and the profile after each); for `new1` the
pack imported as a new device (`import_as_new`) and its undo.
"""

import base64
import importlib.util
import io
import json
import os
import pathlib
import shutil
import sys
import tempfile
import uuid
import zipfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="packimport-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import device_pack, shared_state, util  # noqa: E402
from gremlin.modules import output, store  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "_device_folders", ROOT / "test/unit/_device_folders.py"
)
_df = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_df)
put_module = _df.put_module

XML = ROOT / "test/unit/xml/profile_auto_mapping_tool.xml"
LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
RIGHT_ID = "12345678-1234-1234-1234-1234567890ab"
THIRD_ID = "22222222-2222-2222-2222-222222222222"
VJOY_ID = "33333333-3333-3333-3333-333333333333"
shared_state.current_profile = None

# No real driver is touched: the generator sets the driver state it wants.
STATE = {"vjoy": True, "devices": set(range(1, 17)), "xbox": True}
output.vjoy_driver_found = lambda: STATE["vjoy"]
output.vjoy_exists = lambda number: number in STATE["devices"]
output.xbox_available = lambda: STATE["xbox"]
output.xbox_driver_installed = lambda: False
output.xbox_error = lambda: ""


def _profile_only_delete(name: str) -> object:
    """mode_delete.delete_mode without the running mode stack (no program is running
    here): the profile's own delete, which is what Rust's Undo does."""
    return shared_state.current_profile.modes.delete_mode(name)


import gremlin.mode_delete  # noqa: E402

gremlin.mode_delete.delete_mode = _profile_only_delete

_n = [0]


def counted() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID("00000000-0000-4000-8000-%012d" % _n[0])


uuid.uuid4 = counted


class Entry:
    def __init__(self, index: int) -> None:
        self.axis_index = index


class Dev:
    def __init__(
        self,
        name: str,
        guid: str,
        buttons: int,
        axes: list[int],
        hats: int,
        virtual: bool = False,
        vjoy: int = 0,
    ) -> None:
        self.name = name
        self.device_guid = "{" + guid.upper() + "}"
        self.button_count = buttons
        self.axis_count = len(axes)
        self.hat_count = hats
        self.axis_map = [Entry(a) for a in axes]
        self.is_virtual = virtual
        self.vjoy_id = vjoy


LIVE = [
    Dev("Right stick", RIGHT_ID, 4, [1, 2], 1),
    Dev("Third stick", THIRD_ID, 8, [1, 2, 3], 1),
    Dev("vJoy Device", VJOY_ID, 3, [1], 0, True, 2),
]
store.live_devices = lambda: LIVE
store.archive_stamp = lambda moment=None: "2026-01-JAN_00_00_00"
modules = tmp / "modules"
modules.mkdir()
util.modules_dir = lambda: modules


def canonical(name: str) -> pathlib.Path:
    p = tmp / name
    shutil.copy(XML, p)
    first = gremlin.profile.Profile(bind=False)
    first.from_xml(p)
    first.to_xml(p)
    return p


def source_profile() -> tuple[gremlin.profile.Profile, uuid.UUID]:
    p = canonical("source.xml")
    prof = gremlin.profile.Profile(bind=False)
    prof.from_xml(p)
    left = uuid.UUID(LEFT_ID)
    prof.modes.add_mode("Combat")
    prof.modes.set_parent("Combat", "Default")
    for item in prof.inputs.get(left, []):
        if str(item.input_type).endswith("JoystickAxis"):
            item.mode = "Combat"
    return prof, left


def vjoy_ids(wires: dict[str, object]) -> list[int]:
    import re

    found = []
    for block in wires["actions"]:
        if 'type="map-to-vjoy"' in block:
            for m in re.finditer(
                r"<name>vjoy-device-id</name>\s*<value>(\d+)</value>", block
            ):
                if int(m.group(1)) not in found:
                    found.append(int(m.group(1)))
    return found


def build_pack(name: str, wires: dict[str, object], with_output: bool) -> pathlib.Path:
    module = {
        "kind": "control.hardware",
        "device": "Left stick",
        "direction": "source",
        "claim": {
            "buttons": [1, 2, 3, 4, 5],
            "axes": [1, 2, 3],
            "hats": [1],
            "keys": [],
            "friendly": {
                "button:1": "Fire",
                "button:5": "Extra",
                "axis:1": "Roll",
                "axis:3": "Throttle",
                "hat:1": "POV",
            },
        },
        "calibration": {"1": [-100, 0, 0, 100, True], "3": [5, 5, 5, 5, False]},
        "view": {"layout": "left view", "padAX": 1, "padAY": 3, "meters": [2, 3]},
        "layout": {
            "groups": ["G1", "G1", ""],
            "order": ["button:1", "axis:1"],
            "group_of": {"button:1": "G1"},
        },
        "deviceImage": "pictures/device-image.png",
        "ui": {"viewPct": 80, "gridSize": 4, "printArea": {"fx": 0}},
        "boundGuidLocal": "{LEFT}",
        "boundName": "Left stick",
        "nodes": [
            {
                "id": "bg",
                "kind": "draw",
                "shape": "image",
                "plane": "background",
                "src": "pictures/bg.png",
            },
            {"id": "b1", "kind": "btn", "hwId": 1},
            {"id": "b5", "kind": "btn", "hwId": 5},
            {"id": "a1", "kind": "axis", "hwId": 1},
            {
                "id": "st",
                "kind": "stack",
                "members": [{"kind": "btn", "hwId": 2}, {"kind": "axis", "hwId": 3}],
            },
            {"id": "pic", "kind": "image", "src": "pictures/map.png"},
        ],
    }
    label = {
        "format": "gremlin-device",
        "version": 1,
        "device": "Left stick",
        "deviceName": "Left stick",
        "id": LEFT_ID.replace("-", "").upper(),
        "direction": "source",
        "exportedAt": "2026-01-01T00:00:00",
        "app": "9.9.9",
        "parts": ["folder", "bindings"],
        "madeBy": "Sam  Smith",
        "note": " My setup ",
        "modes": ["Default", "Combat"],
    }
    part = {"modes": wires["modes"], "actions": wires["actions"], "tree": wires["tree"]}
    blob = io.BytesIO()
    with zipfile.ZipFile(blob, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("gmap.json", json.dumps(label, indent=2) + "\n")
        zf.writestr("module.json", json.dumps(module, indent=2) + "\n")
        for pic in ("map.png", "bg.png", "device-image.png"):
            zf.writestr("pictures/" + pic, b"bytes of " + pic.encode())
        zf.writestr("bindings/wires.json", json.dumps(part, indent=2) + "\n")
        if with_output:
            old = vjoy_ids(wires)[0]
            out = {
                "kind": "control.hardware",
                "device": f"vJoy {old}",
                "direction": "dest",
                "claim": {
                    "buttons": [1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
                    "axes": [],
                    "hats": [],
                },
                "nodes": [],
                "pack": {
                    "exportedName": f"vJoy {old}",
                    "exportedGuid": "",
                    "slug": f"vJoy {old}",
                },
            }
            zf.writestr(
                f"bindings/outputs/vJoy {old}.json", json.dumps(out, indent=2) + "\n"
            )
    path = OUT / f"{name}_pack.gmap"
    path.write_bytes(blob.getvalue())
    return path


def snapshot(folder: pathlib.Path) -> dict[str, str]:
    files = {}
    for p in sorted(folder.rglob("*")):
        if p.is_file() and p.name != "device.json":
            rel = p.relative_to(folder).as_posix()
            files[rel] = base64.b64encode(p.read_bytes()).decode("ascii")
    return files


def norm_urls(value: object) -> object:
    """Picture URLs are temp paths: only the file name is compared."""
    if isinstance(value, dict):
        return {
            k: (
                v.rsplit("/", 1)[-1]
                if k in ("url", "photoUrl") and isinstance(v, str)
                else norm_urls(v)
            )
            for k, v in value.items()
        }
    if isinstance(value, list):
        return [norm_urls(v) for v in value]
    return value


def driver_cases(pack: object, target: object, sel: object, braced: object) -> list:
    """describe / preview drivers under four driver states, and the notes' words."""
    cases = []
    for vjoy, devices, xbox in (
        (True, set(range(1, 17)), True),
        (False, set(), False),
        (True, {1}, False),
        (True, {2}, True),
    ):
        STATE.update(vjoy=vjoy, devices=devices, xbox=xbox)
        cases.append(
            {
                "vjoy": vjoy,
                "devices": sorted(devices),
                "xbox": xbox,
                "vjoy_problem": list(output.vjoy_driver_problem()),
                "xbox_problem": list(output.xbox_driver_problem()),
                "describe": device_pack.describe_zip(pack)["drivers"],
                "preview": device_pack.preview_import(
                    pack, target, sel, target_guid=braced
                )["drivers"],
            }
        )
    STATE.update(vjoy=True, devices=set(range(1, 17)), xbox=True)
    return cases


def run(
    name: str,
    target: str,
    target_guid: str,
    items: list[str],
    existing: dict[str, object] | None,
    fresh: bool = False,
    outputs: dict[str, str] | None = None,
    with_output: bool = False,
    put_existing_vjoy: int | bool = False,
    record: str = "",
) -> dict[str, object]:
    global modules
    shutil.rmtree(modules, ignore_errors=True)
    modules.mkdir()
    _n[0] = 0
    prof_src, left = source_profile()
    wires = device_pack._collect_wires(LEFT_ID, None, prof_src)
    pack = build_pack(name, wires, with_output)
    if existing is not None:
        put_module(modules, target, existing, target_guid)
    if put_existing_vjoy:
        put_module(
            modules,
            f"vJoy {put_existing_vjoy}",
            {
                "kind": "control.hardware",
                "device": f"vJoy {put_existing_vjoy}",
                "direction": "dest",
                "claim": {
                    "buttons": [1],
                    "axes": [],
                    "hats": [],
                    "keys": [],
                    "friendly": {},
                },
                "nodes": [],
            },
        )
    p = canonical(name + "_target.xml")
    (OUT / f"{name}_in.xml").write_bytes(p.read_bytes())
    prof = gremlin.profile.Profile(bind=False)
    prof.from_xml(p)
    before = snapshot(modules)
    sel = {"items": items}
    if outputs:
        sel["outputs"] = outputs
    loaded = device_pack._read_zip(pack)
    ids = device_pack.pack_item_ids(pack)
    limits = device_pack._device_limits(
        ("{" + target_guid.upper() + "}") if target_guid else ""
    )
    plan = device_pack._plan_wires(
        loaded["wires"], {i for i in items if i.startswith("wire:")}, limits
    )
    braced = ("{" + target_guid.upper() + "}") if target_guid else ""
    shared_state.current_profile = prof
    window = {
        "describe": norm_urls(device_pack.describe_zip(pack)),
        "preview": device_pack.preview_import(pack, target, sel, target_guid=braced),
        "preview_new": device_pack.preview_new(pack, target, sel),
        "drivers": driver_cases(pack, target, sel, braced),
    }
    device_pack.drop_preview()
    _n[0] = 0
    answer = device_pack.apply_zip(
        pack,
        target,
        sel,
        prof,
        record_undo=bool(record),
        fresh=fresh,
        target_guid=braced,
    )
    prof.to_xml(p)
    (OUT / f"{name}_profile.xml").write_bytes(p.read_bytes())
    undo = None
    if record:
        undo = {
            "can_undo": device_pack.can_undo_import(),
            "files_after_import": snapshot(modules),
        }
        if record == "ask":
            # A later save of the module file: Restore Import asks first, then forces.
            module = device_pack._device_path(target, braced)
            module.write_bytes(module.read_bytes() + b" ")
            undo["changed"] = device_pack.changed_since_import()
            undo["asked"] = device_pack.undo_import()
            undo["still_can_undo"] = device_pack.can_undo_import()
            undo["forced"] = device_pack.undo_import(force=True)
        else:
            undo["changed"] = device_pack.changed_since_import()
            undo["done"] = device_pack.undo_import()
        undo["can_undo_after"] = device_pack.can_undo_import()
        undo["again"] = device_pack.undo_import()
        undo["files_after_undo"] = snapshot(modules)
        prof.to_xml(p)
        (OUT / f"{name}_undone.xml").write_bytes(p.read_bytes())
    result = {
        "window": window,
        "undo": undo,
        "answer": {k: answer.get(k) for k in ("ok", "error", "report", "device")},
        "files_before": before,
        "files_after": snapshot(modules),
        "ids": ids,
        "limits": None if limits is None else {k: sorted(v) for k, v in limits.items()},
        "plan": {
            "modes": plan["modes"],
            "counts": plan["counts"],
            "leftOut": plan["leftOut"],
            "missingLogical": [list(x) for x in plan["missingLogical"]],
            "inputs": len(plan["inputs"]),
            "actions": len(plan["actions"]),
        },
        "vjoy_ids": vjoy_ids(wires),
    }
    shared_state.current_profile = None
    (OUT / f"{name}.json").write_text(
        json.dumps(result, indent=1, default=str), encoding="utf-8"
    )
    return result


ITEMS = [
    "in.checks",
    "in.names",
    "in.calibration",
    "in.view",
    "in.groups",
    "in.layout",
    "in.mapview",
    "in.print",
    "in.image",
    "pic:map.png",
    "pic:bg.png",
    "wire:Default",
    "wire:Combat",
]
RIGHT_DOC = {
    "kind": "control.hardware",
    "device": "Right stick",
    "direction": "source",
    "claim": {
        "buttons": [1, 6],
        "axes": [],
        "hats": [],
        "keys": [],
        "friendly": {"button:1": "Trigger"},
    },
    "calibration": {"2": [0, 0, 0, 1, True]},
    "nodes": [
        {"id": "x", "kind": "btn", "hwId": 6},
        {"id": "n2", "kind": "btn", "hwId": 1},
    ],
    "ui": {"gridOn": True, "zoom": 3},
}

# A: every piece onto a stick that has a file and its own limits, wires into a profile
# whose other device holds the same action ids.
run("imp1", "Right stick", RIGHT_ID, ITEMS, RIGHT_DOC)
# B: fresh module file, only some pieces, onto a stick with no file.
run(
    "imp2",
    "Third stick",
    THIRD_ID,
    ["in.checks", "in.names", "wire:Default"],
    None,
    fresh=True,
)
# C: the output module is put on another vJoy; its wires follow.
res = None
first_vjoy = None
try:
    prof_src, _l = source_profile()
    first_vjoy = vjoy_ids(device_pack._collect_wires(LEFT_ID, None, prof_src))[0]
except IndexError:
    pass
if first_vjoy:
    slug = f"vJoy {first_vjoy}"
    run(
        "imp3",
        "Right stick",
        RIGHT_ID,
        ["in.checks", f"out:{slug}.checks", "wire:Default"],
        RIGHT_DOC,
        outputs={slug: f"vJoy {first_vjoy + 1}"},
        with_output=True,
        put_existing_vjoy=first_vjoy + 1,
    )
# D: Restore Import: everything back; a later save is asked about, then forced.
run("und1", "Right stick", RIGHT_ID, ITEMS, RIGHT_DOC, record="ask")
if first_vjoy:
    run(
        "und2",
        "Right stick",
        RIGHT_ID,
        ["in.checks", f"out:{slug}.checks", "wire:Default"],
        RIGHT_DOC,
        outputs={slug: f"vJoy {first_vjoy + 1}"},
        with_output=True,
        put_existing_vjoy=first_vjoy + 1,
        record="plain",
    )


def run_new(name: str, items: list[str], taken: bool) -> None:
    """The pack imported as a new device, then Restore Import."""
    global modules
    shutil.rmtree(modules, ignore_errors=True)
    modules.mkdir()
    _n[0] = 0
    prof_src, _left = source_profile()
    wires = device_pack._collect_wires(LEFT_ID, None, prof_src)
    pack = build_pack(name, wires, False)
    if taken:
        # Another device's folder holds the name: the new one gets "(2)".
        other = modules / "Left stick"
        other.mkdir()
        (other / "device.json").write_text(
            json.dumps({"format": 1, "id": "name:other", "name": "Other"}, indent=2)
            + "\n",
            encoding="utf-8",
        )
    p = canonical(name + "_target.xml")
    (OUT / f"{name}_in.xml").write_bytes(p.read_bytes())
    prof = gremlin.profile.Profile(bind=False)
    prof.from_xml(p)
    shared_state.current_profile = prof
    sel = {"items": items}
    before = snapshot(modules)
    window = {
        "preview_new": device_pack.preview_new(pack, "", sel),
        "describe": norm_urls(device_pack.describe_zip(pack)),
    }
    device_pack.drop_preview()
    _n[0] = 0
    answer = device_pack.import_as_new(pack, "", sel)
    prof.to_xml(p)
    (OUT / f"{name}_profile.xml").write_bytes(p.read_bytes())
    after = snapshot(modules)
    folders = sorted(d.name for d in modules.iterdir() if d.is_dir())
    can = device_pack.can_undo_import()
    undone = device_pack.undo_import()
    prof.to_xml(p)
    (OUT / f"{name}_undone.xml").write_bytes(p.read_bytes())
    after_undo = snapshot(modules)
    folders_after_undo = sorted(d.name for d in modules.iterdir() if d.is_dir())
    # Refused: the device by its id has a folder now? Import again after undo is fine;
    # import twice without undo is refused.
    device_pack.import_as_new(pack, "", sel)
    refused = device_pack.import_as_new(pack, "", sel)
    result = {
        "window": window,
        "answer": {
            k: answer.get(k)
            for k in ("ok", "error", "report", "device", "folder", "target")
        },
        "files_before": before,
        "files_after": after,
        "folders_after": folders,
        "can_undo": can,
        "undone": undone,
        "files_after_undo": after_undo,
        "folders_after_undo": folders_after_undo,
        "refused": {k: refused.get(k) for k in ("ok", "error")},
        "folders_final": sorted(d.name for d in modules.iterdir() if d.is_dir()),
    }
    shared_state.current_profile = None
    (OUT / f"{name}.json").write_text(
        json.dumps(result, indent=1, default=str), encoding="utf-8"
    )


run_new("new1", ["in.checks", "in.names", "in.calibration", "wire:Default"], False)
run_new("new2", ["in.checks", "wire:Default"], True)
device_pack.drop_preview()
# The words ElementTree gives for XML that is not well formed (an action block `_needs`
# reads), for the Rust scanner to match.
import xml.etree.ElementTree as ET  # noqa: E402

XML_CASES = [
    "<oops",
    "",
    "   ",
    "<a></b>",
    "<a><b></a>",
    "<a x=1/>",
    "text",
    "<a>&bad;</a>",
    "<a",
    "<a></a><b/>",
    "<a>\n  <b></c></a>",
    "<a x='1' x='2'/>",
    "<a><",
    "<a>&",
    "<a x=\"1\"y='2'/>",
    "<?xml version='1.0'?>\n<a>",
    "<a b></a>",
    "<>",
    "<a/>junk",
    "<a>& </a>",
    '<a x="<"/>',
    "<a></a >",
    "<a></a",
    "<a><!-- x </a>",
    "<a x='1/>",
    "<a/",
    "<a/x>",
    "<a>&#12;&amp;</a>",
    "<a>&#x;</a>",
    "<a b='1'c='2'/>",
    "<a></a></a>",
    "<a><b/></a>\n",
    "<a>\u00e9</b>",
]
cases = []
for text in XML_CASES:
    try:
        ET.fromstring(text)
        cases.append({"text": text, "error": None})
    except ET.ParseError as exc:
        cases.append({"text": text, "error": str(exc)})
(OUT / "xml_errors.json").write_text(json.dumps(cases, indent=1), encoding="utf-8")
print("ok", OUT)
sys.stdout.flush()
os._exit(0)
