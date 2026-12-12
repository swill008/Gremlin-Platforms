# ruff: noqa: ANN001, ANN002, ANN201, ANN205, E501
"""Golden for device_map/photo.rs: runs the real gremlin/ui/device_photo.py (DevicePhotoMaker and
matte) over a fake module store, fake timers and a fixed token counter, and records every
step's effects (render requests, timer starts and stops), log lines and the files left.

    USERPROFILE=<temp dir> <venv python> -I gen_photo.py <repo root> photo_golden.json
"""

import json
import shutil
import sys
import tempfile
import types
from pathlib import Path

sys.path.insert(0, sys.argv[1])
from PySide6 import QtCore, QtGui  # noqa: E402

app = QtGui.QGuiApplication([])
# The Python HardwareProfile / DevicePhotoMaker moved to Rust (H23): their frozen copies.
def _frozen(name: str) -> types.ModuleType:
    import importlib.util

    spec = importlib.util.spec_from_file_location(name, Path(__file__).resolve().parent / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module

dp = _frozen("frozen_device_photo")

ROOT = Path(tempfile.mkdtemp(prefix="h23_ph_")).resolve()
MODULES = ROOT / "modules"
LOG: list = []
PHOTO = "pictures/device-photo.png"


def doc_of(folder):
    try:
        data = json.loads((Path(folder) / "module.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


def photo_path(folder):
    return Path(folder) / "pictures" / "device-photo.png"


def device_photo_key(folder):
    try:
        text = photo_path(folder).read_bytes().decode("utf-8")
    except OSError:
        return ""
    return text[4:] if text.startswith("KEY:") else ""


def remove_device_photo(folder):
    if Path(folder).name == "Stuck":
        raise OSError("stuck")
    photo_path(folder).unlink(missing_ok=True)


def write_device_photo(folder, data):
    if Path(folder).name == "NoWrite":
        raise OSError("no write")
    photo_path(folder).parent.mkdir(parents=True, exist_ok=True)
    photo_path(folder).write_bytes(data)


def device_dir(name, guid=""):
    if name == "Boom":
        raise RuntimeError("no such device")
    return MODULES / name


fake = types.SimpleNamespace(
    PICTURES="pictures",
    DEVICE_PHOTO_SIDE=1024,
    DEVICE_PHOTO_KEY="GremlinBackgroundKey",
    folder=lambda: MODULES,
    device_dir=device_dir,
    device_dirs=lambda: {p.name: p for p in sorted(MODULES.iterdir()) if p.is_dir()},
    module_file_in=lambda p: Path(p) / "module.json",
    read_path=lambda p: doc_of(Path(p).parent),
    background_key=lambda doc, path: str(doc.get("bg") or ""),
    device_photo_key=device_photo_key,
    device_photo_path=photo_path,
    remove_device_photo=remove_device_photo,
    notify_module_files=lambda: LOG.append(["notify"]),
    write_device_photo=write_device_photo,
)
dp.store = fake


class FakeLogger:
    @staticmethod
    def warning(text):
        LOG.append(["warning", str(text)])

    @staticmethod
    def exception(text):
        LOG.append(["exception", str(text)])


dp.syslog = FakeLogger
COUNT = [0]


def fake_uuid4():
    COUNT[0] += 1
    return types.SimpleNamespace(hex=f"tok{COUNT[0]:03d}")


dp.uuid = types.SimpleNamespace(uuid4=fake_uuid4)
TIMERS = []


class FakeSignal:
    def connect(self, fn):
        pass


class FakeTimer:
    def __init__(self, parent=None) -> None:
        self.name = "start" if not TIMERS else "job"
        TIMERS.append(self)
        self.timeout = FakeSignal()

    def setSingleShot(self, flag):
        pass

    def start(self, ms):
        LOG.append([f"{self.name}_timer_start", ms])

    def stop(self):
        LOG.append([f"{self.name}_timer_stop"])


dp.QtCore = types.SimpleNamespace(
    QObject=QtCore.QObject,
    QTimer=FakeTimer,
    QUrl=QtCore.QUrl,
    Signal=QtCore.Signal,
    Slot=QtCore.Slot,
    Property=QtCore.Property,
)
dp._with_key = lambda out, white, key: (
    None if "BadPic" in str(LAST_FOLDER[0]) else b"KEY:" + key.encode()
)
LAST_FOLDER = [""]


def put(rel, data):
    path = ROOT / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data if isinstance(data, bytes) else data.encode("utf-8"))


def mod(name, doc):
    put(f"modules/{name}/module.json", json.dumps(doc))


def tree():
    return sorted(
        p.relative_to(ROOT).as_posix() + ("/" if p.is_dir() else "")
        for p in ROOT.rglob("*")
    )


WORLD = {
    "A": {"bg": "k1", "nodes": [{"id": 1}]},
    "B": {"bg": "k2", "nodes": "notalist"},
    "C": {},
    "Stuck": {},
    "BadPic": {"bg": "kb", "nodes": []},
    "NoWrite": {"bg": "kn", "nodes": []},
    "Cur": {"bg": "kc"},
    "Spaced Name": {"bg": "ks", "nodes": [{"x": "é"}]},
}
for name, doc in WORLD.items():
    mod(name, doc)
put("modules/Cur/pictures/device-photo.png", "KEY:kc")
put("modules/C/pictures/device-photo.png", "KEY:old")
put("modules/Stuck/pictures/device-photo.png", "KEY:old")

maker = dp.DevicePhotoMaker()
maker.renderWanted.connect(
    lambda *a: (
        LOG.append(["render", a[0], a[1], a[2], a[3], a[4]]),
        LAST_FOLDER.__setitem__(0, a[2]),
    )
)
maker.hostReadyChanged.connect(lambda: LOG.append(["hostReadyChanged"]))


def set_bg(name, key):
    doc = doc_of(MODULES / name)
    doc["bg"] = key
    mod(name, doc)


STEPS = [
    ("request", ["A", ""]),
    ("request", ["Boom", ""]),
    ("request", ["Nope", ""]),
    ("check_all", []),
    ("set_host_ready", [True]),
    ("set_host_ready", [True]),
    ("rendered", ["tok001", True]),
    ("rendered", ["tok002", False]),
    ("check_all", []),
    ("rendered", ["tok003", True]),
    ("timed_out", []),
    ("rendered", ["tok004", True]),
    ("timed_out", []),
    ("timed_out", []),
    ("check_all", []),
    ("set_bg", ["A", "k9"]),
    ("check_all", []),
    ("set_bg", ["B", ""]),
    ("check_all", []),
    ("rendered", ["tokXXX", True]),
    ("rendered", ["", True]),
    ("rendered", ["bad token!", True]),
    ("set_host_ready", [False]),
    ("set_host_ready", [False]),
    ("check_all", []),
    ("set_host_ready", [True]),
    ("close", []),
    ("check_all", []),
]


def call(op, a):
    if op == "set_bg":
        set_bg(*a)
        return None
    if op == "set_host_ready":
        maker.hostReady = a[0]
        return None
    if op == "request":
        return maker.request(*a)
    if op == "rendered":
        return maker.rendered(*a)
    if op == "timed_out":
        return maker._timed_out()
    return getattr(maker, op)(*a)


def clean(value):
    text = json.dumps(value, ensure_ascii=False, default=str)
    text = text.replace(ROOT.as_posix(), "<R>").replace(
        str(ROOT).replace("\\", "\\\\"), "<R>"
    )
    return json.loads(text.replace("\\\\", "/"))


steps = []
EFFECT_KINDS = {
    "render",
    "job_timer_start",
    "job_timer_stop",
    "start_timer_start",
    "start_timer_stop",
    "hostReadyChanged",
}
for op, a in STEPS:
    rec = {"op": op, "args": a}
    job = getattr(maker, "_job", None)
    late_dir = ROOT / "modules" / "cache" / "device-photo"
    if op == "rendered" and job is not None and job.token == a[0]:
        job.out.write_bytes(b"black")
        dp.white_path(job.out).write_bytes(b"white")
    elif op == "rendered" and a[0].isalnum():
        late_dir.mkdir(parents=True, exist_ok=True)
        (late_dir / f"{a[0]}.png").write_bytes(b"late")
        dp.white_path(late_dir / f"{a[0]}.png").write_bytes(b"late")
    try:
        call(op, a)
    except Exception as exc:  # noqa: BLE001
        rec["raised"] = [type(exc).__name__, str(exc)]
    log = clean(list(LOG))
    LOG.clear()
    rec["effects"] = [x for x in log if x[0] in EFFECT_KINDS]
    rec["store_log"] = [x for x in log if x[0] not in EFFECT_KINDS]
    rec["files"] = clean(tree())
    steps.append(rec)

# matte: the same drawing on black and on white
black = QtGui.QImage(4, 3, QtGui.QImage.Format.Format_RGB32)
white = QtGui.QImage(4, 3, QtGui.QImage.Format.Format_RGB32)
black.fill(0)
white.fill(0xFFFFFFFF)
vals = [
    (0, 0, 0),
    (255, 255, 255),
    (10, 20, 30),
    (100, 150, 200),
    (255, 0, 0),
    (1, 2, 3),
    (128, 128, 128),
    (200, 100, 50),
    (30, 30, 30),
    (0, 255, 0),
    (77, 88, 99),
    (250, 251, 252),
]
for i, (r, g, b) in enumerate(vals):
    x, y = i % 4, i // 4
    black.setPixelColor(x, y, QtGui.QColor(r // 2, g // 2, b // 2))
    white.setPixelColor(
        x,
        y,
        QtGui.QColor(
            min(255, r // 2 + 255 - g),
            min(255, g // 2 + 255 - g),
            min(255, b // 2 + 255 - g),
        ),
    )
result = dp.matte(black, white)
black_bytes = bytes(black.convertToFormat(QtGui.QImage.Format.Format_RGB32).constBits())
white_bytes = bytes(white.convertToFormat(QtGui.QImage.Format.Format_RGB32).constBits())
# What Python's matte produces before the final format change: alpha and colour as bytes.
premul = result.convertToFormat(QtGui.QImage.Format.Format_ARGB32_Premultiplied)
matte_case = {
    "black": list(black_bytes),
    "white": list(white_bytes),
    "argb32": list(bytes(result.constBits())),
    "premultiplied": list(bytes(premul.constBits())),
}

with open(sys.argv[2], "w", encoding="utf-8") as fh:
    fh.write(
        json.dumps({"steps": steps, "matte": matte_case}, indent=1, ensure_ascii=False)
        + chr(10)
    )
shutil.rmtree(ROOT, ignore_errors=True)
