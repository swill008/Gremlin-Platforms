"""Expected files for the Rust library_copy / library_swap tests (R-LIBCOPY)."""

import importlib.util
import json
import os
import pathlib
import shutil
import sys
import tempfile
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libcopy-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import device_library as library  # noqa: E402
from gremlin import library_copy, library_swap, shared_state, util  # noqa: E402
from gremlin.modules import store  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "_device_folders", ROOT / "test/unit/_device_folders.py"
)
_df = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_df)
put_module, put_picture = _df.put_module, _df.put_picture

XML = ROOT / "test/unit/xml/profile_auto_mapping_tool.xml"
LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
RIGHT_ID = str(uuid.UUID("12345678-1234-1234-1234-1234567890ab"))
OTHER_ID = "11111111-2222-3333-4444-555555555555"
LEFT = ("Left stick", LEFT_ID)
RIGHT = ("Right stick", RIGHT_ID)
HAS = {
    LEFT_ID: ({1, 2, 3, 4, 5}, {1, 2, 3}, {1}),
    RIGHT_ID: ({1, 2, 3, 4, 5, 6}, {1, 2}, {1}),
}
shared_state.current_profile = None

_n = [0]


def counted() -> uuid.UUID:
    _n[0] += 1
    return uuid.UUID("00000000-0000-4000-8000-%012d" % _n[0])


uuid.uuid4 = counted

calls = {"autosave": [], "last": []}


def autosave(
    name: str,
    guid: str,
    trigger: str,
    reason: str,
    profiles: list[pathlib.Path],
) -> dict[str, object]:
    calls["autosave"].append([name, guid, trigger, reason, [str(p) for p in profiles]])
    return {
        "ok": True,
        "error": "",
        "warnings": [],
        "notes": [],
        "setups": [{"key": "set-" + str(len(calls["autosave"]))}],
    }


library.autosave = autosave
library.set_last_change = lambda op, keys, label, detail=None, undone=False: calls[
    "last"
].append([op, list(keys), label, detail])
modules = tmp / "modules"
modules.mkdir()
util.modules_dir = lambda: modules
store.connected_input_ids = lambda guid: HAS.get(guid)
library.shown = lambda name, guid="": name
library.own_name = lambda name, guid="": name


# ---- change output (one stick) ----
def prof_copy(name: str) -> pathlib.Path:
    # Saved once by Python first, so the actions are in the form Python writes them.
    p = tmp / name
    shutil.copy(XML, p)
    first = gremlin.profile.Profile(bind=False)
    first.from_xml(p)
    first.to_xml(p)
    return p


p1 = prof_copy("co1.xml")
(OUT / "co1_in.xml").write_bytes(p1.read_bytes())
library_copy._copyable = lambda g: True
library_copy._special = lambda u: False
from gremlin.modules import output  # noqa: E402

output.vjoy_allows = lambda vid, kind, number: not (vid == 2 and number == 4)
plan = library_copy.plan_output(*LEFT, {1: 2}, False, [p1])
res = library_copy.change_output(*LEFT, {1: 2}, False, [p1])
(OUT / "co1_profile.xml").write_bytes(p1.read_bytes())
(OUT / "co1.json").write_text(
    json.dumps(
        {
            "plan": plan,
            "result": {
                k: res[k] for k in ("ok", "error", "warnings", "notes", "autosaves")
            },
            "changed": [pathlib.Path(c).name for c in res["changed"]],
            "calls": calls["autosave"],
            "last": calls["last"],
        },
        indent=1,
        default=str,
    ),
    encoding="utf-8",
)

# ---- change output with the other stick swapped ----
calls["autosave"].clear()
calls["last"].clear()
p2 = prof_copy("co2.xml")
prof = gremlin.profile.Profile(bind=False)
prof.from_xml(p2)
left = uuid.UUID(LEFT_ID)
other = uuid.UUID(OTHER_ID)
from gremlin.profile import Profile, reachable  # noqa: E402

moving = []
for item in prof.inputs.get(left, []):
    if any(
        getattr(a, "tag", "") == "map-to-vjoy" and a.vjoy_device_id == 2
        for a in reachable(Profile.roots_of([item]))
    ):
        moving.append(item)
