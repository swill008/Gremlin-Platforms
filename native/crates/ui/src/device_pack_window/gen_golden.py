# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN204, E501
"""Makes testdata/golden.json: the real Python Device Pack slots of
gremlin/ui/hardware_profile.py driven over fakes (H23B).

Run from the repo root with the Poetry Python and a temporary USERPROFILE:
    python native/crates/ui/src/device_pack_window/gen_golden.py

Each scenario: a slot, its arguments, and `fake` (what each owner answers: any value, or
{"$raise": text}; {"$by": {key: value}, "$else": value} answers by the call's key). The
output adds `calls` (the owner calls in order, with the arguments Python passes), `result`
(the slot's return value, or {"$raise": text}) and `events` (log lines and signals in
order). The Rust tests build the same fakes from `fake`.
"""

import copy
import json
import logging
import os
import sys
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import importlib.util  # noqa: E402

import gremlin.device_pack as dp  # noqa: E402
import gremlin.shared_state as shared_state  # noqa: E402

# The Device Pack slots left hardware_profile.py for Rust (2026-12-12); their frozen copy.
_spec = importlib.util.spec_from_file_location(
    "frozen_hardware_profile_pack", Path(__file__).parent / "testdata" / "frozen_hardware_profile_pack.py"
)
frozen = importlib.util.module_from_spec(_spec)
sys.modules["frozen_hardware_profile_pack"] = frozen
_spec.loader.exec_module(frozen)
hp = frozen.hp  # the Python HardwareProfile's frozen copy (moved to Rust, H23)
from gremlin import threads  # noqa: E402
from gremlin.modules import store  # noqa: E402
from gremlin.ui.util import to_local_path  # noqa: E402

OUT = Path(__file__).parent / "testdata" / "golden.json"
DEFAULT_MODULE = "C:\\mods\\default\\module.json"


class Run:
    """One scenario's fakes and recordings."""

    def __init__(self, sc):
        self.sc = sc
        self.fake = sc.get("fake", {})
        self.calls = []
        self.events = []
        self.active = False

    def rec(self, *call):
        if self.active:
            self.calls.append(list(call))

    def ans(self, key, default=None, sub=None):
        value = self.fake.get(key, default)
        if sub is not None and isinstance(value, dict) and "$by" in value:
            value = value["$by"].get(sub, value.get("$else", default))
        if isinstance(value, dict) and "$raise" in value:
            raise Exception(value["$raise"])
        return copy.deepcopy(value)


class LogCatch(logging.Handler):
    def __init__(self, run):
        super().__init__()
        self.run = run

    def emit(self, record):
        self.run.events.append(["log", record.levelname, record.getMessage()])


