# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `diagnostics` tests (J1-G).

python test/golden_files/make_diagnostics_expected.py <repo root> test/golden_files/diagnostics_expected.json
(run with a temporary USERPROFILE; it sets one itself; it reads and writes only its own
temporary folder, and the program state `collect` asks for is faked).

Writes, from gremlin/diagnostics.py: `user_names` for fixed USERNAME / USERPROFILE values,
`scrub` and `scrub_name`, `default_name` and the `made` stamp (a fixed zone: TZ=XYZ-5),
`versions` and `devices` over faked sources, `collect` over faked program state, `write_zip`
(the zip's entries) over a folder of fixed files with a small size limit, `failure_text`
and `save`. Text with a path of the temporary folder has that folder written as <ROOT>."""

import base64
import json
import os
import pathlib
import platform
import shutil
import sys
import tempfile
import zipfile
from datetime import datetime

os.environ["TZ"] = "XYZ-5"

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="diag-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ["USERNAME"] = "Zed"
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock, diagnostics as diag, util  # noqa: E402

out = {}

# ------------------------------------------------------------------ user_names
cases = []
for username, profile in [
    ("Stacie", r"C:\Users\Stacie"), ("Bob", r"C:\Users\Robert"), ("A", r"C:\Users\Bo"),
    ("", ""), ("Same", "D:\\x\\Same\\"), ("ab", "C:\\"), ("Zed", "C:/Users/Zed/."),
    ("Longer Name", r"C:\Users\Short"), ("\u00c4rger", "C:\\Users\\\u00c4RGER"),
    ("x", r"\\server\share\Folder"),
]:
    os.environ["USERNAME"] = username
    os.environ["USERPROFILE"] = profile
    cases.append({"username": username, "userprofile": profile, "names": diag.user_names()})
os.environ["USERNAME"] = "Zed"
os.environ["USERPROFILE"] = str(tmp / "home")
out["user_names"] = cases

# --------------------------------------------------------------- scrub, scrub_name
TEXTS = [
    r"C:\Users\Stacie\AppData\Local\x.log",
    r"C:\Users\stacie\Documents and C:/Users/STACIE/y",
    "path 'C:\\Users\\Stacie' and \"D:\\Stacie\" end",
    "C:\\Users\\Stacie\nnext line C:\\Users\\Stacie\r\n",
    r"C:\Users\Stacie2\x and \Stacie_x and \StacieX",
    r"Stacie without a path, Stacie\x, /Stacie/",
    r"(C:\Users\Stacie) [C:\Users\Stacie] <C:\Users\Stacie> C:\Users\Stacie;x C:\Users\Stacie:x",
    "C:\\Users\\Stacie\u00a0x C:\\Users\\Stacie\u3000x C:\\Users\\Stacie\x0bx",
    r"C:\Users\Bob\Stacie\Bob",
    r"\Stacie\Stacie\Stacie",
    "\u212a\\Users\\\u017f\\ users \\\u0131\\",
    "",
    r"C:\Users\Zed Stacie\Zed",
    "\\\u00c4rger\\\u00e4RGER\\",
]
NAME_SETS = [["Stacie"], ["Stacie", "Bob"], ["Bob", "Stacie"], ["Zed"], [], ["Zed Stacie", "Zed"],
             ["\u00c4rger"], ["s"], ["ss"], ["us", "\u017fers"], ["Users"]]
out["scrub"] = []
for names in NAME_SETS:
    for text in TEXTS:
        out["scrub"].append({"names": names, "text": text, "result": diag.scrub(text, names)})
FILE_NAMES = [
    "Stacie-trace.log", "trace_Stacie.log", "StacieX.log", "xStacie.log", "stacie.log",
    "a Stacie b", "Stacie", "profile Stacie.xml", "Stacie.Stacie", "STACIE_1.log", "9Stacie.log",
    "Stacie\u00e9.log", "\u00e9Stacie.log", "", "x",
]
out["scrub_name"] = []
for names in [["Stacie"], ["Stacie", "Bob"], ["Bob"], [], ["ac"], ["ie"]]:
    for name in FILE_NAMES:
        out["scrub_name"].append({"names": names, "name": name,
                                  "result": diag.scrub_name(name, names)})

# --------------------------------------------------------------- default_name, made
out["stamps"] = []
for stamp in [0.0, 86400.5, 1700000000.25, 1767225599.999, 1780000000.0, 4102444799.0]:
    clock.now = lambda s=stamp: s
    local = datetime.fromtimestamp(stamp)
    out["stamps"].append({
        "epoch": stamp, "local": local.isoformat(),
        "default_name": diag.default_name(),
        "made": local.isoformat(timespec="seconds"),
    })

# -------------------------------------------------------------------- versions
from gremlin import util as _util  # noqa: E402

real = {
    "get_code_version": _util.get_code_version, "platform": platform.platform,
    "version": sys.version, "frozen": getattr(sys, "frozen", None),
    "getwindowsversion": sys.getwindowsversion, "win32_edition": platform.win32_edition,
}


class WinVer:
    major, minor, build = 10, 0, 26200


out["versions"] = []
for label, opts in [
    ("all", {}), ("no_windows_version", {"winver": False}), ("no_edition", {"edition": False}),
    ("no_pyside", {"pyside": False}), ("no_qt", {"qt": False}), ("frozen", {"frozen": True}),
    ("non_ascii", {"program_version": "R2 \u00e4 1.2.3"}),
]:
    _util.get_code_version = lambda o=opts: o.get("program_version", "2.0.0-test")
    platform.platform = lambda: "Windows-11-10.0.26200-SP0"
    sys.version = "3.13.15 (main, Oct 1 2026) [MSC]"
    if opts.get("frozen"):
        sys.frozen = True
    elif hasattr(sys, "frozen"):
        del sys.frozen

    def getwin(o=opts):
        if o.get("winver") is False:
            raise OSError("no windows version")
        return WinVer()

    sys.getwindowsversion = getwin

    def edition(o=opts):
        if o.get("edition") is False:
            raise OSError("no edition")
        return "Professional"

    platform.win32_edition = edition
    import PySide6
    from PySide6 import QtCore
    saved_ver, saved_q = PySide6.__version__, QtCore.qVersion
    PySide6.__version__ = "6.11.0"
    QtCore.qVersion = (lambda: "6.11.0") if opts.get("qt") is not False else (
        lambda: (_ for _ in ()).throw(RuntimeError("no qt")))
    saved_mod = sys.modules.get("PySide6")
    if opts.get("pyside") is False:
        sys.modules["PySide6"] = None
    try:
        got = diag.versions()
    finally:
        if saved_mod is not None:
            sys.modules["PySide6"] = saved_mod
        PySide6.__version__, QtCore.qVersion = saved_ver, saved_q
    out["versions"].append({"label": label, "opts": opts, "result": got,
                            "json": json.dumps(got, indent=2)})
_util.get_code_version = real["get_code_version"]
platform.platform = real["platform"]
sys.version = real["version"]
sys.getwindowsversion = real["getwindowsversion"]
platform.win32_edition = real["win32_edition"]
if real["frozen"] is None and hasattr(sys, "frozen"):
    del sys.frozen

# --------------------------------------------------------------------- devices
from gremlin.modules import hardware, registry  # noqa: E402


class Dev:
    def __init__(self, name, guid, virtual, vid, pid, axes, buttons, hats):
        self.name, self.device_guid, self.is_virtual = name, guid, virtual
        self.vendor_id, self.product_id = vid, pid
        self.axis_count, self.button_count, self.hat_count = axes, buttons, hats


class Mod:
    def __init__(self, name, guid, output, folder, file):
        self.name, self.bound_guid, self.is_output = name, guid, output
        self.dir, self.path = pathlib.Path("C:/m") / folder, pathlib.Path("C:/m") / folder / file


DEVICE_ROWS = [
    ("Stick \u00e4", "{AB-12}", False, 0x46d, 0xc216, 6, 24, 1),
    ("vJoy Device", " {cd-34} ", True, 0x1234, 0xbead, 8, 32, 4),
    ("Odd", None, False, 1, 2, 0, 0, 0),
]
MODULE_ROWS = [
    ("Stick module", "{AB-12}", False, "stick-1", "module.json"),
    ("Out module", "{cd-34}", True, "out-1", "module.json"),
    ("Unbound", "", False, "u", "module.json"),
    ("Gone", "{ff-00}", False, "g", "module.json"),
    ("Raises", "{ee-00}", False, "r", "module.json"),
]
real_devices, real_conn, real_mods = hardware.devices, hardware.device_connected, registry.modules
out["devices"] = []
for label, dev_fail, mod_fail in [("ok", False, False), ("devices_fail", True, False),
                                  ("modules_fail", False, True), ("both_fail", True, True)]:
    def devs(fail=dev_fail):
        if fail:
            raise RuntimeError("no devices")
        return [Dev(*r) for r in DEVICE_ROWS]

    def mods(fail=mod_fail):
        if fail:
            raise ValueError("no modules")
        return [Mod(*r) for r in MODULE_ROWS]

    def conn(guid):
        if "ee" in str(guid):
            raise RuntimeError("x")
        return str(guid).strip("{}").lower() in {"ab-12"}

    hardware.devices, hardware.device_connected, registry.modules = devs, conn, mods
    got = diag.devices()
    out["devices"].append({
        "label": label, "device_rows": DEVICE_ROWS, "module_rows": MODULE_ROWS,
        "device_fail": dev_fail, "module_fail": mod_fail, "result": got,
        "json": json.dumps(got, indent=2),
    })
hardware.devices, hardware.device_connected, registry.modules = real_devices, real_conn, real_mods

# --------------------------------------------------------------------- collect
from gremlin import input_tester_link, shared_state, trace, window_state  # noqa: E402

os.environ["USERNAME"] = "Zed"
os.environ["USERPROFILE"] = r"C:\Users\Zed"
diag.devices = lambda: {"devices": [], "modules": []}
diag.versions = lambda: {"program": "x"}
clock.now = lambda: 1700000000.25
real_l, real_u, real_t = util.logs_dir, util.userprofile_path, input_tester_link.tester_dir
real_p, real_w = shared_state.current_profile, window_state.state_text
real_r, real_s = trace.recent_lines, trace.snapshot_text


class Prof:
    def __init__(self, fpath, xml):
        self.fpath, self.xml = fpath, xml

    def _xml_text(self):
        if isinstance(self.xml, Exception):
            raise self.xml
        return self.xml


profile_file = tmp / "p" / "Real.xml"
profile_file.parent.mkdir()
profile_file.write_bytes(b"\xef\xbb\xbf<profile>\xc3\xa4</profile>")
out["collect"] = []
for label, spec in [
    ("all", {}), ("no_profile_asked", {"include": False}),
    ("no_open_profile", {"profile": None}),
    ("untitled", {"profile": Prof("", "<p/>")}),
    ("xml_fails_file_there", {"profile": Prof(str(profile_file), RuntimeError("bad"))}),
    ("xml_fails_no_file", {"profile": Prof(r"C:\no\such.xml", RuntimeError("bad"))}),
    ("paths_fail", {"logs": "fail", "settings": "fail", "tester": "fail"}),
    ("state_fail", {"window": "fail", "recent": "fail", "snapshot": "fail"}),
    ("empty_events", {"recent": []}),
    ("events", {"recent": ["a", "b"]}),
]:
    include = spec.get("include", True)

    def pick(key, value, spec=spec):
        got = spec.get(key, value)
        if got == "fail":
            raise RuntimeError("cannot")
        return got

    util.logs_dir = lambda: pathlib.Path(pick("logs", r"C:\data\logs"))
    util.userprofile_path = lambda: pick("settings", r"C:\data")
    input_tester_link.tester_dir = lambda: pathlib.Path(pick("tester", r"C:\data\tester"))
    shared_state.current_profile = spec.get("profile", Prof(r"C:\p\My.xml", "<profile/>"))
    window_state.state_text = lambda: pick("window", "windows: 2")
    trace.recent_lines = lambda: pick("recent", [])
    trace.snapshot_text = lambda: pick("snapshot", "state line")
    plan = diag.collect(include)
    out["collect"].append({
        "label": label, "include": include, "spec": {
            k: (v if not isinstance(v, Prof) else {"fpath": v.fpath, "xml": str(v.xml),
                                                   "xml_fails": isinstance(v.xml, Exception)})
            for k, v in spec.items()
        },
        "profile_file": str(profile_file),
        "plan": {
            "logs": None if plan.logs is None else str(plan.logs),
            "settings": None if plan.settings is None else str(plan.settings),
            "tester": None if plan.tester is None else str(plan.tester),
            "devices": plan.devices, "versions": plan.versions,
            "profile_name": plan.profile_name, "profile_text": plan.profile_text,
            "names": plan.names, "made": plan.made, "window_state": plan.window_state,
            "recent_events": plan.recent_events, "state": plan.state,
        },
    })
util.logs_dir, util.userprofile_path, input_tester_link.tester_dir = real_l, real_u, real_t
shared_state.current_profile, window_state.state_text = real_p, real_w
trace.recent_lines, trace.snapshot_text = real_r, real_s

# ------------------------------------------------------------ write_zip and save
diag.MAX_LOG_BYTES = 2048
base = tmp / "Zed"
shutil.rmtree(base, ignore_errors=True)
logs, tester, outdir = base / "logs", base / "tester", base / "out"
for d in (logs, tester, outdir):
    d.mkdir(parents=True)
FILES = {
    logs / "system.log": "line 1 C:\\Users\\Zed\\a\nline 2 \u00e4\u00f6\n".encode(),
    logs / "Zed-trace.log": b"x" * 10 + b"C:\\Users\\Zed\\x" * 400,
    logs / "Big.log": (b"\xc3\xa4" * 2600),
    logs / "bad.log": b"ok \xff\xfe bad \xe2\x82 bytes",
    logs / "a.log": b"first",
    tester / "tester.log": b"tester C:\\Users\\Zed\\t",
    tester / "result.json": b'{"a": 1}',
    tester / "other.txt": b"not listed",
}
for path, data in FILES.items():
    path.write_bytes(data)
(logs / "subdir").mkdir()
(logs / "subdir" / "inner.log").write_bytes(b"in a subfolder: not taken")
settings = base / "configuration.json"
settings.write_bytes(b'{"k": "C:\\\\Users\\\\Zed\\\\x"}')

ROOT_MARK = "<ROOT>"


def mark(text):
    for form in (str(base), str(base).replace("\\", "\\\\")):
        text = text.replace(diag.scrub(form, ["Zed"]), ROOT_MARK).replace(form, ROOT_MARK)
    return text


def zip_entries(path):
    with zipfile.ZipFile(path) as zf:
        return [{"name": i.filename, "text": zf.read(i).decode("utf-8"),
                 "method": i.compress_type} for i in zf.infolist()]


def plan_for(**kw):
    base_kw = dict(
        logs=logs, settings=settings, devices={"devices": [], "modules": []},
        versions={"program": "P"}, profile_name="My Zed.xml",
        profile_text="<profile path='C:\\Users\\Zed\\p.xml'/>", tester=tester,
        names=["Zed"], made="2026-01-02T03:04:05", window_state="state C:\\Users\\Zed\\w",
        recent_events="ev1\nev2", state="Profile: C:\\Users\\Zed\\My Zed.xml\nline 2 Zed",
    )
    base_kw.update(kw)
    return diag.Plan(**base_kw)


zips = []
for label, kw in [
    ("full", {}),
    ("no_profile", {"profile_text": None}),
    ("no_tester_no_logs", {"tester": None, "logs": None}),
    ("missing_settings", {"settings": base / "nothere.json"}),
    ("no_settings", {"settings": None}),
    ("missing_logs_dir", {"logs": base / "nologs"}),
    ("empty_texts", {"window_state": "", "recent_events": "", "state": "", "profile_name": ""}),
]:
    dest = outdir / f"{label}.zip"
    diag.write_zip(plan_for(**kw), dest)
    zips.append({
        "label": label,
        "kw": {k: (None if v is None else mark(str(v))) if k in ("logs", "settings", "tester")
               else v for k, v in kw.items()},
        "entries": [{**e, "text": mark(e["text"]), "name": mark(e["name"])}
                    for e in zip_entries(dest)],
        "part_left": dest.with_name(dest.name + ".part").exists(),
    })
default_plan = plan_for()
out["write_zip"] = {
    "default_plan": {
        "logs": mark(str(default_plan.logs)), "settings": mark(str(default_plan.settings)),
        "tester": mark(str(default_plan.tester)), "devices": default_plan.devices,
        "versions": default_plan.versions, "profile_name": default_plan.profile_name,
        "profile_text": default_plan.profile_text, "names": default_plan.names,
        "made": default_plan.made, "window_state": default_plan.window_state,
        "recent_events": default_plan.recent_events, "state": default_plan.state,
    },
    "files": {mark(str(p.relative_to(base))): base64.b64encode(d).decode() for p, d in FILES.items()},
    "subdir_file": "logs/subdir/inner.log",
    "settings": base64.b64encode(settings.read_bytes()).decode(),
    "max_log_bytes": diag.MAX_LOG_BYTES,
    "cases": zips,
}

import logging  # noqa: E402


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, record.getMessage()])


handler = Lines()
logging.getLogger("system").addHandler(handler)
saves = []
for label, dest in [
    ("ok", outdir / "saved.zip"),
    ("folder_missing", base / "missing" / "x.zip"),
    ("dest_is_folder", outdir / "isdir"),
]:
    if label == "dest_is_folder":
        dest.mkdir()
    handler.lines.clear()
    ok, message = diag.save(plan_for(), dest)
    saves.append({
        "log": [[lv, mark(t)] for lv, t in handler.lines],
        "label": label, "dest": mark(str(dest)), "ok": ok, "message": mark(message),
        "part_left": dest.with_name(dest.name + ".part").exists(),
    })
out["save"] = saves

fails = []
for label, dest, exc in [
    ("none_folder_missing", base / "missing" / "x.zip", None),
    ("none_is_folder", outdir / "isdir", None),
    ("none_fine", outdir / "fine.zip", None),
    ("oserror_disk_full", outdir / "fine.zip", OSError(28, "No space left on device")),
    ("permission", outdir / "fine.zip", PermissionError(13, "Permission denied")),
    ("not_found", outdir / "fine.zip", FileNotFoundError(2, "No such file or directory")),
    ("other_exception", outdir / "fine.zip", ValueError("x")),
    ("oserror_no_text", outdir / "fine.zip", OSError("plain")),
]:
    fails.append({"label": label, "dest": mark(str(dest)),
                  "exc": None if exc is None else [
                      type(exc).__name__, getattr(exc, "errno", None),
                      str(getattr(exc, "strerror", "")), str(exc)],
                  "text": mark(diag.failure_text(dest, exc))})
out["failure_text"] = fails

# The extra case equivalences `re` applies with IGNORECASE (Python 3.13 re/_casefix.py): each
# lower-case character with the others it also matches, as hex, one line per character.
import re._casefix  # noqa: E402

CASEFIX = ROOT / "native/crates/os_win/src/diagnostics/casefix.txt"
CASEFIX.parent.mkdir(parents=True, exist_ok=True)
CASEFIX.write_text(
    "".join(
        f"{key:x} " + " ".join(f"{v:x}" for v in values) + chr(10)
        for key, values in sorted(re._casefix._EXTRA_CASES.items())
    ),
    encoding="utf-8",
)

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
