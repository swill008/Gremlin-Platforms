# -*- coding: utf-8; -*-
# ruff: noqa: ANN401, E501
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the Device Mapping Editor's HardwareProfile host (DME-HOST;
`native/crates/ui/src/backends/hardware_host.rs`: `RustHardwareHost`).

Each case sets up a modules folder with real PNG files and runs calls of the program's own
`rust_install._ProfileHardwareBackend` (the half "what the HardwareProfile model reads": local
paths, picture files, template export and import, the default export address, the device photo's
questions) and, in the Qt cases, the picture work (`adjusted_photo_url`, `png_of`, `qrc_size`,
the area export, the clipboard) on the off-screen platform. It records each result and the
folder's files afterwards (text as text, pictures as a SHA-1 and size, a `.gtemplate` as its
members and their SHA-1s: the zip's own bytes carry the time it was made).

The look cache's file names carry the source path and its time, which differ per run: a Qt case
records the address' shape and the SHA-1s of the files in `cache/look`, not their names.

`hardware_host_expected.json` is made by the Python of the commit this file was added in. Run it
from the repo root with a temporary profile folder, never the real data folder:

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_hardware_host_expected.py

(`--check` compares a fresh run with the golden file).
`native/crates/ui/src/backends/hardware_host/tests.rs` replays the cases on the Rust host.
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import re
import struct
import sys
import tempfile
import threading
import zipfile
from pathlib import Path
from typing import Any

os.environ["QT_QPA_PLATFORM"] = "offscreen"

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "hardware_host_expected.json"

sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT))

# No input hooks in a generator (a hook listener ran for minutes once): before any program
# import.
import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False

from make_module_pictures_expected import (  # noqa: E402
    GUID_A,
    KEY_A,
    blob,
    image_node,
    stick,
)

A = ("Stick A", GUID_A)
PIC1 = blob(4, 3, 1)
PIC2 = blob(6, 2, 3)
TEMPLATE = json.dumps(
    {
        "nodes": [
            {"kind": "draw", "shape": "image", "src": "pictures/p1.png", "id": "n1"},
            {"kind": "draw", "shape": "rect", "id": "n2"},
        ]
    },
    indent=1,
)
IMAGE_SPECS = {"a": [4, 3, 1, 1.0], "b": [5, 4, 2, 1.0], "c": [3, 3, 3, 1.0]}


def p(rel: str) -> dict:
    return {"p": rel}


def uri(rel: str, suffix: str = "") -> dict:
    return {"uri": rel, "suffix": suffix}


def op(method: str, *args: Any) -> list:
    return [method, *args]


CASES: list[dict[str, Any]] = [
    {
        "name": "local_paths_and_images",
        "setup": {"pic.png": PIC1, "notes.txt": "x", "My Pic.PNG": PIC2},
        "ops": [
            op("to_local_path", ""),
            op("to_local_path", "  "),
            op("to_local_path", uri("pic.png")),
            op("to_local_path", uri("My Pic.PNG")),
            op("to_local_path", p("pic.png")),
            op("to_local_path", "file://server/share/x.png"),
            op("local_image", uri("pic.png")),
            op("local_image", uri("pic.png", "?t=123")),
            op("local_image", uri("pic.png", "#frag")),
            op("local_image", p("pic.png")),
            op("local_image", p("missing.png")),
            op("local_image", ""),
            op("local_image", "   "),
            op("local_image", uri("notes.txt")),
            op("local_image", p("")),
            op(
                "picture_files",
                [uri("pic.png"), uri("notes.txt"), uri("My Pic.PNG"), p("pic.png")],
            ),
            op("picture_files", [uri("missing.png"), 5, None, "http://x/y.png"]),
            op("picture_files", []),
            op("picture_files", None),
            op("picture_files", {"a": 1}),
            op("picture_files", [uri("pic.png").copy() | {"scheme": "FILE:"}]),
        ],
    },
    {
        "name": "default_export_url",
        "setup": {},
        "ops": [
            op("default_export_url", "Stick A", GUID_A),
            op("default_export_url", "  Stick   B  ", ""),
            op("default_export_url", "", ""),
            op("default_export_url", 'A: weird/name*?"', GUID_A),
            op("default_export_url", "Keyboard", ""),
            op("default_export_url", "vJoy Device", ""),
            op("default_export_url", "con", ""),
        ],
    },
    {
        "name": "template_export_and_import",
        "setup": {
            "templates/My Tpl/template.json": TEMPLATE,
            "templates/My Tpl/pictures/p1.png": PIC1,
            "templates/Empty/template.json": '{"nodes": []}',
            "templates/Damaged/template.json": "{not json",
            "out/placeholder.txt": "x",
        },
        "ops": [
            op("export_template", "My Tpl", uri("out/My.gtemplate")),
            op("export_template", "My Tpl", uri("out/Plain")),
            op("export_template", "  My Tpl  ", uri("out/Padded.GTEMPLATE")),
            op("export_template", "My Tpl", uri("nowhere/My.gtemplate")),
            op("export_template", "Nothing", uri("out/N.gtemplate")),
            op("export_template", "", uri("out/N.gtemplate")),
            op("export_template", "Empty", uri("out/E.gtemplate")),
            op("export_template", "Damaged", uri("out/D.gtemplate")),
            op("import_template", uri("out/My.gtemplate")),
            op("import_template", uri("out/My.gtemplate")),
            op("import_template", uri("out/placeholder.txt")),
            op("import_template", uri("out/missing.gtemplate")),
        ],
    },
    {
        "name": "the_device_photo_questions",
        "setup": {
            **stick(
                "Stick A", KEY_A, [image_node("pictures/bg.png")], {"bg.png": PIC1}
            ),
            "vjoy/device.json": json.dumps(
                {"format": 1, "id": "name:vJoy Device 1", "name": "vJoy Device 1"}
            ),
        },
        "ops": [
            op(
                "makes_device_photo",
                {"doc": {"device": "Stick A", "boundGuidLocal": KEY_A}},
                None,
            ),
            op(
                "makes_device_photo",
                {"doc": {"device": "vJoy Device 1", "direction": "dest"}},
                None,
            ),
            op("makes_device_photo", {"doc": {"device": "Stick A"}}, p("Stick A")),
            op("makes_device_photo", {"doc": {"device": "vJoy Device 1"}}, p("vjoy")),
            op("device_photo_current", p("Stick A"), {"doc": {"nodes": []}}),
            op(
                "device_photo_current",
                p("Stick A"),
                {"doc": {"nodes": [image_node("pictures/bg.png")]}},
            ),
        ],
    },
]

