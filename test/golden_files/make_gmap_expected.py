"""Computes expected entries for the Rust core::device_zip tests (R-GMAP).

Run with the Poetry venv Python and a temporary USERPROFILE:
    python test/golden_files/make_gmap_expected.py <repo root> <out dir>
Writes the inputs the Rust test loads (profile, module files, pictures) and, per case,
`<case>.json` = {"order": [entry names in zip order], "files": {name: text}} read from
Python's zip. Pictures are plain ASCII bytes so the entries can be stored as text.
Mirrors test/unit/test_device_zip.py and test_b2_zip.py (build_gmap) and
test_ld_pack.py (collect_wires); `_contents` is device_library._contents.
"""

import importlib.util
import io
import json
import os
import pathlib
import shutil
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
OUT.mkdir(parents=True, exist_ok=True)
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="gmap-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import device_library as library  # noqa: E402
from gremlin import device_pack, shared_state, util  # noqa: E402
from gremlin.modules import device_zip, output, store  # noqa: E402

_spec = importlib.util.spec_from_file_location(
    "_device_folders", ROOT / "test/unit/_device_folders.py"
)
_df = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_df)
put_module, put_picture = _df.put_module, _df.put_picture

modules = tmp / "modules"
modules.mkdir()
util.modules_dir = lambda: modules
shared_state.current_profile = None
util.get_code_version = lambda: "9.9.9-test"


class _Now:
    def isoformat(self, timespec: str = "seconds") -> str:
        return "2026-01-02T03:04:05"


class _DT:
    @staticmethod
    def now() -> _Now:
        return _Now()


device_zip.datetime = _DT
output.vjoy_module_name = lambda vid: "vJoy 1" if int(vid) == 1 else ""
output.vjoy_allows = lambda vid, kind, number: not (int(vid) == 1 and int(number) == 4)

LEFT_ID = "97b77b40-07d8-11f0-8028-444553540000"
LEFT = "Left stick"
BRACED = "{97B77B40-07D8-11F0-8028-444553540000}"
GHOST = "Ghost stick"
GHOST_GUID = "{AAAAAAAA-0000-1111-2222-333344445555}"
BROKEN = "Broken stick"
BROKEN_GUID = "{BBBBBBBB-0000-1111-2222-333344445555}"

# ---- the profile: Python saved it once; input 2 moved to a second mode ----
lines = (
    (ROOT / "test/unit/xml/profile_auto_mapping_tool.xml")
    .read_text(encoding="utf-8-sig")
    .splitlines(keepends=True)
)
n = 0
for i, line in enumerate(lines):
    if line.strip() == "<mode>Default</mode>" and i < 100:
        n += 1
        if n == 2:
            lines[i] = line.replace("Default", "Flight")
    if line.strip() == "<mode>EmptyMode</mode>":
        lines[i] = line.replace("<mode>", '<mode parent="Default">') + line.replace(
            "<mode>", '<mode parent="Default">'
        ).replace("EmptyMode", "Flight")
src = tmp / "src.xml"
src.write_text("".join(lines), encoding="utf-8")
first = gremlin.profile.Profile(bind=False)
first.from_xml(src)
saved = tmp / "profile.xml"
first.to_xml(saved)
(OUT / "profile.xml").write_bytes(saved.read_bytes())
profile = gremlin.profile.Profile(bind=False)
profile.from_xml(saved)

# ---- the device folders ----
doc = {
    "kind": "control.hardware",
    "device": LEFT,
    "direction": "source",
    "boundGuidLocal": BRACED,
    "boundName": LEFT,
    "claim": {
        "buttons": [1, 2],
        "axes": [],
        "hats": [],
        "keys": [],
        "friendly": {"button:1": "Größe 日本 \U0001f600"},
    },
    "deviceImage": "pictures/device-image.png",
    "view": {"zoom": 1.5, "pan": [0.0, 1e-05]},
    "nodes": [
        {
            "kind": "draw",
            "shape": "image",
            "plane": "background",
            "src": "pictures/photo.png",
        },
        {"kind": "image", "shape": "image", "src": "Left stick/chip.png"},
        {
            "kind": "group",
            "children": [{"kind": "image", "src": "C:/outside/skip.png"}],
        },
        {"kind": "btn", "hwId": 1},
    ],
}
put_module(modules, LEFT, doc, BRACED)
for file, data in (
    ("photo.png", b"photo-bytes"),
    ("chip.png", b"chip-bytes"),
    ("device-image.png", b"image-bytes"),
    ("unused.png", b"not named"),
):
    put_picture(modules, LEFT, file, data, BRACED)
