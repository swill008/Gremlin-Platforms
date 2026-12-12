# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Save Diagnostics backend tests (J2-W5).

python test/golden_files/make_diagnostics_backend_expected.py <repo root> test/golden_files/diagnostics_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; it reads and writes only its own
temporary folder, and the program state `collect` asks for is faked).

Runs the calls the Rust Save Diagnostics model makes on `rust_install._DiagnosticsBackend`
(to_local_path, collect, save, failure_text, desktop_folder, default_file) over fixed files
in a folder named `Zed` and faked program state, and records each answer, the zip it wrote
(entries and text) and the log lines it left. Text with a path of the temporary folder has
that folder written as <ROOT>."""

import json
import logging
import os
import pathlib
import shutil
import sys
import tempfile
import zipfile

os.environ["TZ"] = "XYZ-5"

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="diagbk-gen-"))
os.environ["USERPROFILE"] = r"C:\Users\Zed"
os.environ["HOME"] = r"C:\Users\Zed"
os.environ["USERNAME"] = "Zed"
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import clock, diagnostics as diag, input_tester_link, shared_state  # noqa: E402
from gremlin import trace, util, window_state  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

out = {}
backend = rust_install._DiagnosticsBackend()

# ------------------------------------------------------------------ the program's facts
base = tmp / "Zed"
shutil.rmtree(base, ignore_errors=True)
logs, tester, outdir = base / "logs", base / "tester", base / "out"
for d in (logs, tester, outdir):
    d.mkdir(parents=True)
FILES = {
    logs / "system.log": "line 1 C:\\Users\\Zed\\a\nline 2 \u00e4\u00f6\n".encode(),
    logs / "a.log": b"first",
    tester / "tester.log": b"tester C:\\Users\\Zed\\t",
}
for path, data in FILES.items():
    path.write_bytes(data)
settings = base / "configuration.json"
settings.write_bytes(b'{"k": "C:\\\\Users\\\\Zed\\\\x"}')
profile_file = base / "Real.xml"
profile_file.write_bytes(b"\xef\xbb\xbf<profile>\xc3\xa4</profile>")
bad_file = base / "Bad.xml"
bad_file.write_bytes(b"\xff\xfe\xfa not utf-8")

ROOT_MARK = "<ROOT>"


def mark(text):
    for form in (str(base), str(base).replace("\\", "\\\\")):
        text = text.replace(diag.scrub(form, ["Zed"]), ROOT_MARK).replace(form, ROOT_MARK)
    return text


def zip_entries(path):
    with zipfile.ZipFile(path) as zf:
        return [
            {"name": mark(i.filename), "text": mark(zf.read(i).decode("utf-8")),
             "method": i.compress_type}
            for i in zf.infolist()
        ]


class Prof:
    def __init__(self, fpath, xml):
        self.fpath, self.xml = fpath, xml

    def _xml_text(self):
        if isinstance(self.xml, Exception):
            raise self.xml
        return self.xml


class Lines(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append([record.levelname, mark(record.getMessage())])


handler = Lines()
logging.getLogger("system").addHandler(handler)

diag.devices = lambda: {"devices": [], "modules": []}
diag.versions = lambda: {"program": "x"}
clock.now = lambda: 1700000000.25
util.logs_dir = lambda: logs
util.userprofile_path = lambda: str(base)
input_tester_link.tester_dir = lambda: tester
window_state.state_text = lambda: "windows: 2"
trace.recent_lines = lambda: ["ev1", "ev2"]
trace.snapshot_text = lambda: "state line C:\\Users\\Zed\\x"

# ------------------------------------------------------------------ to_local_path
URLS = [
    "file:///C:/Users/Zed/Desktop/a.zip", "C:\\Users\\Zed\\b.zip", "", "  ", "file:///C:/a%20b/c.zip",
    "file://host/share/x.zip", "relative/x", "/tmp/x.zip", "file:///", "D:/x/../y.zip",
]
out["to_local_path"] = [[u, backend.to_local_path(u)] for u in URLS]

# ------------------------------------------------------------------ desktop_folder, default_file
rows = []
real_write = QtCore.QStandardPaths.writableLocation
for qt_desktop, profile in [
    ("C:/Users/Zed/Desktop", r"C:\Users\Zed"),
    ("D:/Elsewhere/Desk", r"C:\Users\Zed"),
    ("", r"C:\Users\Zed"),
    ("", r"E:\Other Profile"),
]:
    QtCore.QStandardPaths.writableLocation = staticmethod(lambda _loc, v=qt_desktop: v)
    os.environ["USERPROFILE"] = profile
    rows.append({
        "qt": qt_desktop, "userprofile": profile, "folder": backend.desktop_folder(),
        "file": backend.default_file(),
    })
QtCore.QStandardPaths.writableLocation = real_write
os.environ["USERPROFILE"] = r"C:\Users\Zed"
out["desktop"] = rows

# ------------------------------------------------------------------ collect and save
cases = []
for label, include, prof, fails in [
    ("all", True, Prof(r"C:\p\My Zed.xml", "<profile path='C:\\Users\\Zed\\p.xml'/>"), False),
    ("profile_left_out", False, Prof(r"C:\p\My.xml", "<p/>"), False),
    ("untitled", True, Prof("", "<p/>"), False),
    ("no_profile_open", True, None, False),
    ("xml_fails_file_there", True, Prof(str(profile_file), RuntimeError("bad")), False),
    ("xml_fails_file_unreadable", True, Prof(str(bad_file), RuntimeError("bad")), True),
]:
    shared_state.current_profile = prof
    handler.lines.clear()
    plan = backend.collect(include)
    case = {
        "label": label, "include": include,
        "profile": None if prof is None else {
            "fpath": mark(prof.fpath) if prof.fpath else "", "text": None
            if isinstance(prof.xml, Exception) else prof.xml,
            "fails": isinstance(prof.xml, Exception),
        },
        "collected": plan is not None, "log": [list(l) for l in handler.lines],
        "dest": [],
    }
    if plan is not None:
        case["plan"] = {
            "profile_name": plan.profile_name, "profile_text": plan.profile_text,
            "made": plan.made, "names": plan.names, "window_state": plan.window_state,
            "recent_events": plan.recent_events, "state": mark(plan.state),
        }
        for dlabel, dest in [
            ("ok", outdir / f"{label}.zip"),
            ("folder_missing", base / "missing" / "x.zip"),
            ("dest_is_folder", outdir / f"{label}-isdir"),
        ]:
            if dlabel == "dest_is_folder":
                dest.mkdir()
            handler.lines.clear()
            result = backend.save(plan, str(dest))
            case["dest"].append({
                "label": dlabel, "dest": mark(str(dest)), "ok": result[0],
                "message": mark(result[1]), "log": [list(l) for l in handler.lines],
                "entries": zip_entries(dest) if result[0] else None,
                "part_left": dest.with_name(dest.name + ".part").exists(),
            })
    else:
        for dlabel, dest in [("fine", outdir / "fine.zip"), ("folder_missing", base / "missing" / "x.zip")]:
            case["dest"].append({"label": dlabel, "dest": mark(str(dest)),
                                 "failure_text": mark(backend.failure_text(str(dest)))})
    cases.append(case)
out["cases"] = cases
out["files"] = {
    "system.log": FILES[logs / "system.log"].decode("utf-8"),
    "a.log": "first", "tester.log": FILES[tester / "tester.log"].decode("utf-8"),
    "configuration.json": settings.read_bytes().decode("utf-8"),
    "Real.xml": "profile file", "Bad.xml": "bad file",
}

fails = []
for label, dest in [
    ("folder_missing", base / "missing" / "x.zip"), ("is_folder", outdir / "all-isdir"),
    ("fine", outdir / "fine2.zip"),
]:
    fails.append({"label": label, "dest": mark(str(dest)),
                  "text": mark(backend.failure_text(str(dest)))})
out["failure_text"] = fails

OUT.parent.mkdir(parents=True, exist_ok=True)
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print("wrote", OUT)