def install(run):
    """Patches the owners; returns the undo function."""
    saved = []

    def put(obj, name, value):
        saved.append((obj, name, getattr(obj, name)))
        setattr(obj, name, value)

    sc = run.sc
    files = set(sc.get("files", []))
    inside = set(sc.get("inside", []))
    sizes = sc.get("sizes", {})

    real_is_file = Path.is_file
    real_stat = Path.stat

    def is_file(self):
        if not run.active:
            return real_is_file(self)
        run.rec("is_file", str(self))
        return str(self) in files

    def stat(self, *a, **k):
        if not run.active:
            return real_stat(self, *a, **k)
        run.rec("file_size", str(self))
        if str(self) not in sizes:
            raise FileNotFoundError(f"no such file {self}")

        class S:
            st_size = sizes[str(self)]

        return S()

    put(Path, "is_file", is_file)
    put(Path, "stat", stat)
    put(
        hp,
        "_export_dir",
        lambda: Path(run.ans("export_dir", "C:\\Users\\Pat\\Pictures\\Gremlin")),
    )

    def shown_name_of(name, guid=""):
        run.rec("shown_name_of", name, guid)
        return run.ans("shown_name_of", name)

    def folder_name_for(shown):
        run.rec("folder_name_for", shown)
        return run.ans("folder_name_for", shown)

    def known_devices():
        run.rec("known_devices")
        return run.ans("known_devices", [])

    def module_file(name, guid=""):
        run.rec("module_file", name, guid)
        return Path(run.ans("module_file", DEFAULT_MODULE, sub=name))

    def damage_of(path):
        run.rec("damage_of", str(path))
        return run.ans("damage_of", "", sub=str(path))

    def match(name, guid=None):
        run.rec(*(["match_known_device", name] + ([guid] if guid is not None else [])))
        return run.ans("match_device", None, sub=guid)

    def read_path(path):
        run.rec("read_module", str(path))
        return run.ans("read_module", {}, sub=str(path))

    def is_inside(path):
        run.rec("is_inside", str(path))
        return str(path) in inside

    def shown_photo_ref(doc, pred):
        run.rec("shown_photo_ref")
        return run.ans("shown_photo_ref", "")

    def named_refs(doc):
        run.rec("named_refs")
        return set(run.ans("named_refs", []))

    def direction_for(name, guid=""):
        run.rec("direction_for", name, guid)
        return run.ans("direction_for", "source")

    for n, f in [
        ("shown_name_of", shown_name_of),
        ("folder_name_for", folder_name_for),
        ("known_devices", known_devices),
        ("module_file", module_file),
        ("damage_of", damage_of),
        ("read_path", read_path),
        ("is_inside", is_inside),
        ("shown_photo_ref", shown_photo_ref),
        ("named_refs", named_refs),
        ("direction_for", direction_for),
    ]:
        put(store, n, f)
    put(dp, "_match_pack_device", match)
    put(frozen, "_match_pack_device", match)

    def export_refusal(path):
        run.rec("export_refusal", str(path))
        return run.ans("export_refusal", "", sub=str(path))

    put(dp, "export_refusal", export_refusal)

    def mk(name, args=lambda a, k: a, ret=None):
        def f(*a, **k):
            run.rec(name, *[str(x) if isinstance(x, Path) else x for x in args(a, k)])
            return run.ans(name, ret)

        return f

    put(dp, "describe_zip", mk("describe_zip"))
    put(
        dp,
        "apply_zip",
        mk("apply_zip", lambda a, k: [a[0], a[1], a[2], k.get("target_guid", "")]),
    )
    put(dp, "import_as_new", mk("import_as_new"))
    put(
        dp,
        "preview_import",
        mk("preview_import", lambda a, k: [a[0], a[1], a[2], k.get("target_guid", "")]),
    )
    put(dp, "preview_new", mk("preview_new"))
    put(dp, "undo_import", mk("undo_import", lambda a, k: [a[0]]))
    put(dp, "drop_import_undo", mk("drop_import_undo"))
    put(dp, "drop_preview", mk("drop_preview"))
    put(dp, "can_undo_import", mk("can_undo_import", ret=False))

    def assemble(name, resolver, modes, notes, guid=""):
        run.rec("assemble", name, modes, notes, guid)
        r = run.ans("assemble")
        return r["refused"] if "refused" in r else (b"", {"h": r["built"]})

    def plan_pack(name, resolver, modes, notes, guid=""):
        run.rec("plan_pack", name, modes, notes, guid)
        r = run.ans("plan_pack")
        return r["refused"] if "refused" in r else {"h": r["built"]}

    def save_pack(data, info, dest):
        run.rec("save_pack", info["h"], str(dest))
        return run.ans("save_pack")

    put(dp, "assemble", assemble)
    put(dp, "plan_pack", plan_pack)
    put(dp, "save_pack", save_pack)

    def resolver_for(self, device_name, guid):
        def resolve(ref):
            run.rec("resolve", device_name, guid, ref)
            r = run.ans("resolve", None, sub=ref)
            return Path(r) if r else None

        return resolve

    put(hp.HardwareProfile, "_resolver_for", resolver_for)

    def autosave(name, guid, kind, label, paths):
        run.rec("autosave", name, guid, label)
        return run.ans("autosave", "")

    put(hp, "_autosave", autosave)
    put(hp, "_open_profile_paths", lambda: [])

    def start(name, fn, *args):
        run.rec("start_export", args[1]["h"], str(args[2]))
        run.ans("start_export")

    put(threads, "start", start)

    def export_failure(dest, fallback=""):
        run.rec("export_failure", str(dest), fallback)
        return run.ans("export_failure", "Export failed. x could not be written")

    put(hp, "export_failure", export_failure)

    # The open profile, for pack_modes.
    prof = sc.get("profile")
    if prof is None:
        put(shared_state, "current_profile", None)
    else:

        class Item:
            def __init__(self, mode, seq):
                self.mode = mode
                self.action_sequences = [object()] if seq else []

        class Prof:
            inputs = {uuid.UUID(prof["guid"]): [Item(m, s) for m, s in prof["items"]]}

        put(shared_state, "current_profile", Prof())

    def undo():
        for obj, name, value in reversed(saved):
            setattr(obj, name, value)

    return undo


