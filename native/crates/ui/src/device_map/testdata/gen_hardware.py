# ruff: noqa: ANN001, ANN002, ANN201, ANN205, E501
"""Golden for device_map/hardware.rs: runs the real gremlin/ui/hardware_profile.py (module
helpers and HardwareProfile's slots) over a fake module store on a temporary folder and records
every step's result, the object's state and the files changed.

    USERPROFILE=<temp dir> <venv python> -I gen_hardware.py <repo root> hardware_golden.json
"""

import base64
import json
import shutil
import sys
import tempfile
import types
from pathlib import Path

root_dir = sys.argv[1]
sys.path.insert(0, root_dir)
from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication([])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.modules.store as real  # noqa: E402


# The Python HardwareProfile / DevicePhotoMaker moved to Rust (H23): their frozen copies.
def _frozen(name: str) -> types.ModuleType:
    import importlib.util

    spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

hp = _frozen("frozen_hardware_profile")

ROOT = Path(tempfile.mkdtemp(prefix="h23_hw_")).resolve()
MODULES = ROOT / "modules"
NOW = "2026-01-02T03:04:05"


def doc_of(path):
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def dev_dir(name, guid=""):
    return MODULES / real.folder_name_for(name)


def staged(name, guid="", owner=""):
    return ROOT / "edit" / (owner or "map") / real.folder_name_for(name) / "added"


def stage_copied(name, guid, src_dir, refs, owner=""):
    added = staged(name, guid, owner)
    added.mkdir(parents=True, exist_ok=True)
    moved = {}
    for ref in sorted(refs or ()):
        src = real.find_picture(Path(src_dir), ref)
        if src is None:
            continue
        dest = added / src.name
        dest.write_bytes(src.read_bytes())
        moved[ref] = real.picture_ref(src.name)
    return moved


STAGED_LOG = []


def stage_picture(name, guid, src, as_name, owner=""):
    added = staged(name, guid, owner)
    added.mkdir(parents=True, exist_ok=True)
    data = src if isinstance(src, bytes) else Path(src).read_bytes()
    clean_name = real.safe_picture_name(as_name)
    STAGED_LOG.append([name, clean_name, owner])
    (added / clean_name).write_bytes(data)
    return real.picture_ref(clean_name)


def put_picture_at(dest, src):
    dest = Path(dest)
    data = src if isinstance(src, bytes) else Path(src).read_bytes()
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)


fake = types.SimpleNamespace(
    PICTURES=real.PICTURES,
    STATE_FILE=real.STATE_FILE,
    RESERVED=real.RESERVED,
    PICTURE_EXT=real.PICTURE_EXT,
    DEVICE_IMAGE_KEY=real.DEVICE_IMAGE_KEY,
    safe_picture_name=real.safe_picture_name,
    picture_ref=real.picture_ref,
    find_picture=real.find_picture,
    named_refs=real._layer_refs,
    folder=lambda: MODULES,
    device_dir=dev_dir,
    module_file_in=lambda p: Path(p) / "module.json",
    module_file=lambda n, g="": dev_dir(n, g) / "module.json",
    templates_dir=lambda: MODULES / "templates",
    template_dir=lambda n: MODULES / "templates" / real.folder_name_for(n),
    recovery_path=lambda n, g="": dev_dir(n, g) / "recovery.json",
    ensure_device_dir=lambda n, g="": dev_dir(n, g).mkdir(parents=True, exist_ok=True),
    module_files=lambda: sorted(
        p / "module.json"
        for p in MODULES.iterdir()
        if p.is_dir()
        and (p / "module.json").is_file()
        and p.name.lower() not in real.RESERVED
    ),
    read_path=doc_of,
    staged_dir=staged,
    stage_copied=stage_copied,
    put_picture_at=put_picture_at,
    damage_of=lambda p: "",
    device_image_name=real.device_image_name,
    stage_picture=lambda n, g, src, as_name, owner="": stage_picture(
        n, g, src, as_name, owner
    ),
    edit_temp_dir=lambda n, g="", o="": (
        ROOT / "edit" / (o or "map") / real.folder_name_for(n)
    ),
)


