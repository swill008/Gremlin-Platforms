# ruff: noqa: ANN001, ANN002, ANN003, ANN201, ANN202, ANN205, E501, E731
"""Golden for device_map/photo_url.rs: runs the real gremlin/ui/hardware_profile.py
(`profilePhotoUrl`, `generatedPhotoUrl`, `_photo_url`, `_want_device_photo`, `adjustedPhotoUrl`)
over the real store's plane functions (`shown_photo_ref` and the rest) with two store questions
faked (`makes_device_photo`, `device_photo_current`), real pictures with fixed times and a real
`QImage` for the look.

    USERPROFILE=<temp dir> <venv python> -I gen_photo_url.py <repo root> photo_url_golden.json
"""

import json
import os
import shutil
import sys
import tempfile
import types
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from PySide6 import QtGui  # noqa: E402

app = QtGui.QGuiApplication(["x", "-platform", "offscreen"])
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.modules.store as real  # noqa: E402
from gremlin.ui import device_photo  # noqa: E402


# The Python HardwareProfile / DevicePhotoMaker moved to Rust (H23): their frozen copies.
def _frozen(name):
    import importlib.util

    spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

hp = _frozen("frozen_hardware_profile")

NS = types.SimpleNamespace
ROOT = Path(tempfile.mkdtemp(prefix="h23_pu_")).resolve()
MODULES = ROOT / "modules"
T = 1_700_000_000_000_000_000
CURRENT = {}
WANTS: list = []


def doc_of(path):
    try:
        data = json.loads(Path(path).read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


real.makes_device_photo = lambda doc, folder=None: (
    not (
        isinstance(doc, dict) and (doc.get("direction") == "dest" or doc.get("noPhoto"))
    )
)
real.device_photo_current = lambda folder, doc=None: CURRENT.get(
    Path(folder).name, False
)
hp.store = NS(
    folder=lambda: MODULES,
    device_dir=lambda name, guid="": MODULES / name,
    module_file_in=real.module_file_in,
    read_path=doc_of,
    find_picture=real.find_picture,
    picture_ref=real.picture_ref,
    PICTURES=real.PICTURES,
    DEVICE_PHOTO=real.DEVICE_PHOTO,
    DEVICE_IMAGE_KEY=real.DEVICE_IMAGE_KEY,
    shown_photo_ref=real.shown_photo_ref,
    visible_background=real.visible_background,
    makes_device_photo=real.makes_device_photo,
    device_photo_path=real.device_photo_path,
    device_photo_current=real.device_photo_current,
    device_image_ref=real.device_image_ref,
)
device_photo.want = lambda name, guid: WANTS.append([name, guid])


def put(rel, data):
    path = ROOT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode("utf-8"))
    os.utime(path, ns=(T, T))


def bg(src, **kw):
    return {"plane": "background", "shape": "image", "src": src, **kw}


DEVICES = {
    "Plain": ({"nodes": [bg("pictures/device-photo.png")]}, ["device-photo.png"], True),
    "Stale": (
        {"nodes": [bg("pictures/device-photo.png")]},
        ["device-photo.png"],
        False,
    ),
    "Img": (
        {"nodes": [bg("pictures/device-photo.png")], "deviceImage": "pictures/di.png"},
        ["device-photo.png", "di.png"],
        True,
    ),
    "ImgMissing": (
        {
            "nodes": [bg("pictures/device-photo.png")],
            "deviceImage": "pictures/nope.png",
        },
        ["device-photo.png"],
        True,
    ),
    "NoBg": ({"nodes": [{"shape": "rect"}]}, ["device-photo.png"], True),
    "NoBgNoFile": ({"nodes": []}, [], True),
    "BgNoPhoto": ({"nodes": [bg("pictures/a.png")]}, ["a.png"], False),
    "Out": ({"direction": "dest", "nodes": [bg("pictures/a.png")]}, ["a.png"], False),
    "OutLeft": (
        {"direction": "dest", "nodes": [bg("pictures/a.png")]},
        ["a.png", "device-photo.png"],
        False,
    ),
    "Hidden": ({"nodes": [bg("pictures/a.png", hidden=True)]}, ["a.png"], False),
    "NoPhotoKind": (
        {
            "noPhoto": True,
            "nodes": [bg("pictures/a.png")],
            "deviceImage": "pictures/di.png",
        },
        ["a.png", "di.png"],
        False,
    ),
    "Foreign": (
        {"nodes": [bg("file:///" + (ROOT / "other" / "x.png").as_posix())]},
        [],
        False,
    ),
    "NodesNotList": ({"nodes": "x"}, [], False),
    "TwoBg": (
        {"nodes": [{"shape": "rect"}, bg("pictures/a.png"), bg("pictures/b.png")]},
        ["a.png", "b.png"],
        False,
    ),
    "Weird Src": ({"nodes": [bg(7)]}, [], False),
}
put("other/x.png", "X")
for name, (doc, files, current) in DEVICES.items():
    put(f"modules/{name}/module.json", json.dumps(doc))
    for f in files:
        put(f"modules/{name}/pictures/{f}", f"PIC-{f}")
    CURRENT[name] = current