def run_scenario(sc):
    run = Run(sc)
    syslog = logging.getLogger("system")
    handler = LogCatch(run)
    syslog.addHandler(handler)
    old_level = syslog.level
    syslog.setLevel(logging.DEBUG)
    undo = install(run)
    obj = frozen.HardwareProfile()
    obj.packExportingChanged.connect(
        lambda: run.events.append(["signal", "packExportingChanged"])
    )
    obj.packExported.connect(lambda s: run.events.append(["signal", "packExported", s]))
    st = sc.get("state", {})
    if "device_guid" in st:
        obj.setDeviceGuid(st["device_guid"])
    if st.get("exporting"):
        obj._pack_exporting = True
    slot, a = sc["slot"], sc.get("args", [])
    run.active = True
    try:
        if slot == "packDone":
            obj._pack_done(*a)
            app.processEvents()
            result = None
        elif slot == "worker":
            done = []

            def write(plan, dest):
                run.rec("write_pack")
                return run.ans("write_pack")

            frozen._pack_in_background(write, {"h": 0}, Path(a[0]), done.append)
            result = done[0] if done else None
        else:
            result = getattr(obj, slot)(*a)
    except Exception as exc:  # noqa: BLE001
        result = {"$raise": str(exc)}
    finally:
        run.active = False
        undo()
        syslog.removeHandler(handler)
        syslog.setLevel(old_level)
    out = dict(sc)
    out["calls"] = run.calls
    out["result"] = result
    out["events"] = run.events
    out["exporting_after"] = obj._pack_exporting
    return out


# ---- scenarios ------------------------------------------------------------------------

D = "C:\\mods\\Stick A\\module.json"
SC = []


def add(name, slot, *args, **kw):
    SC.append({"name": name, "slot": slot, "args": list(args), **kw})


# packDevices
rows = [
    {
        "name": "Stick A",
        "guid": "{AAA}",
        "connected": True,
        "hasFile": True,
        "fileName": "Stick A",
        "label": "Stick A",
    },
    {
        "name": "Stick B",
        "guid": "{BBB}",
        "connected": False,
        "hasFile": True,
        "fileName": "B",
        "label": "Stick B (2)",
    },
    {
        "name": "Files only",
        "guid": "",
        "connected": False,
        "hasFile": False,
        "fileName": "F",
    },
    {
        "name": "\u00dcn\u00efcode",
        "guid": "",
        "connected": False,
        "hasFile": True,
        "fileName": "U",
        "label": "",
    },
]
add(
    "pack devices",
    "packDevices",
    fake={
        "known_devices": rows,
        "module_file": {"$by": {"Stick B": "C:\\mods\\B\\module.json"}, "$else": D},
        "damage_of": {"$by": {"C:\\mods\\B\\module.json": "bad json"}, "$else": ""},
    },
)
add("pack devices none", "packDevices", fake={"known_devices": []})
add("pack devices raises", "packDevices", fake={"known_devices": {"$raise": "boom"}})