def read_text(path):
    try:
        return Path(path).read_bytes().decode("utf-8")
    except (OSError, UnicodeDecodeError):
        return None


def update_path(path, change, who, report=True):
    path = Path(path)
    if "Locked" in str(path):
        raise OSError("disk locked")
    doc = doc_of(path) if path.is_file() else {}
    if change(doc) is False:
        return False
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(json.dumps(doc, indent=2).encode("utf-8"))
    return True


def commit_edit(name, guid, change, owner, who):
    path = dev_dir(name, guid) / "module.json"
    temp = fake.edit_temp_dir(name, guid, owner)
    try:
        update_path(path, change, who)
    except OSError as exc:
        return str(exc)
    added = temp / "added"
    if added.is_dir():
        for f in sorted(added.iterdir()):
            put_picture_at(dev_dir(name, guid) / "pictures" / f.name, f)
    shutil.rmtree(temp, ignore_errors=True)
    return ""


def begin_edit(name, guid="", owner=""):
    temp = fake.edit_temp_dir(name, guid, owner)
    temp.mkdir(parents=True, exist_ok=True)
    (temp / "state.json").write_bytes(b"{}")
    return temp


def cancel_edit(name, guid="", owner=""):
    shutil.rmtree(fake.edit_temp_dir(name, guid, owner), ignore_errors=True)


def fake_picture_size(folder, ref):
    found = real.find_picture(Path(folder), str(ref))
    return (0, 0) if found is None else (len(found.read_bytes()), 10)


fake.read_text = read_text
fake.update_path = update_path
fake.commit_edit = commit_edit
fake.begin_edit = begin_edit
fake.cancel_edit = cancel_edit
fake.recover_edit = lambda n, g="", o="": ""
fake.remove_unused_pictures = lambda n, g="": LOG.append(["remove_unused", n])
fake.picture_size = fake_picture_size
fake.damage_of = lambda p: "bad file" if "Damaged" in str(p) else ""
fake.device_image_ref = real.device_image_ref

hp.store = fake


class FakeDatetime:
    @staticmethod
    def now():
        return types.SimpleNamespace(isoformat=lambda timespec="seconds": NOW)


hp.datetime = FakeDatetime
LOG = []


class FakeLog:
    @staticmethod
    def warning(message):
        LOG.append(["warning", str(message)])


def fake_trace(*args):
    LOG.append(["trace", *[str(x) for x in args]])


hp.syslog = FakeLog
import gremlin.modules.module_file as _mf  # noqa: E402

hp.module_file = types.SimpleNamespace(
    write_bytes=_mf.write_bytes,
    ModuleFileDamaged=lambda p, r: (str(p), r),
    report_refused=lambda e: LOG.append(["refused", e[0], e[1]]),
)
hp.trace = fake_trace
SIGNALS = []


def put(rel, data):
    path = ROOT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode("utf-8"))


def tree():
    out = {}
    for p in sorted(ROOT.rglob("*")):
        rel = p.relative_to(ROOT).as_posix()
        if p.is_dir():
            out[rel + "/"] = None
        else:
            raw = p.read_bytes()
            try:
                out[rel] = raw.decode("utf-8")
            except UnicodeDecodeError:
                out[rel] = "b64:" + base64.b64encode(raw).decode()
    return out


def clean(value):
    """Result as JSON with the root replaced."""
    text = json.dumps(value, ensure_ascii=False, default=str)
    text = text.replace(ROOT.as_posix(), "<R>").replace(
        str(ROOT).replace("\\", "\\\\"), "<R>"
    )
    return json.loads(text.replace("\\\\", "/"))


NODES_IMG = [
    {"id": 1, "shape": "image", "src": "pictures/a.png", "srcUrl": "x", "lookUrl": "y"},
    {"id": 2, "kind": "image", "src": " pictures/missing.png "},
    {
        "id": 3,
        "kind": "rect",
        "children": [{"shape": "image", "src": "pictures/a.png"}],
    },
]

