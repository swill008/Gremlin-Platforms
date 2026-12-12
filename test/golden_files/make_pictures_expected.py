# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui_shim/testdata/pictures.json (and the two photos beside it):
what today's Python gives for the Device Mapping Editor's Qt picture work (Rust port
stage J1 group H, gap H23-QT-PICTURES), read by
native/crates/ui_shim/src/pictures_ffi/tests.rs.

The real functions run: gremlin/ui/hardware_profile.py (exact_page, save_area,
png_bytes, color_at, print_area, clipboard_has_image, clipboard_pictures,
adjust_photo) and gremlin/ui/device_photo.py (matte, _with_key). Only the Rust
install at the end of hardware_profile.py is stubbed (the Rust module is not
needed), the printer dialog is replaced by one that writes a PDF file (no printer
is used) and the clipboard is the off-screen platform's own (the real one is never
touched).

Pictures are compared as a digest of their format, size, pixel ratio and pixels,
files by their bytes; a PDF by its bytes without the dates, the document id and
everything from its cross-reference table on (the `pdf_stable` rule, copied in
the Rust test).

    python test/golden_files/make_pictures_expected.py <repo root> <out folder>

(temporary USERPROFILE; it needs only PySide6). Update the files ONLY when the behaviour
changes on purpose.
"""

from __future__ import annotations

import hashlib
import json
import os
import struct
import sys
import tempfile
import types
from pathlib import Path

ROOT = (
    Path(sys.argv[1]).resolve()
    if len(sys.argv) > 1
    else Path(__file__).resolve().parents[2]
)
OUT = (
    Path(sys.argv[2]).resolve()
    if len(sys.argv) > 2
    else ROOT / "native/crates/ui_shim/testdata"
)
os.environ["QT_QPA_PLATFORM"] = "offscreen"
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="pictures_")
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore, QtGui, QtPrintSupport, QtQuick  # noqa: E402

app = QtGui.QGuiApplication([])
# The clipboard cases below must never reach the real clipboard.
assert app.platformName() == "offscreen", app.platformName()

# The Rust install at the end of hardware_profile.py is not needed here.
_stub = types.ModuleType("gremlin.ui.rust_install")
_stub.install_viewer = lambda: None  # type: ignore[attr-defined]
sys.modules["gremlin.ui.rust_install"] = _stub

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin.ui import device_photo, util  # noqa: E402
from gremlin.ui import hardware_profile as hp  # noqa: E402
from gremlin.ui.debug_mode import FRAME_NAME  # noqa: E402

F = QtGui.QImage.Format
FORMATS = {
    1: F.Format_RGB32,
    2: F.Format_ARGB32,
    3: F.Format_ARGB32_Premultiplied,
    4: F.Format_Grayscale8,
}
WORK = Path(tempfile.mkdtemp(prefix="pictures_work_"))


def pattern(width: int, height: int, fmt: int, dpr: float = 1.0) -> QtGui.QImage:
    """The test pattern (the Rust seam `test_image` draws the same)."""
    image = QtGui.QImage(width, height, FORMATS[fmt])
    for y in range(height):
        for x in range(width):
            image.setPixelColor(
                x,
                y,
                QtGui.QColor(
                    (x * 37 + y * 11) % 256,
                    (x * 5 + y * 53) % 256,
                    (x * 91 + y * 7) % 256,
                    255 - ((x * 29 + y * 17) % 200),
                ),
            )
    if dpr != 1.0:
        image.setDevicePixelRatio(dpr)
    return image


def raw(image: QtGui.QImage) -> bytes:
    """The picture as image_raw writes it: header, ratio, each row without padding."""
    out = bytearray(
        struct.pack("<3i", image.width(), image.height(), image.format().value)
    )
    out += struct.pack("<d", image.devicePixelRatio())
    bits = bytes(image.constBits())
    row = image.width() * image.depth() // 8
    for y in range(image.height()):
        out += bits[y * image.bytesPerLine() : y * image.bytesPerLine() + row]
    return bytes(out)


def digest(image: QtGui.QImage | None) -> str | None:
    if image is None or image.isNull():
        return None
    return hashlib.sha256(raw(image)).hexdigest()


def sha(data: bytes | None) -> dict | None:
    if data is None:
        return None
    return {"sha": hashlib.sha256(data).hexdigest(), "len": len(data)}


def pdf_stable(data: bytes) -> bytes:
    """A PDF without what changes from run to run (Qt writes the time and a new id)."""
    spans = [
        (b"CreationDate (", b")"),
        (b"ModDate (", b")"),
        (b'xmp:CreateDate="', b'"'),
        (b'xmp:ModifyDate="', b'"'),
        (b'xmp:MetadataDate="', b'"'),
        (b'DocumentID="', b'"'),
    ]
    for start, end in spans:
        at = data.find(start)
        while at >= 0:
            begin = at + len(start)
            stop = data.index(end, begin)
            data = data[:begin] + data[stop:]
            at = data.find(start, begin + 1)
    cut = data.rfind(b"\nxref\n")
    return data if cut < 0 else data[:cut]


def file_sha(path: Path, pdf: bool = False) -> dict | None:
    if not path.is_file():
        return None
    data = path.read_bytes()
    return sha(pdf_stable(data) if pdf else data)


def src(spec: list) -> QtGui.QImage:
    return pattern(*spec)


SOURCES = [
    [8, 6, 1, 1.0],
    [8, 6, 2, 1.0],
    [9, 7, 3, 2.0],
    [5, 4, 4, 1.0],
    [20, 12, 2, 1.0],
]
SETUPS = [
    {},
    {"paper": "letter"},
    {"paper": "a4", "landscape": True, "margin": "none"},
    {"paper": "tabloid", "margin": "half"},
    {"paper": "a3", "landscape": 1, "margin": "bogus"},
    {"paper": "a5"},
    {"paper": "legal", "margin": "quarter"},
    {"paper": "fit"},
    {"paper": "nope"},
]


def resolved(setup: dict) -> dict:
    """Print & Export's settings as the Rust side takes them (the caller's reading)."""
    paper = str(setup.get("paper") or "fit")
    key = paper if paper in util.PAPERS else ""
    margin = util.MARGINS.get(str(setup.get("margin") or "quarter"), 0.25)
    layout = util.page_layout(setup)
    assert (layout is None) == (key == "")
    return {"paper": key, "landscape": bool(setup.get("landscape")), "margin": margin}


result: dict = {"note": "made by test/golden_files/make_pictures_expected.py"}

# --- exact_page ---
cases = []
for spec, size in [
    ([9, 7, 3, 2.0], [9, 7]),
    ([9, 7, 3, 2.0], [16, 10]),
    ([8, 6, 1, 1.0], [4, 3]),
    ([8, 6, 2, 1.0], [8, 6]),
    ([5, 4, 4, 1.0], [10, 8]),
    ([8, 6, 1, 1.0], [0, 5]),
    ([8, 6, 1, 1.0], [5, -1]),
]:
    page = hp.exact_page(src(spec), *size)
    cases.append(
        {
            "src": spec,
            "size": size,
            "out": digest(page),
            "ratio": None if page is None else page.devicePixelRatio(),
        }
    )
cases.append(
    {"src": [0, 0, 1, 1.0], "size": [4, 4], "out": None, "ratio": None, "null": True}
)
result["exact_page"] = cases

# --- png_bytes ---
cases = [{"src": spec, **(sha(hp.png_bytes(src(spec))) or {})} for spec in SOURCES]
cases.append({"src": [0, 0, 1, 1.0], "null": True})
result["png_bytes"] = cases

# --- save_image (through exact_page) and save_area ---
cases = []
for spec, size in [([8, 6, 2, 1.0], [8, 6]), ([20, 12, 2, 1.0], [24, 16])]:
    page = hp.exact_page(src(spec), *size)
    for kind in ("png", "jpg", "jpeg", "other"):
        path = WORK / f"save_{spec[0]}_{kind}.out"
        ok = hp._save_image(page, path, kind)
        cases.append(
            {"src": spec, "size": size, "kind": kind, "ok": ok, "file": file_sha(path)}
        )
result["save_image"] = cases

cases = []
for spec, size in [
    ([20, 12, 2, 1.0], [20, 12]),
    ([20, 12, 2, 1.0], [24, 16]),
    ([9, 7, 3, 2.0], [9, 7]),
]:
    for fmt in ("png", "PNG", "jpg", "Jpeg", "", "pdf", "PDF"):
        for setup in SETUPS if fmt.lower() == "pdf" else [{}]:
            path = WORK / "area.out"
            path.unlink(missing_ok=True)
            ok = hp.save_area(src(spec), *size, path, fmt, setup)
            cases.append(
                {
                    "src": spec,
                    "size": size,
                    "fmt": fmt,
                    "setup": resolved(setup),
                    "ok": ok,
                    "file": file_sha(path, pdf=fmt.lower() == "pdf"),
                }
            )
bad = WORK / "no_such_folder" / "x.png"
cases.append(
    {
        "src": SOURCES[1],
        "size": [8, 6],
        "fmt": "png",
        "setup": resolved({}),
        "ok": hp.save_area(src(SOURCES[1]), 8, 6, bad, "png", {}),
        "file": None,
    }
)
cases.append(
    {
        "src": SOURCES[1],
        "size": [8, 6],
        "fmt": "pdf",
        "setup": resolved({}),
        "ok": hp.save_area(
            src(SOURCES[1]), 8, 6, WORK / "no_such_folder" / "x.pdf", "pdf", {}
        ),
        "file": None,
    }
)
cases.append(
    {
        "src": [0, 0, 1, 1.0],
        "size": [8, 6],
        "fmt": "png",
        "setup": resolved({}),
        "ok": hp.save_area(QtGui.QImage(), 8, 6, WORK / "n.png", "png", {}),
        "file": None,
    }
)
result["save_area"] = cases

# --- adjust_photo ---
cases = []
LOOKS = [
    (0.0, 0.0, 0.0),
    (0.5, 0.0, 0.0),
    (-0.5, 0.0, 0.0),
    (0.0, 0.6, 0.0),
    (0.0, -0.6, 0.0),
    (0.0, 0.0, 0.7),
    (0.3, 0.4, 1.0),
    (-1.0, -1.0, 0.2),
    (2.0, 0.0, 0.0),
]
for spec in SOURCES[:4]:
    for look in LOOKS:
        cases.append(
            {
                "src": spec,
                "look": list(look),
                "out": digest(hp.adjust_photo(src(spec), *look)),
            }
        )
result["adjust_photo"] = cases

# --- matte and _with_key: a drawing on black and on white, saved beside the JSON ---
OUT.mkdir(parents=True, exist_ok=True)
drawing = pattern(12, 9, 2)
for name, colour in (
    ("black", QtGui.QColor(0, 0, 0)),
    ("white", QtGui.QColor(255, 255, 255)),
):
    canvas = QtGui.QImage(12, 9, F.Format_RGB32)
    canvas.fill(colour)
    painter = QtGui.QPainter(canvas)
    painter.drawImage(0, 0, drawing)
    painter.end()
    canvas.save(str(OUT / f"matte_{name}.png"), "PNG")
black = QtGui.QImage(str(OUT / "matte_black.png"))
white = QtGui.QImage(str(OUT / "matte_white.png"))
small = QtGui.QImage(str(OUT / "matte_black.png")).scaled(6, 5)
small.save(str(WORK / "small.png"), "PNG")
(OUT / "matte_small.png").write_bytes((WORK / "small.png").read_bytes())
result["matte"] = {
    "out": digest(device_photo.matte(black, white)),
    "swapped": digest(device_photo.matte(white, black)),
    "same": digest(device_photo.matte(black, black)),
}
result["with_key"] = {
    "ok": sha(
        device_photo._with_key(
            OUT / "matte_black.png", OUT / "matte_white.png", "key-1"
        )
    ),
    "empty_key": sha(
        device_photo._with_key(OUT / "matte_black.png", OUT / "matte_white.png", "")
    ),
    "unicode_key": sha(
        device_photo._with_key(
            OUT / "matte_black.png", OUT / "matte_white.png", "Kl\u00e9 \u2603"
        )
    ),
    "other_size": sha(
        device_photo._with_key(OUT / "matte_black.png", OUT / "matte_small.png", "k")
    ),
    "missing": sha(
        device_photo._with_key(OUT / "matte_black.png", OUT / "nope.png", "k")
    ),
}

# --- color_at: a window of one colour, and a window that hands over chosen pictures ---
QtQuick.QQuickWindow.setGraphicsApi(QtQuick.QSGRendererInterface.GraphicsApi.Software)
POINTS = [
    [0, 0],
    [5, 5],
    [29, 19],
    [30, 20],
    [-1, 5],
    [5, -0.5],
    [4.9, 4.9],
    [0.5, 19.99],
    [1e30, 1],
]
window = QtQuick.QQuickWindow()
window.resize(30, 20)
window.setColor(QtGui.QColor.fromRgba(0xFF3366CC))
frame = QtQuick.QQuickItem(window.contentItem())
frame.setObjectName(FRAME_NAME)
frame.setOpacity(0.7)
window.show()
app.processEvents()
window_cases = [{"point": p, "out": hp.color_at(window, *p)} for p in POINTS]
result["color_at_window"] = {
    "colour": 0xFF3366CC,
    "size": [30, 20],
    "cases": window_cases,
    "frame_opacity_after": frame.opacity(),
}
window.hide()


class Grabber(QtQuick.QQuickWindow):
    picture = QtGui.QImage()

    def grabWindow(self) -> QtGui.QImage:  # noqa: N802 - Qt's name
        return Grabber.picture


grabber = Grabber()
cases = []
for spec in ([30, 20, 2, 1.0], [30, 20, 2, 2.0], [30, 20, 1, 1.5], [3, 2, 4, 1.0]):
    Grabber.picture = src(spec)
    for p in [[0, 0], [1, 1], [14.9, 9.9], [15, 10], [-1, 0], [29, 19], [3, 2]]:
        cases.append({"src": spec, "point": p, "out": hp.color_at(grabber, *p)})
Grabber.picture = QtGui.QImage()
cases.append(
    {"src": [0, 0, 1, 1.0], "point": [1, 1], "out": hp.color_at(grabber, 1, 1)}
)
result["color_at_image"] = cases

# --- print_area: the dialog is one that writes a PDF ---


class FakeDialog:
    DialogCode = QtPrintSupport.QPrintDialog.DialogCode
    out: Path | None = None
    accept = True

    def __init__(self, printer: QtPrintSupport.QPrinter) -> None:
        self.printer = printer

    def setWindowTitle(self, _title: str) -> None:  # noqa: N802
        pass

    def exec(self) -> QtPrintSupport.QPrintDialog.DialogCode:
        if not FakeDialog.accept:
            return FakeDialog.DialogCode.Rejected
        self.printer.setOutputFormat(QtPrintSupport.QPrinter.OutputFormat.PdfFormat)
        self.printer.setOutputFileName(str(FakeDialog.out))
        return FakeDialog.DialogCode.Accepted


QtPrintSupport.QPrintDialog = FakeDialog  # type: ignore[misc]
cases = []
for spec, size in [([20, 12, 2, 1.0], [20, 12]), ([12, 20, 2, 1.0], [12, 20])]:
    for setup in SETUPS:
        for title in ("Rig", "") if not setup else ("Rig",):
            path = WORK / "print.pdf"
            path.unlink(missing_ok=True)
            FakeDialog.out = path
            ok = hp.print_area(src(spec), *size, title, json.dumps(setup))
            info = resolved(setup)
            case = {"src": spec, "size": size, "title": title, "setup": info, "ok": ok}
            # Without a paper the page is the printer's default, which depends on
            # the machine: only that a PDF was written is compared.
            if info["paper"]:
                case["file"] = file_sha(path, pdf=True)
            else:
                case["is_pdf"] = path.is_file() and path.read_bytes()[:5] == b"%PDF-"
            cases.append(case)
FakeDialog.accept = False
cases.append(
    {
        "src": [8, 6, 1, 1.0],
        "size": [8, 6],
        "title": "x",
        "setup": resolved({}),
        "ok": hp.print_area(src([8, 6, 1, 1.0]), 8, 6, "x", "{}"),
        "declined": True,
    }
)
FakeDialog.accept = True
cases.append(
    {
        "src": [0, 0, 1, 1.0],
        "size": [8, 6],
        "title": "x",
        "setup": resolved({}),
        "ok": hp.print_area(QtGui.QImage(), 8, 6, "x", "{}"),
        "null": True,
    }
)
result["print_area"] = cases

# --- clipboard (the off-screen platform's own) ---
board = QtGui.QGuiApplication.clipboard()
FOLDER = WORK / "clip"
FOLDER.mkdir()
NAMES = [
    "ok.png",
    "UPPER.PNG",
    "pic.JPeG",
    "a.webp",
    "b.bmp",
    "c.jpg",
    "notes.txt",
    ".png",
    "noext",
    "trail.",
]
for name in NAMES:
    (FOLDER / name).write_bytes(b"x")
(FOLDER / "folder.png").mkdir()


def url_of(name: str) -> str:
    return QtCore.QUrl.fromLocalFile(str(FOLDER / name)).toString()


def clip_state() -> dict:
    there, files, image = hp.clipboard_pictures()
    return {
        "has_image": bool(hp.clipboard_has_image()),
        "there": there,
        "files": [str(f)[len(str(FOLDER)) + 1 :] for f in files],
        "image": digest(image),
    }


clips = []
board.clear()
clips.append({"what": "empty", "set": None, **clip_state()})
picture = pattern(7, 5, 2)
board.setImage(picture)
clips.append({"what": "image", "set": {"image": [7, 5, 2, 1.0]}, **clip_state()})
board.setImage(pattern(6, 4, 3, 2.0))
clips.append({"what": "image ratio", "set": {"image": [6, 4, 3, 2.0]}, **clip_state()})


def set_urls(urls: list[str], image: bool = False) -> None:
    data = QtCore.QMimeData()
    data.setUrls([QtCore.QUrl(u) for u in urls])
    if image:
        data.setImageData(pattern(7, 5, 2))
    board.setMimeData(data)


every = [*NAMES, "folder.png", "missing.png"]
set_urls([url_of(n) for n in every])
clips.append({"what": "files", "set": {"names": every}, **clip_state()})
set_urls([url_of("notes.txt"), url_of("noext"), url_of("folder.png")])
clips.append(
    {
        "what": "no picture files",
        "set": {"names": ["notes.txt", "noext", "folder.png"]},
        **clip_state(),
    }
)
set_urls([url_of("ok.png")], image=True)
clips.append(
    {
        "what": "files and image",
        "set": {"names": ["ok.png"], "image": [7, 5, 2, 1.0]},
        **clip_state(),
    }
)
set_urls(["https://example.com/a.png", url_of("c.jpg")])
clips.append(
    {
        "what": "remote and local",
        "set": {"names": ["c.jpg"], "remote": ["https://example.com/a.png"]},
        **clip_state(),
    }
)
data = QtCore.QMimeData()
data.setText("hello")
board.setMimeData(data)
clips.append({"what": "text", "set": {"text": "hello"}, **clip_state()})
result["clipboard"] = {"names": NAMES, "cases": clips}

# --- windows_path_text: str(Path(text)) ---
TEXTS = [
    "C:/a/b.png",
    "C:\\a\\b.png",
    "C:/a//b/./c.png",
    "c:/A/B",
    "//server/share/dir/a.png",
    "\\\\server\\share\\a.png",
    "//server/share",
    "//server/share/",
    "/rooted/a.png",
    "C:",
    "C:rel/x.png",
    "rel/x.png",
    "./x.png",
    "",
    ".",
    "a/./b/../c",
    "C:/",
    "C:\\\\a",
    "D:/Pic tures/\u00e9.png",
]
result["windows_path_text"] = [{"in": t, "out": str(Path(t))} for t in TEXTS]

OUT.mkdir(parents=True, exist_ok=True)
(OUT / "pictures.json").write_text(
    json.dumps(result, indent=1, ensure_ascii=True) + "\n", encoding="utf-8"
)
print("wrote", OUT / "pictures.json")