# peekPackDeviceById
doc = {"deviceImage": "pictures/a.png", "x": 1}
A_PNG = "C:\\mods\\Stick A\\pictures\\a.png"
peek_fake = {
    "module_file": D,
    "read_module": doc,
    "shown_photo_ref": "pictures/a.png",
    "named_refs": [
        "pictures/b.png",
        "pictures/a.png",
        "pictures/c.png",
        "pictures/gone.png",
    ],
    "resolve": {
        "$by": {
            "pictures/a.png": A_PNG,
            "pictures/b.png": "C:\\mods\\Stick A\\pictures\\b.png",
            "pictures/c.png": "C:\\mods\\Stick A\\pictures\\A.PNG",
        },
        "$else": None,
    },
}
sizes = {
    D: 1500,
    A_PNG: 20480,
    "C:\\mods\\Stick A\\pictures\\b.png": 3000000,
    "C:\\mods\\Stick A\\pictures\\A.PNG": 5,
}
UID = "11111111-2222-3333-4444-555555555555"
add("peek by id", "peekPackDeviceById", "Stick A", "{AAA}", fake=peek_fake, sizes=sizes)
add(
    "peek modes",
    "peekPackDeviceById",
    "Stick A",
    UID,
    fake=peek_fake,
    sizes=sizes,
    profile={
        "guid": UID,
        "items": [
            ["Default", True],
            ["Combat", True],
            ["Combat", True],
            ["", True],
            ["Idle", False],
            ["\u00c9clair", True],
        ],
    },
)
add(
    "peek by id matching",
    "peekPackDeviceById",
    "  Stick   A ",
    "",
    fake={**peek_fake, "match_device": {"name": "Stick A", "guid": UID}},
    sizes=sizes,
    profile={"guid": UID, "items": [["Default", True], ["Combat", True]]},
)
add(
    "peek no match",
    "peekPackDeviceById",
    "Stick A",
    "",
    fake={**peek_fake, "match_device": None},
    sizes=sizes,
)
add("peek empty name", "peekPackDeviceById", "   ", "{AAA}", fake={})
add(
    "peek no file",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake={
        "module_file": D,
        "export_refusal": "This device has no module file yet.",
        "read_module": {},
    },
)
add(
    "peek refused damaged",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake={
        "module_file": D,
        "export_refusal": {
            "$by": {D: "The module file x is damaged (bad), so it can't be exported."},
            "$else": "",
        },
    },
)
add(
    "peek empty doc",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake={"module_file": D, "read_module": {}},
    sizes={D: 3},
)
add(
    "peek stat raises",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake=peek_fake,
    sizes={},
)
add(
    "peek small",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake={
        "module_file": D,
        "read_module": {"a": 1},
        "shown_photo_ref": "",
        "named_refs": [],
    },
    sizes={D: 1},
)
add(
    "peek no photo found",
    "peekPackDeviceById",
    "Stick A",
    "{AAA}",
    fake={
        "module_file": D,
        "read_module": {"a": 1},
        "shown_photo_ref": "pictures/z.png",
        "named_refs": [],
        "resolve": {},
    },
    sizes={D: 9999},
)

# peekPackZip
zipf = "C:\\Users\\Pat\\Pack One.gmap"
desc = {"ok": True, "sections": [{"id": "x", "items": []}]}
add(
    "peek zip ok",
    "peekPackZip",
    "file:///C:/Users/Pat/Pack%20One.gmap",
    files=[zipf],
    fake={"describe_zip": desc},
)
add(
    "peek zip text path",
    "peekPackZip",
    zipf,
    files=[zipf],
    fake={"describe_zip": "This file is damaged."},
)
add("peek zip missing", "peekPackZip", "file:///C:/nope.gmap", files=[])
add("peek zip empty", "peekPackZip", "", files=[])
add(
    "peek zip raises",
    "peekPackZip",
    zipf,
    files=[zipf],
    fake={"describe_zip": {"$raise": "zip boom"}},
)