# The world the steps start in: file path -> text.
WORLD = {
    "modules/dev_a/module.json": json.dumps(
        {"device": "Dev A", "nodes": NODES_IMG[:1]}
    ),
    "modules/dev_a/pictures/a.png": "PNG-A",
    "modules/Map One/module.json": json.dumps(
        {
            "device": "Map One",
            "claim": {"buttons": [1]},
            "deviceImage": "pictures/di.png",
            "nodes": [{"id": 1}],
            "names": {"btn:1": "Fire"},
            "ui": {"zoom": 2},
        }
    ),
    "modules/Map One/pictures/a.png": "PNG-A",
    "modules/Map One/pictures/di.png": "DEVICE-IMAGE",
    "modules/Damaged Dev/module.json": "{bad",
    "modules/Locked Dev/module.json": "{}",
    "src/Cool Pic!.JPEG": "JPEG-DATA",
    "src/noext": "RAW",
    "src/shot.gif": "GIF",
    "src/a b.png": "PNG-B",
    "modules/dev_b/module.json": json.dumps({"device": "Dev B", "nodes": [{"id": 5}]}),
    "modules/dev_c/module.json": json.dumps({"nodes": []}),
    "modules/dev_d/module.json": "{not json",
    "modules/dev_e/module.json": json.dumps({"device": "Zed", "nodes": [{"id": 1}]}),
    "modules/dev_f/module.json": json.dumps({"device": "alpha", "nodes": [{"id": 1}]}),
    "modules/cache/module.json": json.dumps({"nodes": [{"id": 9}]}),
    "modules/templates/old/template.json": json.dumps(
        {
            "kind": "device-map-template",
            "name": "Old One",
            "savedAt": "2025-05-05T00:00:00",
            "nodes": [{"id": 1, "shape": "image", "src": "pictures/t.png"}],
        }
    ),
    "modules/templates/old/pictures/t.png": "PNG-T",
    "modules/templates/bad/template.json": "[1,2]",
    "modules/templates/empty/template.json": json.dumps({"nodes": []}),
    "modules/templates/nonodes/template.json": json.dumps({"name": "x"}),
    "modules/templates/zeta/template.json": json.dumps(
        {"nodes": [{"id": 1}], "name": "zeta"}
    ),
    "modules/templates/loose.txt": "not a folder",
}
for rel, text in WORLD.items():
    put(rel, text)

obj = hp.HardwareProfile()
obj.pathChanged.connect(lambda: SIGNALS.append("pathChanged"))
obj.documentChanged.connect(lambda: SIGNALS.append("documentChanged"))
obj.recentColoursChanged.connect(lambda: SIGNALS.append("recentColoursChanged"))
from gremlin.config import Configuration  # noqa: E402
from gremlin.types import PropertyType  # noqa: E402
from gremlin.ui import device_map_options as dmo  # noqa: E402

CFG = Configuration()
CFG.register(
    "global", "internal", "device-map-recent-colours", PropertyType.List, [], "x", {}
)
dmo.register()
STATE = ("_device_name", "_device_guid", "_owner", "_template_error")

SAVE_NODES = json.dumps(
    {
        "nodes": [
            {
                "id": 1,
                "shape": "image",
                "src": "pictures/a.png",
                "srcUrl": "u",
                "lookUrl": "l",
            },
            {
                "id": 2,
                "kind": "image",
                "src": "file:///<R>/src/a%20b.png",
                "srcUrl": "u2",
            },
            {"id": 3, "kind": "image", "src": "pictures/gone.png"},
            {"id": 4, "kind": "image", "src": "C:/other/x.png?v=2"},
            {"id": 5, "shape": "image", "src": "  "},
            {
                "id": 6,
                "kind": "group",
                "children": [
                    {"shape": "image", "src": "<R>/src/shot.gif"},
                    {"kind": "image", "src": 7},
                ],
            },
            {"id": 7, "kind": "image", "src": "<R>/src/a b.png"},
        ],
        "deviceImage": "pictures/hack.png",
        "keep": "me",
    }
)

