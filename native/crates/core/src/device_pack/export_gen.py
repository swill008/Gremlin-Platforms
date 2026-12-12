# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501, E402
"""Makes testdata/export.json for the Rust Device Pack export tests (H23B).

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/core/src/device_pack/export_gen.py

The inputs are the files of core/src/device_zip/testdata (the profile and the device
folders), so the Rust tests drive the same data. Each case is Python's answer of
gremlin/device_pack.py (plan_pack, build_pack, assemble, write_pack, save_pack,
pack_devices, pack_modes); `.gmap` answers are written as the entries in zip order with
each entry's text and compression. Paths under the temporary folders read `<MODULES>` and
`<OUT>`, written with `/`.
"""

import io
import json
import os
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = Path(tempfile.mkdtemp(prefix="pack-export-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.profile  # noqa: E402
from gremlin import (  # noqa: E402
    device_pack,
    shared_state,
    util,
    write_failure,  # noqa: E402
)
from gremlin.modules import device_zip, output, store  # noqa: E402

DATA = ROOT / "native/crates/core/src/device_zip/testdata"
OUT = ROOT / "native/crates/core/src/device_pack/testdata/export.json"
modules = tmp / "modules"
modules.mkdir()
outdir = tmp / "out"
outdir.mkdir()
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
TWIN_A = "{11111111-0000-1111-2222-333344445555}"
TWIN_B = "{22222222-0000-1111-2222-333344445555}"

meta = json.loads((DATA / "meta.json").read_text(encoding="utf-8"))
shutil.copytree(DATA / "inputs_left", modules / meta["left"]["folder"])
shutil.copytree(DATA / "inputs_vjoy1", modules / store.device_dir("vJoy 1", "").name)
broken_dir = modules / meta["broken"]["folder"]
broken_dir.mkdir()
shutil.copy(DATA / "inputs_broken_module.bin", broken_dir / "module.json")
(broken_dir / "device.json").write_text(
    json.dumps({"id": meta["broken"]["id"], "device": BROKEN}), encoding="utf-8"
)

profile = gremlin.profile.Profile(bind=False)
profile.from_xml(DATA / "profile.xml")


def norm(value):
    """Temporary folders as <MODULES> and <OUT>, separators `/`."""
    if isinstance(value, str):
        text = value.replace("\\", "/")
        for folder, word in ((modules, "<MODULES>"), (outdir, "<OUT>")):
            text = text.replace(str(folder).replace("\\", "/"), word)
        return text
    if isinstance(value, dict):
        return {k: norm(v) for k, v in value.items()}
    if isinstance(value, list):
        return [norm(v) for v in value]
    return value


def gmap_of(data: bytes) -> dict:
    """Entries in zip order: text, compression method, compressed size and the
    compressed bytes themselves (base64: timestamps live in the headers only)."""
    import base64
    import struct

    with zipfile.ZipFile(io.BytesIO(data)) as zf:
        infos = zf.infolist()
        raw = {}
        for i in infos:
            name_len, extra_len = struct.unpack_from("<HH", data, i.header_offset + 26)
            start = i.header_offset + 30 + name_len + extra_len
            raw[i.filename] = base64.b64encode(
                data[start : start + i.compress_size]
            ).decode()
        return {
            "order": [i.filename for i in infos],
            "compress": {i.filename: i.compress_type for i in infos},
            "csize": {i.filename: i.compress_size for i in infos},
            "raw": raw,
            "files": {i.filename: zf.read(i.filename).decode("utf-8") for i in infos},
        }


def resolver(name):
    folder = store.device_dir(name, "")

    def resolve(ref):
        path = (
            (modules / meta["left"]["folder"] / ref) if name == LEFT else folder / ref
        )
        return path if path.is_file() else None

    return resolve


class Dev:
    def __init__(self, name, guid):
        self.name = name
        self.device_guid = guid


traces = []
device_pack.trace = lambda *a, **k: traces.append(
    [a[0], a[1], a[2], norm(str(a[3])), a[4]]
)
write_failure._write_problem = lambda path, fallback: "fixed why: " + fallback
cases = {}


def plan_case(key, name, modes=None, notes=None, prof=profile, guid="", live=()):
    store.live_devices = lambda: [Dev(n, g) for n, g in live]
    plan = device_pack.plan_pack(name, resolver(LEFT), modes, notes, prof, guid)
    entry = {
        "args": {
            "name": name,
            "modes": modes,
            "notes": notes,
            "guid": guid,
            "live": [list(x) for x in live],
            "profile": prof is not None,
        },
        "plan": norm(plan),
    }
    if isinstance(plan, dict):
        try:
            data, info = device_pack.build_pack(plan)
            entry["built"] = {"gmap": gmap_of(data), "info": norm(info)}
        except OSError as exc:
            entry["built_error"] = str(exc)
    cases[key] = entry


notes = {"author": "  Stacie  W ", "note": "For the A-10.\n"}
plan_case("left", LEFT, None, notes, guid=BRACED)
plan_case("left_modes", LEFT, ["Flight"], {"author": None, "note": 5}, guid=BRACED)
plan_case("left_byname", LEFT, None, None, live=[(LEFT, BRACED)])
plan_case("left_profile_names", LEFT, None, notes, live=[])
plan_case("left_noprofile", LEFT, None, notes, prof=None, guid=BRACED)
plan_case("twins", "Twin", live=[("Twin", TWIN_A), (" twin ", TWIN_B)])
plan_case("twins_same_id", "Twin", live=[("Twin", TWIN_A), ("Twin", TWIN_A.lower())])
plan_case("empty_name", "   ")
plan_case("ghost", GHOST, guid=GHOST_GUID)
plan_case("broken", BROKEN, guid=BROKEN_GUID)
plan_case(
    "odd_notes",
    LEFT,
    ["Default", "Flight"],
    {"author": ["a", 1], "note": "  x  "},
    guid=BRACED,
)

# assemble: the built bytes, or why not.
store.live_devices = lambda: []
asm = device_pack.assemble(LEFT, resolver(LEFT), None, notes, profile, BRACED)
cases["assemble_ok"] = {"gmap": gmap_of(asm[0]), "info": norm(asm[1])}
cases["assemble_ghost"] = {
    "error": device_pack.assemble(
        GHOST, resolver(LEFT), None, None, profile, GHOST_GUID
    )
}
cases["assemble_empty"] = {
    "error": device_pack.assemble("", resolver(LEFT), None, None, profile, "")
}

# write_pack and save_pack.
plan = device_pack.plan_pack(LEFT, resolver(LEFT), None, notes, profile, BRACED)
dest = outdir / "left.gmap"
res = device_pack.write_pack(plan, dest)
cases["write_ok"] = {
    "result": norm(res),
    "gmap": gmap_of(dest.read_bytes()),
    "trace": norm(list(traces)),
}
traces.clear()
bad_plan = {
    "device": GHOST,
    "guid": GHOST_GUID,
    "wires": {"modes": [], "actions": [], "outputs": [], "tree": {}},
    "modes": None,
    "madeBy": "",
    "note": "",
    "photoPath": "",
}
cases["write_build_error"] = {
    "result": device_pack.write_pack(bad_plan, outdir / "x.gmap"),
    "trace": norm(list(traces)),
}
traces.clear()
real_write = store.write_file


def failing(path, data):
    raise OSError("disk says no")


store.write_file = failing
cases["write_fails"] = {
    "result": norm(device_pack.write_pack(plan, outdir / "fail.gmap")),
    "trace": norm(list(traces)),
}
traces.clear()
store.write_file = real_write
real_read = device_zip.read_gmap
device_zip.read_gmap = lambda p: "not readable"
cases["write_unreadable"] = {
    "result": norm(device_pack.write_pack(plan, outdir / "junk.gmap")),
    "trace": norm(list(traces)),
}
traces.clear()
device_zip.read_gmap = real_read

# pack_devices over the real store.
rows = [
    {
        "name": LEFT,
        "guid": BRACED,
        "connected": True,
        "hasFile": True,
        "fileName": "Left stick",
        "label": "Left (2)",
    },
    {
        "name": BROKEN,
        "guid": BROKEN_GUID,
        "connected": False,
        "hasFile": True,
        "fileName": "Broken stick",
    },
    {
        "name": GHOST,
        "guid": GHOST_GUID,
        "connected": False,
        "hasFile": False,
        "fileName": "Ghost stick",
        "label": "",
    },
    {
        "name": "Files only",
        "guid": "",
        "connected": False,
        "hasFile": 0,
        "fileName": "F",
    },
]
store.known_devices = lambda: json.loads(json.dumps(rows))
cases["pack_devices"] = {"rows": rows, "result": device_pack.pack_devices()}

# pack_modes over the open profile.
shared_state.current_profile = profile
modes = {}
for text in (
    LEFT_ID,
    BRACED,
    "",
    "zzz",
    "11111111-2222-3333-4444-555555555555",
    " " + LEFT_ID.upper() + " ",
):
    modes[text] = device_pack.pack_modes(text)
shared_state.current_profile = None
modes["no profile"] = device_pack.pack_modes(LEFT_ID)
cases["pack_modes"] = modes

OUT.parent.mkdir(exist_ok=True)
OUT.write_text(json.dumps(cases, indent=1, ensure_ascii=True) + "\n", encoding="ascii")
print("cases", len(cases))
sys.stdout.flush()
os._exit(0)