# exportPack
sync_fake = {"assemble": {"built": 7}, "save_pack": {"ok": True, "path": "x"}}
dest_url = "file:///C:/Users/Pat/Docs/out.gmap"
add(
    "export sync",
    "exportPack",
    "Stick A",
    dest_url,
    json.dumps(
        {
            "modes": ["Default", 3, None, True, 1.5],
            "author": "Pat",
            "note": None,
            "guid": " {AAA} ",
        }
    ),
    fake=sync_fake,
)
add(
    "export sync odd modes",
    "exportPack",
    "Stick A",
    dest_url,
    json.dumps(
        {
            "modes": [
                1.0,
                {"a": 1, "b": [1, "x"]},
                [1, 2],
                "x",
                1e22,
                -0.0,
                "\u00e9",
                False,
                10**20,
            ],
            "guid": 7,
        }
    ),
    fake=sync_fake,
)
add(
    "export sync options blanks",
    "exportPack",
    "Stick A",
    dest_url,
    "  \u2003 ",
    fake=sync_fake,
)
add(
    "export sync guid padded",
    "exportPack",
    "Stick A",
    dest_url,
    json.dumps({"guid": "\u2003{AAA}\u00a0\n"}),
    fake=sync_fake,
)
add("export sync no options", "exportPack", "Stick A", dest_url, "", fake=sync_fake)
add(
    "export sync bad options",
    "exportPack",
    "Stick A",
    dest_url,
    "{not json",
    fake=sync_fake,
)
add(
    "export sync list options",
    "exportPack",
    "Stick A",
    dest_url,
    "[1, 2]",
    fake=sync_fake,
)
add(
    "export sync modes not list",
    "exportPack",
    "Stick A",
    dest_url,
    json.dumps({"modes": "Default", "guid": 5, "author": 4}),
    fake=sync_fake,
)
add(
    "export sync refused",
    "exportPack",
    "Stick A",
    dest_url,
    "",
    fake={"assemble": {"refused": "More than one device is called Stick A"}},
)
add(
    "export sync ext added",
    "exportPack",
    "Stick A",
    "file:///C:/Users/Pat/Docs/out.txt",
    "",
    fake=sync_fake,
)
add(
    "export sync no ext",
    "exportPack",
    "Stick A",
    "C:\\Users\\Pat\\Docs\\out",
    "",
    fake=sync_fake,
)
add(
    "export sync upper ext",
    "exportPack",
    "Stick A",
    "C:/Users/Pat/Docs/out.GMAP",
    "",
    fake=sync_fake,
)
add("export sync dest empty", "exportPack", "Stick A", "", "", fake=sync_fake)
add("export sync dest blank", "exportPack", "Stick A", "   ", "", fake=sync_fake)
add(
    "export sync dest only ext",
    "exportPack",
    "Stick A",
    "C:\\Users\\.gmap",
    "",
    fake=sync_fake,
)
add("export sync dest dir only", "exportPack", "Stick A", "C:\\", "", fake=sync_fake)
add(
    "export sync dest inside",
    "exportPack",
    "Stick A",
    "C:\\mods\\x.gmap",
    "",
    fake=sync_fake,
    inside=["C:\\mods\\x.gmap"],
)
add(
    "export sync dest inside after ext",
    "exportPack",
    "Stick A",
    "C:\\mods\\x.bin",
    "",
    fake=sync_fake,
    inside=["C:\\mods\\x.gmap"],
)
add(
    "export sync assemble raises",
    "exportPack",
    "Stick A",
    dest_url,
    "",
    fake={"assemble": {"$raise": "asm boom"}},
)
add(
    "export sync save raises",
    "exportPack",
    "Stick A",
    dest_url,
    "",
    fake={"assemble": {"built": 1}, "save_pack": {"$raise": "disk full"}},
)