(MODULES / "NoDoc").mkdir()

obj = hp.HardwareProfile()


def clean(value):
    text = json.dumps(value, ensure_ascii=False)
    text = text.replace(ROOT.as_posix(), "<R>").replace(
        str(ROOT).replace("\\", "\\\\"), "<R>"
    )
    return json.loads(text.replace("\\\\", "/"))


photos = []
for name in [*DEVICES, "NoDoc", "Missing Dev"]:
    for with_image in (True, False):
        WANTS.clear()
        url = obj.profilePhotoUrl(name) if with_image else obj.generatedPhotoUrl(name)
        photos.append(
            {
                "name": name,
                "with_image": with_image,
                "url": clean(url),
                "wants": list(WANTS),
            }
        )
obj.setDeviceGuid("{G-9}")
WANTS.clear()
photos.append(
    {
        "name": "Stale",
        "with_image": True,
        "guid": "{G-9}",
        "url": clean(obj.profilePhotoUrl("Stale")),
        "wants": list(WANTS),
    }
)

# --- the look cache ---------------------------------------------------------------------
cache = MODULES / "cache" / "look"
cache.mkdir(parents=True)
for i in range(14):
    put(f"modules/cache/look/photo-decoy{i:02d}.png", "d")
    os.utime(
        cache / f"photo-decoy{i:02d}.png", ns=(T + (i % 5) * 1000, T + (i % 5) * 1000)
    )
src = ROOT / "src.png"
image = QtGui.QImage(6, 4, QtGui.QImage.Format.Format_ARGB32)
image.fill(QtGui.QColor(200, 100, 50))
image.save(str(src))
os.utime(src, ns=(T + 5, T + 5))
LOOKS = [
    {"bright": 0.5},
    {"contrast": -0.25, "grey": 0.3333},
    {"bright": 0, "contrast": 0, "grey": 0},
    {},
    None,
    {"bright": "0.1234", "grey": 2},
    {"bright": 0.5},
    {"bright": 0.0005},
    {"bright": -0.0004},
    {"grey": 0.0006},
    {"bright": 0.7, "contrast": 0.7, "grey": 0.7},
    {"bright": float("nan")},
    {"bright": 1.0},
]
looks = []
for look in LOOKS:
    before = sorted(p.name for p in cache.glob("photo-*.png"))
    before_mtimes = {p.name: p.stat().st_mtime_ns for p in cache.glob("photo-*.png")}
    arg = (
        {k: ("NaN" if v != v else v) for k, v in look.items()}
        if isinstance(look, dict)
        and any(v != v for v in look.values() if isinstance(v, float))
        else look
    )
    url = obj.adjustedPhotoUrl(src.as_uri(), look)
    entry = {
        "look": arg,
        "url_name": Path(url.split("?")[0]).name if url else "",
        "before": before,
        "before_mtimes": before_mtimes,
    }
    if url:
        stamp = str(Path(str(src)).stat().st_mtime_ns)
        entry["source"] = str(src)
        entry["stamp"] = stamp
        made = cache / entry["url_name"]
        entry["mtime"] = made.stat().st_mtime_ns
    entry["after"] = sorted(p.name for p in cache.glob("photo-*.png"))
    entry["mtimes"] = {p.name: p.stat().st_mtime_ns for p in cache.glob("photo-*.png")}
    looks.append(entry)

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(
        json.dumps(
            {
                "devices": {k: [clean(v[0]), v[1], v[2]] for k, v in DEVICES.items()},
                "photos": photos,
                "looks": looks,
                "T": T,
            },
            indent=1,
            ensure_ascii=False,
        )
        + chr(10)
    )
shutil.rmtree(ROOT, ignore_errors=True)