vdoc = {
    "kind": "control.output",
    "device": "vJoy 1",
    "direction": "dest",
    "boundName": "vJoy 1",
    "claim": {"buttons": [1, 2, 3], "axes": [1], "hats": [], "keys": []},
    "nodes": [{"kind": "image", "shape": "image", "src": "pictures/vj.png"}],
}
put_module(modules, "vJoy 1", vdoc)
put_picture(modules, "vJoy 1", "vj.png", b"vjoy-picture")
damaged = b"{ this is not json"
put_module(modules, BROKEN, damaged, BROKEN_GUID)
shutil.copytree(
    modules / store.device_dir(LEFT, BRACED).name,
    OUT / "inputs_left",
    dirs_exist_ok=True,
)
shutil.copytree(
    modules / store.device_dir("vJoy 1", "").name,
    OUT / "inputs_vjoy1",
    dirs_exist_ok=True,
)
(OUT / "inputs_broken_module.bin").write_bytes(damaged)
for p in (OUT / "inputs_left", OUT / "inputs_vjoy1"):
    for f in p.rglob("*"):
        pass


def dump(name: str, data: bytes) -> None:
    with zipfile.ZipFile(io.BytesIO(data)) as zf:
        order = zf.namelist()
        files = {n: zf.read(n).decode("utf-8") for n in order}
    (OUT / f"{name}.json").write_text(
        json.dumps({"order": order, "files": files}, indent=1, ensure_ascii=True),
        encoding="utf-8",
    )


wires = device_pack._collect_wires(LEFT_ID, None, profile)
(OUT / "wires_all.json").write_text(json.dumps(wires, indent=1), encoding="utf-8")
wires_default = device_pack._collect_wires(LEFT_ID, ["Default"], profile)
(OUT / "wires_default.json").write_text(
    json.dumps(wires_default, indent=1), encoding="utf-8"
)
(OUT / "wires_none.json").write_text(
    json.dumps(device_pack._collect_wires("", None, profile)), encoding="utf-8"
)
(OUT / "wires_other.json").write_text(
    json.dumps(
        device_pack._collect_wires(
            "11111111-2222-3333-4444-555555555555", None, profile
        )
    ),
    encoding="utf-8",
)

meta = {}
for key, (name, guid) in {
    "left": (LEFT, BRACED),
    "ghost": (GHOST, GHOST_GUID),
    "broken": (BROKEN, BROKEN_GUID),
}.items():
    meta[key] = {
        "device": store.shown_name_of(name, guid),
        "id": store.id_key(name, guid),
        "direction": store.direction_for(name, guid),
        "folder": store.device_dir(name, guid).name,
    }
(OUT / "meta.json").write_text(json.dumps(meta, indent=1), encoding="utf-8")

dump(
    "plain",
    device_zip.build_gmap(
        LEFT, BRACED, None, made_by="  Stacie  W ", note="For the A-10.\n"
    ),
)
dump("wires", device_zip.build_gmap(LEFT, BRACED, wires))
dump("wires_flight", device_zip.build_gmap(LEFT, BRACED, wires, modes=["Flight"]))
dump(
    "wires_nomodes",
    device_zip.build_gmap(LEFT, BRACED, device_pack._collect_wires("", None, profile)),
)
dump("nofile", device_zip.build_gmap(GHOST, GHOST_GUID, wires, no_file_ok=True))
dump("nofile_nobind", device_zip.build_gmap(GHOST, GHOST_GUID, None, no_file_ok=True))
dump("damaged", device_zip.build_gmap(BROKEN, BROKEN_GUID, None, keep_damaged=True))
refusals = {
    "no_file": device_zip.build_gmap(GHOST, GHOST_GUID, None),
    "damaged": device_zip.build_gmap(BROKEN, BROKEN_GUID, None),
    "empty_name": device_zip.build_gmap("  ", "", None),
}
(OUT / "refusals.json").write_text(json.dumps(refusals, indent=1), encoding="utf-8")


# the library's _build and _contents
def shown(d: tuple[object, ...]) -> dict[str, object]:
    return {"holds": d[0], "modes": d[1], "actions": d[2], "vjoys": d[3]}


cases = {}
for case, (name, guid, prof, keep) in {
    "setup_plain": (LEFT, BRACED, None, False),
    "setup_wires": (LEFT, BRACED, profile, False),
    "setup_exact": (LEFT, BRACED, profile, True),
    "setup_damaged": (BROKEN, BROKEN_GUID, None, True),
    "setup_nofile": (GHOST, GHOST_GUID, profile, True),
}.items():
    built = library._build(name, guid, prof, keep)
    data, info = built
    dump(case, data)
    pack = library._read_pack(data)
    cases[case] = {
        "contents": shown(library._contents(pack)),
        "damaged": info["damaged"][0] if "damaged" in info else None,
        "damaged_bytes": info["damaged"][1].decode("latin-1")
        if "damaged" in info
        else None,
        "exact": info["exact"][0] if "exact" in info else None,
    }