QT_CASES: list[dict[str, Any]] = [
    {
        "name": "adjusted_photos",
        "setup": {"pic.png": PIC1, "unreadable.png": "not a picture"},
        "ops": [
            op("adjusted_photo_url", uri("pic.png"), {"look": {}}),
            op("adjusted_photo_url", uri("pic.png"), {"look": {"bright": 0.0}}),
            op("adjusted_photo_url", uri("pic.png"), {"look": {"bright": 0.5}}),
            op("adjusted_photo_url", uri("pic.png"), {"look": {"bright": 0.5}}),
            op(
                "adjusted_photo_url",
                uri("pic.png"),
                {"look": {"contrast": -0.3, "grey": 0.7}},
            ),
            op("adjusted_photo_url", p("pic.png"), {"look": {"grey": 2}}),
            op("adjusted_photo_url", uri("missing.png"), {"look": {"bright": 0.5}}),
            op("adjusted_photo_url", uri("unreadable.png"), {"look": {"bright": 0.5}}),
            op("adjusted_photo_url", "", {"look": {"bright": 0.5}}),
            op("adjusted_photo_url", uri("pic.png"), {"look": "bad"}),
        ],
    },
    {
        "name": "the_look_cache_keeps_twelve",
        "setup": {"pic.png": PIC2},
        "ops": [
            op("adjusted_photo_url", uri("pic.png"), {"look": {"bright": 0.01 * n}})
            for n in range(1, 15)
        ],
    },
    {
        "name": "pictures_of_the_models",
        "setup": {"pic.png": PIC1, "unreadable.png": "not a picture"},
        "ops": [
            op("png_of", {"img": IMAGE_SPECS["a"]}),
            op("png_of", {"img": [4, 3, 2, 1.0]}),
            # One row: the premultiplied pattern's later rows hold exact .5 ties when Qt
            # un-premultiplies for the PNG (52.5 at (0, 1)), and its float path rounds those
            # differently per CPU (this PC and CI's runner differed). Row 0 is 0.0127 or
            # more from any tie. Recorded 2026-12-20 with PySide6 6.11.2's QImage.save("PNG").
            op("png_of", {"img": [5, 1, 3, 1.0]}),
            op("png_of", {"img": [3, 3, 4, 1.0]}),
            op("qrc_size", p("pic.png")),
            op("qrc_size", p("unreadable.png")),
            op("qrc_size", p("missing.png")),
        ],
    },
    {
        "name": "the_area_export",
        "setup": {"out/placeholder.txt": "x"},
        "ops": [
            op(
                "start_area_export",
                {"img": [4, 3, 1, 1.0]},
                8,
                6,
                uri("out/a.png"),
                "png",
                "{}",
            ),
            op(
                "start_area_export",
                {"img": [4, 3, 2, 1.0]},
                4,
                3,
                uri("out/b.jpg"),
                "jpg",
                "{}",
            ),
            op(
                "start_area_export",
                # One row, as in pictures_of_the_models: the page's RGB32 conversion
                # un-premultiplies, and rows 1-2 hold .5 ties that round per CPU.
                {"img": [4, 1, 3, 1.0]},
                4,
                1,
                uri("out/c.png"),
                "",
                "[]",
            ),
            op(
                "start_area_export",
                {"img": [4, 3, 1, 1.0]},
                4,
                3,
                uri("nowhere/d.png"),
                "png",
                "{}",
            ),
            op(
                "start_area_export",
                {"img": [4, 3, 1, 1.0]},
                0,
                3,
                uri("out/e.png"),
                "png",
                "{}",
            ),
        ],
    },
    {
        "name": "the_clipboard",
        "setup": {"pic.png": PIC1, "notes.txt": "x"},
        "ops": [
            op("clipboard_clear"),
            op("clipboard_has_image"),
            op("clipboard_pictures"),
            op("clipboard_set_image", {"img": [4, 3, 1, 1.0]}),
            op("clipboard_has_image"),
            op("clipboard_pictures"),
            op("clipboard_set_files", [p("pic.png")]),
            op("clipboard_has_image"),
            op("clipboard_pictures"),
            op("clipboard_set_files", [p("notes.txt")]),
            op("clipboard_has_image"),
            op("clipboard_pictures"),
        ],
    },
]


