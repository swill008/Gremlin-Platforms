"""Expected values for the Rust Library store ports (RUST-LIBRARY-PROFILE-OPS).

    python test/golden_files/make_library_store_expected.py <repo root> <output folder>

Run with the Poetry venv Python (a temporary USERPROFILE is set here). It builds a real
module-folder layout in a temporary modules folder (two sticks, a twin pair, a vJoy, the
Keyboard, an output module, a damaged file, pictures), fakes only the device list, then
records what Python's module store answers for each call the Library's ports make, and
what each write leaves on disk (bytes as hashes). The Rust tests build the same layout
from `library_store_layout.json` and replay the calls.
"""

import hashlib
import importlib.util
import json
import os
import pathlib
import sys
import tempfile
import types
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libstore-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import (  # noqa: E402
    device_initialization,
    library_swap,
    shared_state,
    util,
)
from gremlin.modules import device_class, hardware, store  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "_device_folders", ROOT / "test/unit/_device_folders.py"
)
_df = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_df)

shared_state.current_profile = None
modules = tmp / "modules"
modules.mkdir()
util.modules_dir = lambda: modules

LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
RIGHT_ID = "12345678-1234-1234-1234-1234567890ab"
TWIN_A = "aaaaaaaa-0000-0000-0000-000000000001"
TWIN_B = "aaaaaaaa-0000-0000-0000-000000000002"
VJOY_ID = "33333333-3333-3333-3333-333333333333"
GONE_ID = "44444444-4444-4444-4444-444444444444"