# exportPackAsync
add(
    "async ok",
    "exportPackAsync",
    "Stick A",
    dest_url,
    json.dumps({"modes": ["A"], "guid": "{AAA}"}),
    fake={"plan_pack": {"built": 3}},
)
add(
    "async busy",
    "exportPackAsync",
    "Stick A",
    dest_url,
    "",
    state={"exporting": True},
    fake={"plan_pack": {"built": 3}},
)
add(
    "async refused",
    "exportPackAsync",
    "Stick A",
    dest_url,
    "",
    fake={"plan_pack": {"refused": "Choose a device."}},
)
add(
    "async bad dest",
    "exportPackAsync",
    "Stick A",
    "",
    "",
    fake={"plan_pack": {"built": 3}},
)
add(
    "async start fails",
    "exportPackAsync",
    "Stick A",
    dest_url,
    "",
    fake={"plan_pack": {"built": 3}, "start_export": {"$raise": "no thread"}},
)
add(
    "async plan raises",
    "exportPackAsync",
    "Stick A",
    dest_url,
    "",
    fake={"plan_pack": {"$raise": "plan boom"}},
)
add("pack done", "packDone", json.dumps({"ok": True}), state={"exporting": True})
add(
    "worker ok",
    "worker",
    "C:\\Users\\Pat\\Docs\\out.gmap",
    fake={"write_pack": {"ok": True, "bytes": 12}},
)
add(
    "worker raises",
    "worker",
    "C:\\Users\\Pat\\Docs\\out.gmap",
    fake={
        "write_pack": {"$raise": "disk"},
        "export_failure": "Export failed. out.gmap could not be written to C:\\Users\\Pat\\Docs: disk.",
    },
)
add(
    "worker raises failure raises",
    "worker",
    "C:\\Users\\Pat\\Docs\\out.gmap",
    fake={"write_pack": {"$raise": "disk"}, "export_failure": {"$raise": "again"}},
)

# importPack
imp = "C:\\Users\\Pat\\Pack One.gmap"
described = {
    "ok": True,
    "sections": [
        {
            "id": "module",
            "title": "Module",
            "items": [
                {"id": "in.names", "checked": True},
                {"id": "in.view", "checked": False},
                {"id": "in.calibration"},
            ],
        },
        {
            "id": "out:vjoy-1",
            "title": "vJoy 1",
            "target": "vJoy Device 2",
            "items": [{"id": "o1", "checked": True}],
        },
        {"id": "out:xbox", "title": "Xbox", "items": []},
        {"id": "out:none", "items": None},
        {"id": 5, "items": [{"id": 7}]},
        {"title": "no id", "items": [{"id": "z"}]},
    ],
}
imp_fake = {
    "describe_zip": described,
    "apply_zip": {"ok": True, "applied": 3},
    "import_as_new": {"ok": True, "new": 1},
    "direction_for": "source",
    "autosave": "",
}
add(
    "import default selection",
    "importPack",
    "file:///C:/Users/Pat/Pack%20One.gmap",
    "Stick A",
    "",
    files=[imp],
    fake=imp_fake,
)
add(
    "import default selection described str",
    "importPack",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={**imp_fake, "describe_zip": "The pack is damaged."},
)
add(
    "import default item without id",
    "importPack",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={
        **imp_fake,
        "describe_zip": {"sections": [{"id": "m", "items": [{"checked": True}]}]},
    },
)
for _i, _bad in enumerate(
    [
        {"sections": ["x"]},
        {"sections": [5]},
        {"sections": [None]},
        {"sections": [[1]]},
        {"sections": [1.5]},
        {"sections": [True]},
        {"sections": {"a": 1}},
        {"sections": "ab"},
        {"sections": 5},
        {"sections": [{"id": "m", "items": ["a"]}]},
        {"sections": [{"id": "m", "items": {"k": 1}}]},
        {"sections": [{"id": "m", "items": "ab"}]},
        {"sections": [{"id": "m", "items": 5}]},
        {"sections": [{"id": "m", "items": [None, {"id": "z"}]}]},
        {"sections": [{"id": "m", "items": [3]}]},
    ]
):
    add(
        f"import default bad shape {_i}",
        "importPack",
        imp,
        "Stick A",
        "",
        files=[imp],
        fake={**imp_fake, "describe_zip": _bad},
    )