prof.move_inputs(moving, left, other)
prof.device_database.devices[other] = gremlin.profile.DeviceInfo(other, "Other Stick")
prof.device_database.devices[left] = gremlin.profile.DeviceInfo(left, "Left stick")
prof.to_xml(p2)
(OUT / "co2_in.xml").write_bytes(p2.read_bytes())
plan = library_copy.plan_output(*LEFT, {1: 2}, True, [p2])
res = library_copy.change_output(*LEFT, {1: 2}, True, [p2])
(OUT / "co2_profile.xml").write_bytes(p2.read_bytes())
(OUT / "co2.json").write_text(
    json.dumps(
        {
            "plan": plan,
            "result": {
                k: res[k] for k in ("ok", "error", "warnings", "notes", "autosaves")
            },
            "calls": calls["autosave"],
            "last": calls["last"],
        },
        indent=1,
        default=str,
    ),
    encoding="utf-8",
)

# ---- swap ----
calls["autosave"].clear()
calls["last"].clear()
photo = put_picture(modules, LEFT[0], "photo.jpg", b"left photo", LEFT_ID)
picture = put_picture(modules, RIGHT[0], "map.png", b"right map", RIGHT_ID)
left_doc = {
    "kind": "control.hardware",
    "device": "Left stick",
    "claim": {
        "buttons": [1, 2, 5],
        "axes": [3],
        "hats": [],
        "friendly": {"button:1": "Fire", "axis:3": "Throttle"},
    },
    "calibration": {"1": [0, 500, 1000], "3": [10, 20, 30]},
    "view": {"layout": "left view"},
    "nodes": [
        {
            "id": "bg",
            "kind": "draw",
            "shape": "image",
            "plane": "background",
            "src": photo,
        }
    ],
}
right_doc = {
    "kind": "control.hardware",
    "device": "Right stick",
    "claim": {
        "buttons": [3, 6],
        "axes": [],
        "hats": [],
        "friendly": {"button:3": "Trigger", "button:6": "Pinkie"},
    },
    "layout": {
        "groups": ["Right"],
        "order": ["button:3"],
        "group_of": {"button:3": "Right"},
    },
    "nodes": [{"id": "n1", "kind": "image", "src": picture}],
}
put_module(modules, LEFT[0], left_doc, LEFT_ID)
put_module(modules, RIGHT[0], right_doc, RIGHT_ID)
(OUT / "swap_left_in.json").write_text(json.dumps(left_doc, indent=1), encoding="utf-8")
(OUT / "swap_right_in.json").write_text(
    json.dumps(right_doc, indent=1), encoding="utf-8"
)
p3 = prof_copy("sw1.xml")
(OUT / "swap_in.xml").write_bytes(p3.read_bytes())
ALL = ["setup", "device_map", "appearance", "calibration", "bindings"]
plan = library_swap.plan_swap(LEFT, RIGHT, ALL, [p3])
res = library_swap.swap(LEFT, RIGHT, ALL, [p3])
(OUT / "swap_profile.xml").write_bytes(p3.read_bytes())
(OUT / "swap_left_out.json").write_text(
    json.dumps(
        json.loads(store.module_file(*LEFT).read_text(encoding="utf-8")), indent=1
    ),
    encoding="utf-8",
)
(OUT / "swap_right_out.json").write_text(
    json.dumps(
        json.loads(store.module_file(*RIGHT).read_text(encoding="utf-8")), indent=1
    ),
    encoding="utf-8",
)
(OUT / "swap.json").write_text(
    json.dumps(
        {
            "plan_warnings": plan["warnings"],
            "result": {
                k: res[k]
                for k in ("ok", "error", "warnings", "notes", "autosaves", "label")
            },
            "calls": calls["autosave"],
            "last": calls["last"],
            "left_pictures": sorted(
                p.name for p in (store.module_file(*LEFT).parent / "pictures").iterdir()
            ),
            "right_pictures": sorted(
                p.name
                for p in (store.module_file(*RIGHT).parent / "pictures").iterdir()
            ),
        },
        indent=1,
        default=str,
    ),
    encoding="utf-8",
)
print("ok", OUT)
sys.stdout.flush()
os._exit(0)