def dev(
    name: str,
    guid: str,
    buttons: int = 0,
    axes: int = 0,
    hats: int = 0,
    virtual: bool = False,
    vjoy_id: int = 0,
    axis_map: list[int] | None = None,
) -> types.SimpleNamespace:
    return types.SimpleNamespace(
        name=name,
        device_guid=guid,
        button_count=buttons,
        axis_count=axes,
        hat_count=hats,
        is_virtual=virtual,
        vjoy_id=vjoy_id,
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


def _info(guid: str) -> types.SimpleNamespace:
    for d in _all():
        if str(d.device_guid).lower() == str(guid).strip().lower():
            return d
    raise ValueError("not connected")


hardware.device_info = _info
hardware.device_connected = lambda guid: any(
    str(d.device_guid).lower() == str(guid).strip().lower() for d in _all()
)

put_module, put_picture = _df.put_module, _df.put_picture
LEFT = ("Left stick", LEFT_ID)
RIGHT = ("Right stick", RIGHT_ID)
photo = put_picture(modules, LEFT[0], "photo.jpg", b"left photo", LEFT_ID)
put_picture(modules, RIGHT[0], "map.png", b"right map", RIGHT_ID)
put_module(
    modules,
    LEFT[0],
    {
        "kind": "control.hardware",
        "device": "Left stick",
        "claim": {"buttons": [1, 2], "axes": [3], "hats": []},
        "nodes": [
            {
                "id": "bg",
                "kind": "draw",
                "shape": "image",
                "plane": "background",
                "src": photo,
            },
            {"id": "fg", "kind": "image", "src": "pictures/photo.jpg"},
        ],
    },
    LEFT_ID,
)
put_module(
    modules,
    RIGHT[0],
    {"kind": "control.hardware", "device": "Right stick", "direction": "source"},
    RIGHT_ID,
)
put_module(
    modules, "Twin stick", {"kind": "control.hardware", "device": "Twin stick"}, TWIN_A
)
put_module(
    modules,
    "vJoy 1",
    {"kind": "control.hardware", "device": "vJoy 1", "direction": "dest"},
)
put_module(modules, "Keyboard", {"kind": "control.hardware", "device": "Keyboard"})
put_module(
    modules,
    "Gone stick",
    {"kind": "control.hardware", "device": "Gone stick"},
    GONE_ID,
)
# A damaged module file (bad JSON): the store refuses to write over it.
bad = modules / "Broken"
bad.mkdir()
(bad / "module.json").write_text("{not json", encoding="utf-8")

layout = []
for path in sorted(modules.rglob("*")):
    if path.is_file():
        layout.append(
            {
                "path": path.relative_to(modules).as_posix(),
                "data": path.read_bytes().hex(),
            }
        )


def rel(path: object) -> str:
    try:
        return pathlib.Path(path).relative_to(modules).as_posix()
    except ValueError:
        return str(path)


def digest(path: object) -> str | None:
    p = pathlib.Path(path)
    return hashlib.sha1(p.read_bytes()).hexdigest() if p.is_file() else None


def tree() -> dict[str, str]:
    return {
        p.relative_to(modules).as_posix(): hashlib.sha1(p.read_bytes()).hexdigest()
        for p in sorted(modules.rglob("*"))
        if p.is_file() and p.name != "device.json"
    }


names = [
    ("Left stick", LEFT_ID),
    ("Left stick", ""),
    ("Right stick", RIGHT_ID),
    ("Twin stick", TWIN_A),
    ("Twin stick", TWIN_B),
    ("Twin stick", ""),
    ("Gone stick", GONE_ID),
    ("Gone stick", ""),
    ("Nobody", ""),
    ("Nobody", "55555555-5555-5555-5555-555555555555"),
    ("vJoy 1", ""),
    ("Keyboard", ""),
    ("Keyboard", "6f1d2b61-d5a0-11cf-bfc7-444553540000"),
]
cases: dict = {"layout": layout, "names": names}
cases["device_dir"] = [rel(store.device_dir(n, g)) for n, g in names]
cases["module_file"] = [rel(store.module_file(n, g)) for n, g in names]
cases["id_key"] = [store.id_key(n, g) for n, g in names]
cases["shown_name_of"] = [store.shown_name_of(n, g) for n, g in names]
cases["dir_of_id"] = [
    rel(store.dir_of_id(k)) if store.dir_of_id(k) else None
    for k in (LEFT_ID, RIGHT_ID, TWIN_A, TWIN_B, GONE_ID, "name:vjoy_1", "nope")
]
cases["match_known_device"] = [store.match_known_device(n, g) for n, g in names]
cases["known_devices"] = store.known_devices()
cases["direction_for"] = [store.direction_for(n, g) for n, g in names]
cases["damage_of"] = [
    store.damage_of(modules / "Broken" / "module.json"),
    store.damage_of(store.module_file(*LEFT)),
]
cases["device_kind"] = [device_class.device_kind(g or None, n) for n, g in names]
cases["can_copy"] = [device_class.can("copy", g or None, "") for _n, g in names]
cases["connected_input_ids"] = [
    (lambda r: None if r is None else [sorted(x) for x in r])(
        store.connected_input_ids(g)
    )
    for _n, g in names
]
docs = [
    {
        "nodes": [{"plane": "background", "shape": "image", "src": photo}],
        "device": "Left stick",
    },
    {
        "nodes": [{"plane": "background", "shape": "image", "src": photo}],
        "device": "vJoy 1",
    },
    {
        "nodes": [{"plane": "background", "shape": "image", "src": photo}],
        "direction": "dest",
    },
    {
        "nodes": [
            {"plane": "background", "shape": "image", "src": photo, "hidden": True}
        ]
    },
    {"boundName": "Logical Device", "nodes": []},
]
cases["makes_device_photo"] = [store.makes_device_photo(d) for d in docs]
left_dir = store.device_dir(*LEFT)
cases["background_key"] = [store.background_key(d, left_dir) for d in docs]
cases["named_refs"] = [sorted(store.named_refs(d)) for d in docs]
cases["picture_path"] = [
    rel(store.picture_path(left_dir, r))
    for r in ("pictures/photo.jpg", "old/photo.jpg", "", "pictures/missing.png")
]
cases["archive_stamp"] = store.archive_stamp(
    __import__("datetime").datetime(2026, 3, 7, 4, 5, 6)
)

# ---- writes ----
before = tree()
moved = store.copy_pictures(
    left_dir, ["pictures/photo.jpg", "pictures/missing.png"], store.device_dir(*RIGHT)
)
cases["copy_pictures"] = {"moved": moved}
moved2 = store.copy_pictures(left_dir, ["pictures/photo.jpg"], store.device_dir(*RIGHT))
cases["copy_pictures_again"] = {"moved": moved2}
(store.device_dir(*RIGHT) / "pictures" / "photo.jpg").write_bytes(b"other bytes")
moved3 = store.copy_pictures(left_dir, ["pictures/photo.jpg"], store.device_dir(*RIGHT))
cases["copy_pictures_clash"] = {"moved": moved3, "tree": tree()}

try:
    store.replace(modules / "Broken" / "module.json", b"{}", "t")
    cases["replace_damaged"] = "written"
except Exception as exc:  # noqa: BLE001
    cases["replace_damaged"] = type(exc).__name__ + ": " + str(exc)
store.replace(
    modules / "Broken" / "module.json", b'{"kind": "control.hardware"}', "t", force=True
)
cases["replace_force"] = digest(modules / "Broken" / "module.json")
store.delete_path(modules / "Broken" / "module.json", "t")
cases["after_delete"] = tree()
new_dir, made = None, None
from gremlin.modules import device_zip  # noqa: E402

key = store.id_key("New stick", "66666666-6666-6666-6666-666666666666")
existing = device_zip._folder_of(
    "New stick", "66666666-6666-6666-6666-666666666666", key
)
new_dir, made = device_zip._new_folder(
    "New stick", "66666666-6666-6666-6666-666666666666", key, existing
)
cases["new_folder"] = [
    rel(existing) if existing else None,
    rel(new_dir),
    rel(made) if made else None,
]
new2 = device_zip._new_folder(
    "Twin stick",
    TWIN_B,
    store.id_key("Twin stick", TWIN_B),
    device_zip._folder_of("Twin stick", TWIN_B, store.id_key("Twin stick", TWIN_B)),
)
cases["new_folder_twin"] = [rel(new2[0]), rel(new2[1]) if new2[1] else None]
cases["tree_end"] = tree()

# ---- the Swap, through the real store ----
cases["swap_refused_word"] = [
    library_swap._refused_word(uuid.UUID(g))
    for g in (
        "6f1d2b61-d5a0-11cf-bfc7-444553540000",
        "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
        "f0af472f-8e17-493b-a1eb-7333ee8543f2",
        "c8e4b6a1-3d92-4f17-9a50-7b2c4e8f1d60",
        VJOY_ID,
    )
]


# ---- Swap, then Restore to This Stick, with the real Library autosave ----
import shutil  # noqa: E402

# The pictures the copy tests above put in the Right stick's folder go: the run
# below starts from the layout as built.
for _extra in (store.module_file(*RIGHT).parent / "pictures").glob("photo*"):
    _extra.unlink()

import gremlin.profile  # noqa: E402
from gremlin import library_copy  # noqa: E402

XML = ROOT / "test/unit/xml/profile_auto_mapping_tool.xml"
prof = tmp / "e2e.xml"
shutil.copy(XML, prof)
first = gremlin.profile.Profile(bind=False)
first.from_xml(prof)
first.to_xml(prof)
(OUT / "e2e_in.xml").write_bytes(prof.read_bytes())
LEFT_DOC = json.loads(store.module_file(*LEFT).read_text(encoding="utf-8"))
res = library_swap.swap(
    LEFT,
    RIGHT,
    ["setup", "device_map", "appearance", "calibration", "bindings"],
    [prof],
)
cases["e2e_swap"] = {
    "ok": res["ok"],
    "error": res["error"],
    "notes": res["notes"],
    "autosaves": len(res.get("autosaves", [])),
    "left": json.loads(store.module_file(*LEFT).read_text(encoding="utf-8")),
}
(OUT / "e2e_swap.xml").write_bytes(prof.read_bytes())


def pics() -> dict[str, list[str]]:
    return {
        n: sorted(
            p.name for p in (store.module_file(*s_).parent / "pictures").iterdir()
        )
        for n, s_ in (("left", LEFT), ("right", RIGHT))
    }


cases["e2e_pictures"] = {"swap": pics()}
keys = [a if isinstance(a, str) else a.get("key") for a in res.get("autosaves", [])]
cases["e2e_keys"] = len(keys)
if keys:
    back = library_copy.restore_to_stick(keys[0])
    cases["e2e_restore"] = {
        "ok": back["ok"],
        "error": back["error"],
        "notes": back.get("notes"),
        "warnings": back.get("warnings"),
        "left": json.loads(store.module_file(*LEFT).read_text(encoding="utf-8")),
    }
    (OUT / "e2e_restore.xml").write_bytes(prof.read_bytes())
    cases["e2e_pictures"]["restore"] = pics()
    done = library_copy.copy(
        keys[0], RIGHT[0], RIGHT_ID, ["setup", "device_map", "appearance"], [prof], []
    )
    cases["e2e_copy"] = {
        "ok": done["ok"],
        "error": done["error"],
        "notes": done.get("notes"),
        "warnings": done.get("warnings"),
        "right": json.loads(store.module_file(*RIGHT).read_text(encoding="utf-8")),
        "pictures": sorted(
            p.name for p in (store.module_file(*RIGHT).parent / "pictures").iterdir()
        ),
    }

(OUT / "library_store.json").write_text(
    json.dumps(cases, indent=1, default=str), encoding="utf-8"
)
print("ok", OUT)
sys.stdout.flush()
os._exit(0)