(OUT / "setups.json").write_text(json.dumps(cases, indent=1), encoding="utf-8")

# ---- RUST-GMAP-DIFFS: actions as Python writes them ----
# profile_norm.xml is hand-edited (not Python-saved): the Condition's lists and its
# label and mode properties out of order, a Map to Xbox with a non-canonical target,
# an out-of-range pad and a text bool, and a Chain whose lists are numbered 1 and 5
# under the Root. Rust loads it as written; wires_norm.json is what Python's
# collect_wires makes of it.
from xml.etree import ElementTree as ET  # noqa: E402

COND = "a5a0d95b-6e48-4d12-83ea-a67bb72b67cd"
XB1 = "e522fe6a-09e7-4b90-b823-42da47753502"
ROOT2 = "48fdc668-ed52-4a2b-871f-8891eec77705"
CHAIN = "cccccccc-0000-4000-8000-000000000001"
XB2 = "cccccccc-0000-4000-8000-000000000002"
VJ = "6f0eca22-7a39-4eff-a349-8202c1c6182c"


def prop(kind: object, name: object, value: object) -> ET.Element:
    p = ET.Element("property", {"type": kind})
    ET.SubElement(p, "name").text = name
    ET.SubElement(p, "value").text = value
    return p


def ids(tag: object, *values: object) -> ET.Element:
    e = ET.Element(tag)
    for v in values:
        ET.SubElement(e, "action-id").text = v
    return e


tree = ET.parse(saved)
lib = tree.getroot().find("library")
by_id = {a.get("id"): a for a in lib}
cond = by_id[COND]
kids = list(cond)
true_a = next(k for k in kids if k.tag == "true-actions")
false_a = next(k for k in kids if k.tag == "false-actions")
lm = [
    k
    for k in kids
    if k.tag == "property" and k.findtext("name") in ("action-label", "activation-mode")
]
for k in (true_a, false_a, *lm):
    cond.remove(k)
cond.insert(0, lm[1])  # the mode, then the label, first
cond.insert(1, lm[0])
cond.append(false_a)
cond.append(true_a)
old = by_id[XB1]
idx = list(lib).index(old)
lib.remove(old)
xb1 = ET.Element("action", {"id": XB1, "type": "map-to-xbox"})
for e in (
    prop("string", "xbox-target", " Left-Stick-X "),
    prop("int", "xbox-device-id", "9"),
    prop("bool", "button-inverted", "1"),
    prop("activation-mode", "activation-mode", "both"),
    prop("string", "action-label", "Left stick out"),
):
    xb1.append(e)
lib.insert(idx, xb1)
xb2 = ET.Element("action", {"id": XB2, "type": "map-to-xbox"})
for e in (
    prop("string", "xbox-target", "nonsense"),
    prop("int", "xbox-device-id", "2"),
    prop("string", "action-label", ""),
    prop("activation-mode", "activation-mode", "both"),
):
    xb2.append(e)
chain = ET.Element("action", {"id": CHAIN, "type": "chain"})
chain.append(ids("chain-5", XB2))
chain.append(ids("chain-1", VJ))
for e in (
    prop("float", "timeout", "1"),
    prop("string", "action-label", ""),
    prop("activation-mode", "activation-mode", "both"),
):
    chain.append(e)
lib.append(xb2)
lib.append(chain)
by_id[ROOT2].find("actions").append(ET.Element("action-id"))
by_id[ROOT2].find("actions")[-1].text = CHAIN
tree.write(OUT / "profile_norm.xml", encoding="utf-8", xml_declaration=True)
norm = gremlin.profile.Profile(bind=False)
norm.from_xml(OUT / "profile_norm.xml")
(OUT / "wires_norm.json").write_text(
    json.dumps(device_pack._collect_wires(LEFT_ID, None, norm), indent=1),
    encoding="utf-8",
)

# a bad wires.json travels through build_gmap and is refused on read-back
bad = {
    "modes": [{"name": "Default", "lines": "nope", "inputs": []}],
    "actions": [],
    "outputs": [],
    "tree": {},
}
bad_zip = device_zip.build_gmap(LEFT, BRACED, bad)
(OUT / "read_back_bad.json").write_text(
    json.dumps({"wires": bad, "problem": library._read_pack(bytes(bad_zip))}, indent=1),
    encoding="utf-8",
)
print("ok", OUT)
sys.stdout.flush()
os._exit(0)