STEPS = [
    # module-level helpers
    ("is_hex_colour", ["#aBc123"]),
    ("is_hex_colour", ["#abc"]),
    ("is_hex_colour", [None]),
    ("is_hex_colour", ["#ggg123"]),
    ("is_hex_colour", [5]),
    ("is_hex_colour", ["#12345é"]),
    ("is_hex_colour", [""]),
    ("look_values", [{"bright": 2, "contrast": -3, "grey": -1}]),
    ("look_values", [{"bright": "x", "contrast": None, "grey": 0.5}]),
    ("look_values", [{"bright": float("nan"), "contrast": "0.25", "grey": "2"}]),
    ("look_values", [{"bright": True}]),
    ("look_values", [None]),
    ("look_values", [[1]]),
    ("look_values", [{"bright": [1], "contrast": {}, "grey": 1e999}]),
    ("setup_of", ['{"a": 1}']),
    ("setup_of", ["[1]"]),
    ("setup_of", ["junk"]),
    ("setup_of", [""]),
    ("setup_of", [None]),
    ("missing_template", ["Rename failed.", "tpl/x", "x"]),
    ("missing_template", ["Export failed.", None, "a/b"]),
    ("is_picture", [{"shape": "image", "src": "a"}]),
    ("is_picture", [{"kind": "image", "src": ""}]),
    ("is_picture", [{"kind": "rect", "src": "a"}]),
    ("pack_options", [""]),
    ("pack_options", ["junk"]),
    ("pack_options", ["[1]"]),
    (
        "pack_options",
        [
            json.dumps(
                {"modes": ["A", 2], "author": "me", "note": None, "guid": " {X} "}
            )
        ],
    ),
    ("pack_options", [json.dumps({"modes": "A", "guid": 5})]),
    ("layout_dir", ["dev_a"]),
    ("layout_dir", ["dev_zz"]),
    ("layout_dir", ["../x"]),
    ("layout_dir", ["a:b"]),
    ("layout_dir", [""]),
    ("layout_dir", [".."]),
    ("layout_dir", ["Cache"]),
    ("layout_dir", ["templates"]),
    ("layout_dir", ["a\\b"]),
    ("local_image_raw", ["file:///C:/x/y.png?t=1#a"]),
    ("local_image_raw", ["  "]),
    ("local_image_raw", ["x.png"]),
    ("local_image_raw", ["<R>/src/a b.png"]),
    ("local_image_raw", ["<R>/src/a b.png?x=1#f"]),
    ("local_image_raw", ["file:///<R>/src/a%20b.png"]),
    ("local_image_raw", ["<R>/src"]),
    ("copyOverlay", ["file:///<R>/src/Cool%20Pic!.JPEG", "Dev A"]),
    ("copyOverlay", ["<R>/src/noext", "Dev A"]),
    ("copyOverlay", ["<R>/src/shot.gif", "Dev B"]),
    ("copyOverlay", ["<R>/src/none.png", "Dev B"]),
    ("copyOverlay", ["file:///<R>/src/a%20b.png", ""]),
    ("copyImage", ["<R>/src/Cool Pic!.JPEG", "Dev A"]),
    ("copyImage", ["<R>/src/noext", "Dev A"]),
    ("copyImage", ["<R>/src/shot.gif?z=1", "Dev A"]),
    ("copyImage", ["<R>/src/none.png", "Dev A"]),
    ("keepImage", ["Dev A", "<R>/src/a b.png"]),
    ("keepImage", ["Dev A", "<R>/src/none.png"]),
    ("keepPhoto", ["Dev B", "<R>/src/a b.png"]),
    ("choosePictureFor", ["pictures/old.png", "<R>/src/a b.png"]),
    ("choosePictureFor", ["x", "<R>/src/shot.gif"]),
    ("choosePictureFor", ["x", "<R>/src/noext"]),
    ("choosePictureFor", ["x", "<R>/src/nope.png"]),
    (
        "export_failure",
        [
            "<R>/nofolder/x.png",
            "Export failed.",
            "",
            "the picture could not be written there",
        ],
    ),
    ("export_failure", ["<R>/modules", "Export failed.", "", "fb"]),
    ("export_failure", ["<R>/src/shot.gif", "Export failed.", "", "fb"]),
    ("export_failure", ["<R>/src/new.png", "Rename failed.", "", "fb2"]),
    ("export_failure", ["<R>/src/new.png", "Rename failed.", "because", "fb2"]),
    ("export_failure", ["", "Export failed.", "", "fb"]),
    # picture references (store rules)
    ("safe_picture_name", ["a b.png", "image.jpg"]),
    ("picture_ref", ["a b.png"]),
    ("normal_ref", ["a b.png"]),
    ("safe_picture_name", ["..hidden..", "image.jpg"]),
    ("picture_ref", ["..hidden.."]),
    ("normal_ref", ["..hidden.."]),
    ("safe_picture_name", ["x/y/z.JPG", "image.jpg"]),
    ("picture_ref", ["x/y/z.JPG"]),
    ("normal_ref", ["x/y/z.JPG"]),
    ("safe_picture_name", ["C:\\dir\\p.gif", "image.jpg"]),
    ("picture_ref", ["C:\\dir\\p.gif"]),
    ("normal_ref", ["C:\\dir\\p.gif"]),
    ("safe_picture_name", ["", "image.jpg"]),
    ("picture_ref", [""]),
    ("normal_ref", [""]),
    ("safe_picture_name", ["...", "image.jpg"]),
    ("picture_ref", ["..."]),
    ("normal_ref", ["..."]),
    ("safe_picture_name", ["éè.png", "image.jpg"]),
    ("picture_ref", ["éè.png"]),
    ("normal_ref", ["éè.png"]),
    ("safe_picture_name", ["á.png", "image.jpg"]),
    ("picture_ref", ["á.png"]),
    ("normal_ref", ["á.png"]),
    ("safe_picture_name", ["na me!.bmp", "image.jpg"]),
    ("picture_ref", ["na me!.bmp"]),
    ("normal_ref", ["na me!.bmp"]),
    ("safe_picture_name", ["photo", "image.jpg"]),
    ("picture_ref", ["photo"]),
    ("normal_ref", ["photo"]),
    ("safe_picture_name", [".png", "image.jpg"]),
    ("picture_ref", [".png"]),
    ("normal_ref", [".png"]),
    ("safe_picture_name", ["a.PNG", "image.jpg"]),
    ("picture_ref", ["a.PNG"]),
    ("normal_ref", ["a.PNG"]),
    ("safe_picture_name", ["dir/", "image.jpg"]),
    ("picture_ref", ["dir/"]),
    ("normal_ref", ["dir/"]),
    ("safe_picture_name", [".", "image.jpg"]),
    ("picture_ref", ["."]),
    ("normal_ref", ["."]),
    ("safe_picture_name", ["..", "image.jpg"]),
    ("picture_ref", [".."]),
    ("normal_ref", [".."]),
    ("safe_picture_name", ["x:", "image.jpg"]),
    ("picture_ref", ["x:"]),
    ("normal_ref", ["x:"]),
    ("safe_picture_name", ["①.png", "image.jpg"]),
    ("picture_ref", ["①.png"]),
    ("normal_ref", ["①.png"]),
    ("normal_ref", ["file:///C:/a/b.png"]),
    ("picture_ref", ["//srv/share"]),
    ("picture_ref", ["//srv/share/"]),
    ("picture_ref", ["//srv/share/q.png"]),
    ("picture_ref", ["//srv"]),
    ("picture_ref", ["///a/b.png"]),
    ("picture_ref", ["//srv/share/d/e.png"]),
    ("picture_ref", ["//"]),
    ("safe_picture_name", ["//srv/share", "fb.png"]),
    ("safe_picture_name", ["//srv", "fb.png"]),
    ("normal_ref", ["FILE:x"]),
    ("normal_ref", ["C:\\a\\b.png"]),
    ("normal_ref", ["C:rel.png"]),
    ("normal_ref", ["a\\b\\c.png"]),
    ("normal_ref", ["  pictures/q.png  "]),
    ("normal_ref", ["old/dir/q.png"]),
    ("normal_ref", ["/rooted/q.png"]),
    ("normal_ref", ["//srv/share/q.png"]),
    ("safe_picture_name", ["noext", "picture.png"]),
    ("safe_picture_name", ["a.gif", "b.png"]),
    ("find_picture_rel", ["modules/dev_a", "pictures/a.png", None]),
    ("find_picture_rel", ["modules/dev_a", "a.png", None]),
    ("find_picture_rel", ["modules/dev_a", "other/a.png", None]),
    ("find_picture_rel", ["modules/dev_a", "pictures/zz.png", None]),
    ("find_picture_rel", ["modules/dev_b", "pictures/a.png", None]),
    ("find_picture_rel", ["modules/dev_b", "pictures/a.png", "modules/dev_a/pictures"]),
    ("find_picture_rel", ["modules/dev_b", "<R>/src/shot.gif", None]),
    ("find_picture_rel", ["modules/dev_b", "file:///<R>/src/a%20b.png", None]),
    ("find_picture_rel", ["modules/dev_b", "", None]),
    ("find_picture_rel", ["modules/dev_b", "file:", None]),
    ("load", ["Map One"]),
    ("load", ["Nope Dev"]),
    ("load", ["Damaged Dev"]),
    ("load", ["Map One"]),
    ("imageUrl", ["pictures/a.png"]),
    ("imageUrl", ["pictures/nope.png"]),
    ("imageUrl", [" file:///x/y.png "]),
    ("imageUrl", ["qrc:/a.png"]),
    ("imageUrl", [""]),
    ("imageUrl", ["other.png"]),
    ("hasDeviceImage", ["Map One"]),
    ("hasDeviceImage", ["Nope Dev"]),
    ("load", ["Map One"]),
    ("imageAspect", ["pictures/a.png"]),
    ("imageAspect", ["pictures/none.png"]),
    ("pictureSize", ["<R>/modules/Map One/pictures/a.png"]),
    ("pictureSize", ["file:///<R>/modules/Map One/pictures/di.png"]),
    ("pictureSize", [""]),
    ("pictureSize", ["<R>/nope.png"]),
    ("save", ["Map One", "junk"]),
    ("save", ["Map One", "[1]"]),
    ("save", ["Map One", ""]),
    ("save", ["Damaged Dev", json.dumps({"nodes": []})]),
    ("save", ["Locked Dev", json.dumps({"nodes": []})]),
    ("save", ["Map One", SAVE_NODES]),
    ("save", ["Map One", json.dumps({"nodes": [{"id": 9}], "direction": "src"})]),
    ("save", ["vJoy Device 1", json.dumps({"nodes": []})]),
    (
        "save",
        [
            "New Dev",
            json.dumps({"nodes": [{"kind": "image", "src": "<R>/src/a b.png"}]}),
        ],
    ),
    ("beginEditFor", ["Map One", ""]),
    ("editActiveFor", ["Map One", ""]),
    ("editActiveFor", ["Map One", "setup"]),
    ("save", ["Map One", SAVE_NODES]),
    ("editActiveFor", ["Map One", ""]),
    ("beginEditFor", ["Map One", "setup"]),
    ("editActiveFor", ["Map One", "setup"]),
    ("commitEditFor", ["Map One", "setup"]),
    ("editActiveFor", ["Map One", "setup"]),
    ("beginEditFor", ["Nope Dev9", "setup"]),
    ("commitEditFor", ["Nope Dev9", "setup"]),
    ("editActiveFor", ["Nope Dev9", "setup"]),
    ("beginEditFor", ["Map One", ""]),
    ("cancelEditFor", ["Map One", ""]),
    ("cancelEditFor", ["Map One", ""]),
    ("beginEditFor", ["Map One", "setup"]),
    ("cancelEditFor", ["Map One", "setup"]),
    ("recoverEditFor", ["Map One", ""]),
    ("commitEditFor", ["Map One", ""]),
    ("saveUi", ["Map One", json.dumps({"ui": {"zoom": 5}})]),
    ("saveUi", ["Map One", json.dumps({"other": 1})]),
    ("saveUi", ["Nope Dev", json.dumps({"ui": {}})]),
    ("saveUi", ["Map One", "junk"]),
    ("saveUi", ["Map One", "[1]"]),
    ("saveUi", ["Locked Dev", json.dumps({"ui": {"a": 1}})]),
    ("recentColours", []),
    ("noteColour", ["#abc123"]),
    ("noteColour", ["bad"]),
    ("noteColour", [" #def456 "]),
    ("noteColour", ["#ABC123"]),
    ("recentColours", []),
    ("set_recent_count", [3]),
    ("noteColour", ["#111111"]),
    ("noteColour", ["#222222"]),
    ("noteColour", ["#333333"]),
    ("recentColours", []),
    ("set_recent_count", [30]),
    ("recentColours", []),
    ("notePictureFolder", ["file:///<R>/src/a%20b.png"]),
    ("picture_folder_value", []),
    ("notePictureFolder", ["file:///<R>/nope_dir/x.png"]),
    ("picture_folder_value", []),
    ("setDeviceGuid", ["{G-1}"]),
    ("setDeviceGuid", [None]),
    (
        "hasPictureFiles_paths",
        [["<R>/src/a b.png", "<R>/src/shot.gif", "<R>/src/Cool Pic!.JPEG", "<R>/src"]],
    ),
    # slots
    ("savedLayouts", ["Dev A"]),
    ("savedLayouts", [""]),
    ("savedLayouts", ["nobody"]),
    ("layoutNodes", ["dev_b"]),
    ("layoutNodes", ["dev_a", "Dev B"]),
    ("layoutNodes", ["dev_a", ""]),
    ("layoutNodes", ["dev_c"]),
    ("layoutNodes", ["dev_d"]),
    ("layoutNodes", ["cache"]),
    ("layoutNodes", ["../x"]),
    ("layoutNodes", ["nope"]),
    ("layoutNodes", ["dev_e", "  "]),
    ("templates", []),
    ("templateExists", ["Old One"]),
    ("templateExists", ["old"]),
    ("templateExists", [""]),
    ("templateExists", ["   "]),
    ("templateExists", ["nope"]),
    ("templateNodes", ["old"]),
    ("templateNodes", ["old", "Dev B"]),
    ("templateNodes", ["bad"]),
    ("templateNodes", ["nope"]),
    ("templateNodes", ["empty"]),
    ("templateNodes", [""]),
    ("saveTemplate", ["T1", json.dumps(NODES_IMG), "Dev A"]),
    ("saveTemplate", ["T1", "junk", "Dev A"]),
    ("saveTemplate", ["T1", "[]", "Dev A"]),
    ("saveTemplate", ["T1", "{}", "Dev A"]),
    ("saveTemplate", ["", "[1]", "Dev A"]),
    ("saveTemplate", ["  T2  ", json.dumps([{"id": 1, "label": "\u00e9"}]), "Dev B"]),
    ("saveTemplate", ["T1", json.dumps([{"id": 7}]), "Dev A"]),
    ("templates", []),
    ("templateNodes", ["T1"]),
    ("templateNodes", ["T2", "Dev A"]),
    ("renameTemplate", ["T1", "T3"]),
    ("templateError", []),
    ("renameTemplate", ["T3", "t3"]),
    ("renameTemplate", ["T3", "T2"]),
    ("templateError", []),
    ("renameTemplate", ["nope", "x"]),
    ("templateError", []),
    ("renameTemplate", ["T3", ""]),
    ("templateError", []),
    ("renameTemplate", ["T3", "Old One"]),
    ("renameTemplate", ["T3", "T4"]),
    ("templates", []),
    ("deleteTemplate", ["nope"]),
    ("deleteTemplate", ["T4"]),
    ("deleteTemplate", [""]),
    ("templates", []),
    ("saveRecovery", ["Dev A", "junk"]),
    ("saveRecovery", ["Dev A", "[1]"]),
    ("saveRecovery", ["Dev A", '{"nodes": 5}']),
    ("saveRecovery", ["Dev A", json.dumps({"nodes": [{"id": 1}], "extra": "\u00e9"})]),
    ("loadRecovery", ["Dev A"]),
    ("loadRecovery", ["Dev B"]),
    ("clearRecovery", ["Dev A"]),
    ("loadRecovery", ["Dev A"]),
    ("clearRecovery", ["Dev A"]),
]

