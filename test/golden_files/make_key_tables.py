# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/key_tables.json: today's keyboard key tables and
lookups (gremlin/keyboard.py), read by native/crates/core/src/keys.rs tests.

The Windows layout calls (MapVirtualKeyExW, ToUnicodeEx, VkKeyScanExW) are
replaced by a small fixed US-style layout stored in the file, so the result
does not depend on the PC. The real Python lookups run (key_from_code,
key_from_name, modifier_keys, Key equality and hash) over an ordered list of
steps; the cache between steps matters, so Rust replays them in order on a
fresh table.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_key_tables.py

Run it with a temporary USERPROFILE; it never calls real Windows layout code.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="key_tables_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import keyboard  # noqa: E402
from gremlin.error import KeyboardError  # noqa: E402

OUT = Path(__file__).with_name("key_tables.json")

ROWS = [
    (0x10, "qwertyuiop"),
    (0x1E, "asdfghjkl"),
    (0x2C, "zxcvbnm"),
]


def build_layout() -> dict:
    scan_to_vk: dict[int, int] = {}
    vk_to_scan: dict[int, int] = {}
    to_unicode: dict[int, str] = {}
    char_to_vk: dict[str, int] = {}
    for first, letters in ROWS:
        for i, ch in enumerate(letters):
            vk = ord(ch.upper())
            scan_to_vk[first + i] = vk
            vk_to_scan[vk] = first + i
            to_unicode[vk] = ch
            char_to_vk[ch] = vk
            char_to_vk[ch.upper()] = 0x100 | vk  # shift state in the high byte
    for i, ch in enumerate("1234567890"):
        vk = ord(ch)
        scan_to_vk[2 + i] = vk
        vk_to_scan[vk] = 2 + i
        to_unicode[vk] = ch
        char_to_vk[ch] = vk
    char_to_vk["!"] = 0x100 | 0x31
    # A character whose key maps to a scan code Windows has no key for.
    char_to_vk["~"] = 0x100 | 0xC0
    vk_to_scan[0xC0] = 0x7E
    scan_to_vk[0x7E] = 0xFF
    return {
        "scan_to_vk": {str(k): v for k, v in sorted(scan_to_vk.items())},
        "vk_to_scan": {str(k): v for k, v in sorted(vk_to_scan.items())},
        "to_unicode": {str(k): v for k, v in sorted(to_unicode.items())},
        "char_to_vk": dict(sorted(char_to_vk.items())),
    }


def install_fake(layout: dict) -> None:
    scan_to_vk = {int(k): v for k, v in layout["scan_to_vk"].items()}
    vk_to_scan = {int(k): v for k, v in layout["vk_to_scan"].items()}
    to_unicode = {int(k): v for k, v in layout["to_unicode"].items()}
    char_to_vk = layout["char_to_vk"]

    def map_virtual_key_ex(value: object, mode: object, _layout: object) -> object:
        if mode == 3:
            return scan_to_vk.get(value, 0)
        assert mode == 4
        return vk_to_scan.get(value, 0)

    def to_unicode_ex(
        vk: object,
        _scan: object,
        _state: object,
        out: object,
        _size: object,
        _flags: object,
        _layout: object,
    ) -> object:
        ch = to_unicode.get(vk)
        if ch is None:
            return 0
        out.value = ch
        return 1

    def vk_key_scan_ex(char: object, _layout: object) -> object:
        value = char_to_vk.get(char)
        if value is None:
            return -1
        return value

    keyboard._get_keyboard_layout = lambda _thread: 0
    keyboard._map_virtual_key_ex = map_virtual_key_ex
    keyboard._to_unicode_ex = to_unicode_ex
    keyboard._vk_key_scan_ex = vk_key_scan_ex


def key_fields(key: keyboard.Key) -> dict:
    return {
        "name": key.name,
        "scan_code": key.scan_code,
        "is_extended": key.is_extended,
        "virtual_code": key.virtual_code,
        "lookup_name": key.lookup_name,
        "hash": hash(key),
    }


def run(step: dict) -> dict:
    try:
        if step["op"] == "code":
            key = keyboard.key_from_code(step["scan_code"], step["is_extended"])
        else:
            key = keyboard.key_from_name(step["name"])
    except KeyboardError as error:
        return {**step, "error": str(error.value)}
    return {**step, "key": key_fields(key)}


def steps() -> list:
    out: list[dict] = []
    # The seed-707209 order bug: a letter by its character first.
    for name in ("a", "A", "s"):
        out.append({"op": "name", "name": name})
    for scan in (0x1E, 0x1F, 0x10, 0x2C, 0x02, 0x0B):
        out.append({"op": "code", "scan_code": scan, "is_extended": False})
    # Static names: case and spaces ignored.
    for name in (
        "F1",
        "f 1",
        "F24",
        "Left Shift",
        "left shift",
        "RIGHT SHIFT",
        "Right Shift",
        "Numpad /",
        "Numpad Enter",
        "NumLock",
        "Print Screen",
        "PageUp",
        "Esc",
        "Space",
        "Apps",
        "Noname",
        "EraseEof",
        "Zoom",
        "np0",
        "npenter",
    ):
        out.append({"op": "name", "name": name})
    # Every static key by code (both extended flags), and codes not in the table.
    for key in sorted(
        {(k.scan_code, k.is_extended) for k in keyboard.g_name_to_key.values()}
    ):
        out.append({"op": "code", "scan_code": key[0], "is_extended": key[1]})
    for scan, ext in (
        (0x1E, True),
        (0x7E, False),
        (0x7F, False),
        (0x7E, True),
        (0x30, False),
        (0x2D, False),
    ):
        out.append({"op": "code", "scan_code": scan, "is_extended": ext})
    # Dynamic names through the layout.
    for name in (
        "1",
        "!",
        "q",
        "Q",
        "m",
        "x",
        "~",
        "é",
        "ab",
        "",
        " ",
        "nosuchkey",
        "1",
        "!",
    ):
        out.append({"op": "name", "name": name})
    return out


def main() -> None:
    layout = build_layout()
    install_fake(layout)
    static = []
    for name, key in keyboard.g_name_to_key.items():
        static.append({"table_name": name, **key_fields(key)})
    results = [run(step) for step in steps()]
    # modifier_keys is read after all the lookups, as the program reads it.
    doc = {
        "layout": layout,
        "static_keys": static,
        "modifier_keys": [k.lookup_name for k in keyboard.modifier_keys()],
        "steps": results,
    }
    body = ",\n".join(
        f" {json.dumps(k)}: {json.dumps(v, allow_nan=False, ensure_ascii=False)}"
        for k, v in doc.items()
    )
    OUT.write_text("{\n" + body + "\n}\n", encoding="utf-8")
    print(f"wrote {OUT} ({len(static)} static keys, {len(results)} steps)")


if __name__ == "__main__":
    main()