add(
    "import default no sections",
    "importPack",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={**imp_fake, "describe_zip": {"ok": True}},
)
add(
    "import selection",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"items": ["a"], "outputs": {"x": "y"}, "targetGuid": " {AAA} "}),
    files=[imp],
    fake={**imp_fake, "match_device": {"name": "Stick A real", "guid": "{AAA}"}},
)
add(
    "import selection match no name",
    "importPack",
    imp,
    "  Stick   A",
    json.dumps({"targetGuid": "{AAA}"}),
    files=[imp],
    fake={**imp_fake, "match_device": {"name": "", "guid": ""}},
)
add(
    "import selection no match",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"targetGuid": "{AAA}"}),
    files=[imp],
    fake={**imp_fake, "match_device": None},
)
add(
    "import selection guid number",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"targetGuid": 12}),
    files=[imp],
    fake={**imp_fake, "match_device": None},
)
add(
    "import by name match",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"items": []}),
    files=[imp],
    fake={**imp_fake, "match_device": {"name": "Stick A", "guid": "{AAA}"}},
)
add(
    "import by name no guid",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"items": []}),
    files=[imp],
    fake={**imp_fake, "match_device": {"name": "Stick A", "guid": ""}},
)
add(
    "import output device no autosave",
    "importPack",
    imp,
    "vJoy Device 1",
    json.dumps({"items": []}),
    files=[imp],
    fake={**imp_fake, "direction_for": "target"},
)
add(
    "import empty target",
    "importPack",
    imp,
    "   ",
    json.dumps({"items": []}),
    files=[imp],
    fake=imp_fake,
)
add(
    "import autosave fails",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"items": []}),
    files=[imp],
    fake={**imp_fake, "autosave": "The autosave could not be written."},
)
add(
    "import new",
    "importPack",
    imp,
    "New Name",
    json.dumps({"target": "new", "items": ["a"]}),
    files=[imp],
    fake=imp_fake,
)
add(
    "import selection bad json",
    "importPack",
    imp,
    "Stick A",
    "{oops",
    files=[imp],
    fake=imp_fake,
)
add(
    "import selection list",
    "importPack",
    imp,
    "Stick A",
    "[1]",
    files=[imp],
    fake=imp_fake,
)
add(
    "import selection null",
    "importPack",
    imp,
    "Stick A",
    "null",
    files=[imp],
    fake=imp_fake,
)
add(
    "import missing file",
    "importPack",
    "file:///C:/nope.gmap",
    "Stick A",
    "",
    files=[],
    fake=imp_fake,
)
add(
    "import apply raises",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"items": []}),
    files=[imp],
    fake={**imp_fake, "apply_zip": {"$raise": "KeyError boom"}},
)
add(
    "import new raises",
    "importPack",
    imp,
    "Stick A",
    json.dumps({"target": "new"}),
    files=[imp],
    fake={**imp_fake, "import_as_new": {"$raise": "nope"}},
)
add(
    "import describe raises",
    "importPack",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={**imp_fake, "describe_zip": {"$raise": "zip bad"}},
)

# previewPackImport
add(
    "preview existing",
    "previewPackImport",
    imp,
    "Stick A",
    json.dumps({"items": ["a"], "targetGuid": "{AAA}"}),
    files=[imp],
    fake={"preview_import": {"ok": True, "replaces": []}},
)
add(
    "preview existing no selection",
    "previewPackImport",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={"preview_import": {"ok": True}},
)
add(
    "preview new",
    "previewPackImport",
    imp,
    "New",
    json.dumps({"target": "new"}),
    files=[imp],
    fake={"preview_new": {"ok": True}},
)
add(
    "preview bad selection",
    "previewPackImport",
    imp,
    "Stick A",
    "{x",
    files=[imp],
    fake={},
)
add(
    "preview missing file",
    "previewPackImport",
    "C:\\nope.gmap",
    "Stick A",
    "",
    files=[],
    fake={},
)
add(
    "preview bad selection and missing",
    "previewPackImport",
    "C:\\nope.gmap",
    "Stick A",
    "{x",
    files=[],
    fake={},
)
add(
    "preview list selection",
    "previewPackImport",
    imp,
    "Stick A",
    "[]",
    files=[imp],
    fake={"preview_import": {"ok": True}},
)
add(
    "preview raises",
    "previewPackImport",
    imp,
    "Stick A",
    "",
    files=[imp],
    fake={"preview_import": {"$raise": "pv"}},
)