NAN = float("nan")


def fix_arg(a):
    if isinstance(a, float) and a != a:
        return "NaN"
    if isinstance(a, float) and a in (float("inf"), float("-inf")):
        return "Infinity" if a > 0 else "-Infinity"
    if isinstance(a, dict):
        return {k: fix_arg(v) for k, v in a.items()}
    if isinstance(a, list):
        return [fix_arg(v) for v in a]
    return a


def unfix(a):
    if isinstance(a, str) and "<R>" in a:
        return a.replace("<R>", ROOT.as_posix())
    if a == "NaN":
        return NAN
    if a == "Infinity":
        return float("inf")
    if a == "-Infinity":
        return float("-inf")
    if isinstance(a, dict):
        return {k: unfix(v) for k, v in a.items()}
    if isinstance(a, list):
        return [unfix(v) for v in a]
    return a


def call(op, a):
    if op == "recentColours":
        return list(obj.recentColours)
    if op == "set_recent_count":
        dmo.set_value("recent-colours", a[0])
        return None
    if op == "picture_folder_value":
        return CFG.value("global", "internal", "device-map-picture-folder")
    if op == "safe_picture_name":
        return real.safe_picture_name(*a)
    if op == "picture_ref":
        return real.picture_ref(*a)
    if op == "normal_ref":
        return real.normal_ref(*a)
    if op == "find_picture_rel":
        base = a[0] if a[0].startswith(str(ROOT)) else ROOT / a[0]
        staged_dir = (ROOT / a[2]) if a[2] else None
        found = real.find_picture(Path(base), a[1], staged_dir)
        return None if found is None else str(found)
    if op == "export_failure":
        from gremlin.write_failure import export_failure

        return export_failure(Path(a[0]), a[1], a[2], a[3])
    if op == "is_hex_colour":
        return hp._is_hex_colour(*a)
    if op == "look_values":
        return list(hp._look_values(*a))
    if op == "setup_of":
        return hp._setup(*a)
    if op == "missing_template":
        lead, path, name = a
        return hp._missing_template(
            lead, Path(path) if path is not None else None, name
        )
    if op == "is_picture":
        return hp._is_picture(*a)
    if op == "pack_options":
        modes, notes, guid = hp.HardwareProfile._pack_options(*a)
        return [modes, notes, guid]
    if op == "layout_dir":
        found = hp.HardwareProfile._layout_dir(*a)
        return None if found is None else found.name
    if op == "hasPictureFiles_paths":
        return [
            str(p)
            for p in hp._image_files([QtCore.QUrl.fromLocalFile(x) for x in a[0]])
        ]
    if op == "local_image_raw":
        found = obj._local_image(*a)
        return None if found is None else str(found)
    return getattr(obj, op)(*a)


steps = []
prev = tree()
for op, a in STEPS:
    rec = {"op": op, "args": fix_arg(a)}
    try:
        rec["result"] = clean(call(op, unfix(a)))
    except Exception as exc:  # noqa: BLE001
        rec["raised"] = [type(exc).__name__, str(exc)]
    rec["state"] = clean({k: getattr(obj, k) for k in STATE})
    rec["staged"] = [list(x) for x in STAGED_LOG]
    STAGED_LOG.clear()
    rec["log"] = clean(list(LOG))
    LOG.clear()
    rec["signals"] = list(SIGNALS)
    SIGNALS.clear()
    now = tree()
    rec["files"] = {k: v for k, v in now.items() if prev.get(k, "<none>") != v}
    rec["gone"] = sorted(k for k in prev if k not in now)
    prev = now
    steps.append(rec)

out = {"world": WORLD, "now": NOW, "steps": steps}
with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(json.dumps(out, indent=1, ensure_ascii=False) + chr(10))
shutil.rmtree(ROOT, ignore_errors=True)