def _put_files(base: Path, files: dict[str, Any]) -> None:
    for rel, data in files.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        raw = bytes.fromhex(data["hex"]) if isinstance(data, dict) else data.encode()
        target.write_bytes(raw)


def _tree(root: Path, qt: bool) -> dict[str, str]:
    found: dict[str, str] = {}
    for path in sorted(root.rglob("*"), key=lambda q: q.as_posix().lower()):
        rel = path.relative_to(root).as_posix()
        if path.is_dir():
            found[rel] = "<dir>"
            continue
        data = path.read_bytes()
        if path.suffix.lower() == ".gtemplate":
            with zipfile.ZipFile(io.BytesIO(data)) as zf:
                members = {
                    n: hashlib.sha1(zf.read(n)).hexdigest()[:16] for n in zf.namelist()
                }
            found[rel] = "zip:" + json.dumps(members, sort_keys=True)
        elif path.suffix.lower() in (".png", ".jpg", ".bin") or "." not in path.name:
            if qt and "cache/look" in rel:
                continue  # named by the run's paths: see the "look" list
            found[rel] = f"sha1:{hashlib.sha1(data).hexdigest()[:16]}:{len(data)}"
        else:
            try:
                found[rel] = data.decode("utf-8")
            except UnicodeDecodeError:
                found[rel] = f"hex:{data.hex()}"
    return found


def _image(spec: list) -> Any:
    """The test pattern (the shim's `test_image`): format index 1 RGB32, 2 ARGB32, 3
    ARGB32_Premultiplied, 4 Grayscale8."""
    from PySide6 import QtGui

    width, height, index, dpr = spec
    formats = [
        QtGui.QImage.Format.Format_RGB32,
        QtGui.QImage.Format.Format_ARGB32,
        QtGui.QImage.Format.Format_ARGB32_Premultiplied,
        QtGui.QImage.Format.Format_Grayscale8,
    ]
    image = QtGui.QImage(width, height, formats[index - 1])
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


def _raw(spec: list) -> bytes:
    image = _image(spec)
    head = struct.pack(
        "<4i",
        image.width(),
        image.height(),
        image.bytesPerLine(),
        int(image.format().value),
    )
    return head + bytes(image.constBits())


def _norm(value: Any, clean: Any) -> Any:
    if isinstance(value, bytes):
        return {"sha1": hashlib.sha1(value).hexdigest()[:16], "len": len(value)}
    if isinstance(value, str):
        return clean(value)
    if isinstance(value, tuple | list):
        return [_norm(v, clean) for v in value]
    if isinstance(value, dict):
        return {k: _norm(v, clean) for k, v in sorted(value.items())}
    return value


def _arg(value: Any, base: Path, clean: Any) -> Any:
    if isinstance(value, dict):
        if "p" in value:
            return str(base / value["p"]) if value["p"] else ""
        if "uri" in value:
            text = (base / value["uri"]).as_uri() + value.get("suffix", "")
            if value.get("scheme"):
                return value["scheme"] + text[len("file:") :]
            return text
        if "doc" in value:
            return json.dumps(value["doc"])
        if "look" in value:
            return json.dumps(value["look"])
        if "img" in value:
            return _raw(value["img"])
    if isinstance(value, list):
        return [_arg(v, base, clean) for v in value]
    return value