# undo, keep, drop, can undo
add(
    "undo plain",
    "undoPackImport",
    fake={"undo_import": {"ok": True, "report": "Put back."}},
)
add(
    "undo ask",
    "undoPackImport",
    False,
    fake={"undo_import": {"ok": False, "ask": True, "changed": ["a.json"]}},
)
add("undo force", "undoPackImport", True, fake={"undo_import": {"ok": True}})
add(
    "undo raises", "undoPackImport", True, fake={"undo_import": {"$raise": "undo boom"}}
)
add("keep", "keepPackImport")
add("drop preview", "dropPackPreview")
add("can undo yes", "canUndoPackImport", fake={"can_undo_import": True})
add("can undo no", "canUndoPackImport")

# urls
add(
    "export folder url",
    "exportFolderUrl",
    fake={"export_dir": "C:\\Users\\Pat\\Pictures\\Gremlin Pics"},
)
add(
    "export folder url unc",
    "exportFolderUrl",
    fake={"export_dir": "\\\\nas\\share\\Gremlin \u00e9"},
)
add("export folder relative", "exportFolderUrl", fake={"export_dir": "pics"})
add(
    "default export url",
    "defaultExportUrl",
    "VKBsim  Gladiator EVO R",
    state={"device_guid": "{AAA}"},
    fake={"shown_name_of": "Gladiator (2)", "folder_name_for": "Gladiator (2)"},
)
add(
    "default export url empty",
    "defaultExportUrl",
    "",
    fake={"folder_name_for": "Device"},
)
add(
    "default export url accents",
    "defaultExportUrl",
    "M\u00f6bius #1",
    fake={
        "folder_name_for": "M\u00f6bius #1",
        "export_dir": "C:\\Users\\Stacie W\u00fc\\Pictures",
    },
)

results = [run_scenario(sc) for sc in SC]

# Path words: to_local_path, name, suffix, as_uri over a corpus.
corpus = [
    "",
    "   ",
    "C:\\a\\b.gmap",
    "C:/a//b/./c.gmap",
    "C:/a/b/",
    "file:///C:/a/b.gmap",
    "file:///C:/a%20b/c%C3%A9.gmap",
    "file:///C%3A/a/b.gmap",
    "file://server/share/a.gmap",
    "file:/C:/a.gmap",
    "file:C:/a.gmap",
    "file:///",
    "file:",
    "file:///home/x/y.gmap",
    "FILE:///C:/up.gmap",
    "file:///C:/a%23b.gmap",
    "file:///C:/a?x=1",
    "file:///C:/a#frag",
    "\\\\nas\\share\\x\\y.gmap",
    "\\\\nas\\share",
    "C:",
    "C:x",
    "\\x\\y",
    "x\\y",
    ".",
    "..\\a",
    "a.b.c",
    ".hidden",
    "name.",
    "C:\\dir.d\\file",
    "file://localhost/C:/a.gmap",
    "file:///C:/a%2Fb",
    "file:///C:/50%.gmap",
    "file:///C:/sp ace.gmap",
    "http://x/y",
    "  C:\\pad.gmap  ",
]
words = []
for text in corpus:
    p = to_local_path(text)
    entry = {
        "text": text,
        "path": str(p),
        "name": p.name,
        "suffix": p.suffix,
        "stem": p.stem,
    }
    try:
        entry["uri"] = p.as_uri()
    except ValueError as exc:
        entry["uri"] = {"$raise": str(exc)}
    try:
        entry["with_suffix"] = str(p.with_suffix(".gmap")) if p.name else None
    except ValueError:
        entry["with_suffix"] = None
    words.append(entry)

OUT.write_text(
    json.dumps({"scenarios": results, "path_words": words}, indent=1, ensure_ascii=True)
    + "\n",
    encoding="ascii",
)
print("scenarios", len(results), "path words", len(words))
