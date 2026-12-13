# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the module store's two Qt picture reads for difference R26
(MOD-PICS): `store.picture_size` (`QImageReader(path).size()`) and
`store.device_photo_key` (`QImageReader(path).text(DEVICE_PHOTO_KEY)`), run on the
real Python store over a temporary module-folder layout. Each case is one file
(pictures of every format Qt writes here, PNG text chunks of all three kinds,
truncated, empty, text and missing files, a picture under the wrong extension) with
the size and the key Python gave, and the format name Qt read it as (the plugin it
needs).

`native/crates/ui/src/qt_picture_probe/testdata/expected.json` is made by the
Python of the commit this file was added in. Run it from the repo root with a
temporary profile folder:

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_qt_probe_expected.py

(`--check` compares a fresh run with the file.) `qt_picture_probe/tests.rs` replays
the cases on the Rust probe. Never run with the real data folder.
"""

from __future__ import annotations

import json
import struct
import sys
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
RUST_COPY = ROOT / "native/crates/ui/src/qt_picture_probe/testdata/expected.json"

KEY = "GremlinBackgroundKey"


def chunk(kind: bytes, body: bytes) -> bytes:
    crc = zlib.crc32(kind + body) & 0xFFFFFFFF
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)


def png_with(width: int, height: int, extra: list[bytes]) -> bytes:
    """A real PNG with the given extra chunks before its pixels."""
    rows = b"".join(
        b"\x00" + bytes((x * 3 + y * 5) % 256 for x in range(width * 3))
        for y in range(height)
    )
    out = b"\x89PNG\r\n\x1a\n"
    out += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    for item in extra:
        out += item
    out += chunk(b"IDAT", zlib.compress(rows))
    return out + chunk(b"IEND", b"")


def qt_file(width: int, height: int, fmt: str) -> bytes | None:
    """The picture Qt writes in this format, or None when Qt has no writer for it."""
    from PySide6 import QtCore, QtGui

    image = QtGui.QImage(width, height, QtGui.QImage.Format.Format_RGB32)
    for y in range(height):
        for x in range(width):
            image.setPixelColor(x, y, QtGui.QColor((x * 40) % 256, (y * 60) % 256, 99))
    buf = QtCore.QBuffer()
    buf.open(QtCore.QIODevice.OpenModeFlag.WriteOnly)
    if not image.save(buf, fmt):
        return None
    return bytes(buf.data())


def gif(width: int, height: int) -> bytes:
    """A one-frame GIF (Qt has no GIF writer); the 1 x 1 one is the well-known whole
    file."""
    size = struct.pack("<HH", width, height)
    return (
        b"GIF89a" + size + b"\x80\x00\x00\x00\x00\x00\xff\xff\xff"
        b"\x21\xf9\x04\x01\x00\x00\x00\x00"
        b"\x2c\x00\x00\x00\x00" + size + b"\x00\x02\x02\x44\x01\x00\x3b"
    )


def tga(width: int, height: int) -> bytes:
    """An uncompressed 24-bit true-colour TGA (Qt cannot write one here)."""
    head = struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, width, height, 24, 0)
    return head + bytes((i * 7) % 256 for i in range(width * height * 3))


def ico(width: int, height: int) -> bytes:
    """A one-image 32-bit ICO (Qt's own ICO writer leaves unset bytes, so its file
    differs from run to run)."""
    pixels = bytes((i * 11) % 256 for i in range(width * height * 4))
    mask = bytes(((width + 31) // 32) * 4 * height)
    dib = struct.pack(
        "<IiiHHIIiiII", 40, width, height * 2, 1, 32, 0, len(pixels), 0, 0, 0, 0
    )
    body = dib + pixels + mask
    entry = struct.pack("<BBBBHHII", width, height, 0, 0, 1, 32, len(body), 22)
    return struct.pack("<HHH", 0, 1, 1) + entry + body


def cases_data() -> list[tuple[str, bytes | None]]:
    text = "abc123-key"
    data: list[tuple[str, bytes | None]] = [
        ("png", qt_file(7, 5, "PNG")),
        ("jpg", qt_file(9, 6, "JPG")),
        ("bmp", qt_file(4, 3, "BMP")),
        ("gif", gif(1, 1)),
        ("gif_5x3", gif(5, 3)),
        ("ico", ico(12, 7)),
        ("webp", qt_file(8, 4, "WEBP")),
        ("tif", qt_file(5, 4, "TIFF")),
        ("tga", tga(6, 3)),
        ("ppm", qt_file(5, 2, "PPM")),
        ("xbm", qt_file(8, 4, "XBM")),
        ("xpm", qt_file(3, 3, "XPM")),
        ("wbmp", qt_file(8, 8, "WBMP")),
        ("icns", qt_file(16, 16, "ICNS")),
        (
            "png_text",
            png_with(11, 4, [chunk(b"tEXt", KEY.encode() + b"\0" + text.encode())]),
        ),
        (
            "png_text_latin1",
            png_with(
                3,
                3,
                [chunk(b"tEXt", KEY.encode() + b"\0" + "caf\xe9".encode("latin-1"))],
            ),
        ),
        (
            "png_ztxt",
            png_with(
                6,
                2,
                [chunk(b"zTXt", KEY.encode() + b"\0\0" + zlib.compress(text.encode()))],
            ),
        ),
        (
            "png_itxt",
            png_with(
                2,
                6,
                [chunk(b"iTXt", KEY.encode() + b"\0\0\0\0\0" + "caf\u00e9".encode())],
            ),
        ),
        (
            "png_itxt_compressed",
            png_with(
                4,
                4,
                [
                    chunk(
                        b"iTXt",
                        KEY.encode() + b"\0\x01\0\0\0" + zlib.compress(text.encode()),
                    )
                ],
            ),
        ),
        (
            "png_other_key",
            png_with(5, 5, [chunk(b"tEXt", b"Other\0" + text.encode())]),
        ),
        (
            "png_text_after_pixels",
            None,  # filled below: the text chunk follows the pixel data
        ),
    ]
    late = png_with(5, 3, [])
    late = late[:-12] + chunk(b"tEXt", KEY.encode() + b"\0late") + late[-12:]
    data[-1] = ("png_text_after_pixels", late)
    whole = png_with(13, 8, [])
    data += [
        ("png_truncated_in_header", whole[:20]),
        ("png_truncated_in_pixels", whole[: len(whole) // 2]),
        (
            "png_zero_width",
            png_with(1, 1, [])[:16]
            + struct.pack(">II", 0, 5)
            + png_with(1, 1, [])[24:],
        ),
        ("empty", b""),
        ("text", b"this is not a picture\n"),
        (
            "svg",
            b'<svg xmlns="http://www.w3.org/2000/svg" width="30" height="20">'
            b'<rect width="30" height="20" fill="red"/></svg>',
        ),
    ]
    jpg = qt_file(9, 6, "JPG")
    if jpg is not None:
        data.append(("jpg_truncated", jpg[:12]))
    png = qt_file(7, 5, "PNG")
    if png is not None:
        data.append(("png_as_jpg", png))
    return data


def run() -> list[dict]:
    from PySide6 import QtGui

    from gremlin.modules import store

    formats = sorted(
        bytes(f).decode().lower() for f in QtGui.QImageReader.supportedImageFormats()
    )
    cases: list[dict] = []
    with tempfile.TemporaryDirectory() as tmp:
        for index, (name, body) in enumerate(cases_data()):
            if body is None:
                cases.append({"name": name, "written": False})
                continue
            folder = Path(tmp) / f"d{index}"
            pictures = folder / store.PICTURES
            pictures.mkdir(parents=True)
            ref = "picture.jpg" if name == "png_as_jpg" else "picture.png"
            (pictures / ref).write_bytes(body)
            (pictures / store.DEVICE_PHOTO).write_bytes(body)
            width, height = store.picture_size(folder, ref)
            reader = QtGui.QImageReader(str(pictures / ref))
            reader_format = bytes(reader.format()).decode().lower()
            del reader  # releases the file
            cases.append(
                {
                    "name": name,
                    "written": True,
                    "ref": ref,
                    "hex": body.hex(),
                    "format": reader_format,
                    "size": [width, height],
                    "key": store.device_photo_key(folder),
                }
            )
        # A picture nobody wrote: Python never asks Qt (no file), the probe answers
        # "none".
        missing = Path(tmp) / "none"
        cases.append(
            {
                "name": "missing",
                "written": False,
                "size": list(store.picture_size(missing, "gone.png")),
                "key": store.device_photo_key(missing),
            }
        )
    return [{"formats": formats}, *cases]


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    cases = run()
    text = json.dumps(cases, indent=1, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        sys.exit(0 if RUST_COPY.read_text(encoding="utf-8") == text else 1)
    RUST_COPY.parent.mkdir(parents=True, exist_ok=True)
    RUST_COPY.write_text(text, encoding="utf-8")
    print(f"wrote {RUST_COPY} ({len(cases) - 1} cases)")


if __name__ == "__main__":
    main()