def _do(method: str, args: list, backend: Any, clean: Any, base: Path, qt: bool) -> Any:
    from PySide6 import QtCore, QtGui

    if method == "start_area_export":
        raw, width, height, url, fmt, setup = args
        finished = threading.Event()
        answer: list = []

        def done(ok: bool, error: str) -> None:
            answer.extend([ok, error])
            finished.set()

        started = backend.start_area_export(raw, width, height, url, fmt, setup, done)
        assert finished.wait(60), "the export did not finish"
        return [started, *_norm(answer, clean)]
    if method.startswith("clipboard_set") or method == "clipboard_clear":
        clipboard = QtGui.QGuiApplication.clipboard()
        if method == "clipboard_clear":
            clipboard.clear()
        elif method == "clipboard_set_image":
            clipboard.setImage(_image(_spec_of(args[0])))
        else:
            data = QtCore.QMimeData()
            data.setUrls([QtCore.QUrl.fromLocalFile(f) for f in args[0]])
            clipboard.setMimeData(data)
        return None
    try:
        result = getattr(backend, method)(*args)
    except Exception as exc:  # noqa: BLE001 - recorded, so a surprise shows in the golden file
        return ["raised", type(exc).__name__, clean(str(exc))]
    if method == "adjusted_photo_url":
        # the file name carries the run's paths and times: its shape stays
        return re.sub(r"photo-[0-9a-f]{16}\.png", "photo-<key>.png", clean(result))
    return _norm(result, clean)


def _spec_of(raw: bytes) -> list:
    """The spec an image argument came from (kept beside its raw bytes)."""
    return _SPECS[raw]


_SPECS: dict[bytes, list] = {}


def _prepare(value: Any) -> Any:
    if isinstance(value, dict) and "img" in value:
        raw = _raw(value["img"])
        _SPECS[raw] = value["img"]
    return value


def run() -> list[dict[str, Any]]:
    from PySide6 import QtGui

    from gremlin.modules import store
    from gremlin.ui import rust_install

    app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
    assert app.platformName() == "offscreen", app.platformName()
    import gremlin.util as gremlin_util

    out: list[dict[str, Any]] = []
    for qt, cases in ((False, CASES), (True, QT_CASES)):
        for case in cases:
            with tempfile.TemporaryDirectory() as tmp:
                top = Path(tmp).resolve()
                root = top / "modules"
                root.mkdir()
                _put_files(root, case["setup"])
                (top / "export").mkdir()

                def clean(text: str, root: Path = root, top: Path = top) -> str:
                    text = str(text).replace("\\\\", "\\").replace("\\", "/")
                    top_uri = top.as_uri()
                    for old, new in (
                        (root.as_uri(), "<root-uri>"),
                        (top_uri, "<top-uri>"),
                        (root.as_posix(), "<root>"),
                        (top.as_posix(), "<top>"),
                    ):
                        text = text.replace(old, new)
                    return text

                real = {"folder": store.folder, "export": gremlin_util.export_dir}
                store.folder = lambda root=root: root  # type: ignore[assignment]
                gremlin_util.export_dir = lambda top=top: top / "export"  # type: ignore[assignment]
                backend = rust_install._ProfileHardwareBackend()
                results: list = []
                try:
                    for step in case["ops"]:
                        method, *raw_args = step
                        for a in raw_args:
                            _prepare(a)
                        args = [_arg(a, root, clean) for a in raw_args]
                        results.append(_do(method, args, backend, clean, root, qt))
                finally:
                    store.folder = real["folder"]  # type: ignore[assignment]
                    gremlin_util.export_dir = real["export"]  # type: ignore[assignment]
                entry = {
                    "name": case["name"],
                    "qt": qt,
                    "setup": case["setup"],
                    "ops": case["ops"],
                    "results": results,
                    "tree": _tree(top, qt),
                }
                if qt:
                    look = root / "cache" / "look"
                    entry["look"] = (
                        sorted(
                            f"sha1:{hashlib.sha1(f.read_bytes()).hexdigest()[:16]}:{f.stat().st_size}"
                            for f in look.glob("photo-*.png")
                        )
                        if look.is_dir()
                        else []
                    )
                out.append(entry)
    return out


def main() -> None:
    cases = run()
    text = json.dumps(cases, indent=1, ensure_ascii=False) + "\n"
    code = 0
    if "--check" in sys.argv:
        code = 0 if EXPECTED.read_text(encoding="utf-8") == text else 1
    else:
        EXPECTED.write_text(text, encoding="utf-8")
        print(f"wrote {EXPECTED} ({len(cases)} cases)")
    # No thread may keep the process: leave at once.
    sys.stdout.flush()
    os._exit(code)


if __name__ == "__main__":
    main()
