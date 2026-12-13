# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E402, E501, ANN001, ANN202

"""Golden record of the device database in `gremlin/input_cache.py` (`DeviceDatabase`,
`DeviceMapping`, `layout_of`) for core::device_database (DEV-DB, 2026-12-12).

Loads databases (the real `device_db.json` and made-up ones, valid and not) through the
Python class, then asks `get_mapping` for every device in the file and for unknown ones,
and the shown name of every input in every Options > Input names mode. Records what the
class answers, the system log lines it wrote, and `layout_of` over made-up device
summaries. `core/src/device_database/tests.rs` replays the file.

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_device_database_expected.py

Never run with the real data folder (the run sets a temporary one).
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "device_database_expected.json"

os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="device_database_")
os.environ["GREMLIN_TESTS"] = "1"
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook  # noqa: I001

gremlin.windows_event_hook.enabled = False

from gremlin import common, input_cache, types, util  # noqa: I001

MODES = ["Numerical", "Numerical and Label", "Label", "Other", None]


def _db(devices, mapping, revision=1):
    return json.dumps({"revision": revision, "devices": devices, "mapping": mapping})


def _dev(vid, pid, mapping="m", name="N"):
    return {"vendor_id": vid, "product_id": pid, "name": name, "mapping": mapping}


# (name, text or None for no file)
def _cases() -> list[tuple[str, str | None]]:
    real = (ROOT / "device_db.json").read_text(encoding="utf-8")
    ok_map = {
        "Axis 1": "Throttle",
        "Axis 8": "  padded  ",
        "Button 1": "Trigger",
        "Button 10": "",
        "Button 11": "   ",
        "Button 12": "Ünïcode ✈",
        "Hat 1": "POV",
        "Hat 4": "Last",
    }
    return [
        ("real device_db.json", real),
        ("no file", None),
        (
            "small valid",
            _db([_dev(1, 2), _dev(3, 4, "other")], {"m": ok_map, "other": {}}),
        ),
        (
            "first device wins, missing mapping stops the search",
            _db(
                [
                    _dev(1, 2, "gone"),
                    _dev(1, 2, "m"),
                    _dev(5, 6, "m"),
                    _dev(5, 6, "gone"),
                ],
                {"m": {"Button 1": "One"}},
            ),
        ),
        (
            "float ids and revision",
            _db([_dev(16536.0, 48902.0)], {"m": {"Button 2": "Two"}}, revision=2.0),
        ),
        (
            "key forms the pattern lets through",
            _db(
                [_dev(1, 2)],
                {
                    "m": {
                        "Axis 1\n": "newline axis",
                        "Button 3\n": "newline button",
                        "Button 2\u0663": "twenty-three arabic",
                        "Button 1\u0660": "ten arabic",
                        "Hat 2": "hat two",
                        "Button 3": "plain three",
                    }
                },
            ),
        ),
        (
            "duplicate json keys, last value wins",
            '{"revision":1,"devices":[{"vendor_id":1,"product_id":2,"name":"a","mapping":"m"}],'
            '"mapping":{"m":{"Button 1":"first","Button 1":"second"},"m":{"Button 1":"third"}}}',
        ),
        (
            "empty lists are valid",
            _db([], {}),
        ),
        ("not json", "this is not json"),
        ("empty file", ""),
        ("json list", "[]"),
        ("json number", "5"),
        ("utf-8 bom", "\ufeff" + _db([_dev(1, 2)], {"m": {"Button 1": "x"}})),
        ("trailing text", _db([], {}) + " x"),
        ("missing revision", json.dumps({"devices": [], "mapping": {}})),
        ("missing devices", json.dumps({"revision": 1, "mapping": {}})),
        ("missing mapping", json.dumps({"revision": 1, "devices": []})),
        (
            "extra top-level property",
            json.dumps({"revision": 1, "devices": [], "mapping": {}, "x": 1}),
        ),
        ("revision text", _db([], {}, revision="1")),
        ("revision true", _db([], {}, revision=True)),
        ("revision fraction", _db([], {}, revision=1.5)),
        ("device vendor text", _db([_dev("1", 2)], {"m": {}})),
        ("device vendor true", _db([_dev(True, 2)], {"m": {}})),
        ("device pid fraction", _db([_dev(1, 2.5)], {"m": {}})),
        ("device name empty", _db([_dev(1, 2, name="")], {"m": {}})),
        ("device mapping empty", _db([_dev(1, 2, mapping="")], {"m": {}})),
        ("device name number", _db([_dev(1, 2, name=5)], {"m": {}})),
        (
            "device extra property",
            _db([{**_dev(1, 2), "extra": 1}], {"m": {}}),
        ),
        (
            "device missing property",
            _db([{"vendor_id": 1, "product_id": 2, "name": "n"}], {"m": {}}),
        ),
        ("device not an object", _db([5], {"m": {}})),
        (
            "devices not a list",
            json.dumps({"revision": 1, "devices": {}, "mapping": {}}),
        ),
        (
            "mapping not an object",
            json.dumps({"revision": 1, "devices": [], "mapping": []}),
        ),
        ("mapping entry not an object", _db([], {"m": []})),
        ("mapping value number", _db([], {"m": {"Button 1": 5}})),
        ("mapping value null", _db([], {"m": {"Button 1": None}})),
        ("axis 0", _db([], {"m": {"Axis 0": "x"}})),
        ("axis 9", _db([], {"m": {"Axis 9": "x"}})),
        ("axis 10", _db([], {"m": {"Axis 10": "x"}})),
        ("button 0", _db([], {"m": {"Button 0": "x"}})),
        ("button 01", _db([], {"m": {"Button 01": "x"}})),
        ("hat 0", _db([], {"m": {"Hat 0": "x"}})),
        ("hat 5", _db([], {"m": {"Hat 5": "x"}})),
        ("lower-case key", _db([], {"m": {"axis 1": "x"}})),
        ("two spaces", _db([], {"m": {"Axis  1": "x"}})),
        ("key with trailing space", _db([], {"m": {"Axis 1 ": "x"}})),
        ("key with two newlines", _db([], {"m": {"Axis 1\n\n": "x"}})),
        ("key kind unknown", _db([], {"m": {"Switch 1": "x"}})),
        (
            "one bad key spoils the file",
            _db([_dev(1, 2)], {"m": {"Button 1": "ok", "Axis 0": "bad"}}),
        ),
    ]


def _identifiers(db: input_cache.DeviceDatabase) -> list[tuple[types.InputType, int]]:
    top = 0
    for mapping in db._device_db["mapping"].values():
        for kind, index in mapping:
            if kind == types.InputType.JoystickButton:
                top = max(top, index)
    top = min(top + 2, 66)
    return (
        [(types.InputType.JoystickAxis, i) for i in range(0, 10)]
        + [(types.InputType.JoystickButton, i) for i in range(0, top + 1)]
        + [(types.InputType.JoystickHat, i) for i in range(0, 6)]
    )


class _Config:
    mode: object = None

    def value(self, *_args: object) -> object:
        return _Config.mode


class _Lines(logging.Handler):
    def __init__(self) -> None:
        super().__init__()
        self.lines: list[list[str]] = []

    def emit(self, record: logging.LogRecord) -> None:
        self.lines.append([record.levelname, record.getMessage()])


def _record_case(name: str, text: str | None) -> dict:
    handler = _Lines()
    system = logging.getLogger("system")
    system.addHandler(handler)
    old_level = system.level
    system.setLevel(logging.DEBUG)
    try:
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "device_db.json"
            if text is not None:
                path.write_bytes(text.encode("utf-8", "surrogatepass"))
            common.SingletonMetaclass._instances.pop(input_cache.DeviceDatabase, None)
            with mock.patch.object(util, "resource_path", lambda _name: str(path)):
                db = input_cache.DeviceDatabase()
            # Only the level and the fixed start of an error line are kept: the rest is the
            # JSON or schema library's own text and the temporary file's path.
            load_lines = [
                [
                    level,
                    text.split(str(path))[0] + "{path}" + text.split(str(path))[1][:2],
                ]
                for level, text in handler.lines
            ]
            handler.lines.clear()
            loaded = text is not None and not load_lines
            queries = []
            seen = []
            for dev in db._device_db["devices"]:
                pair = (dev["vendor_id"], dev["product_id"])
                if pair not in seen:
                    seen.append(pair)
            wanted = [(int(v), int(p)) for v, p in seen]
            wanted += [(0, 0), (1, 2), (16536, 1), (65535, 65535)]
            if seen:
                wanted.append((int(seen[0][1]), int(seen[0][0])))
            done = []
            for vid, pid in wanted:
                if (vid, pid) in done:
                    continue
                done.append((vid, pid))
                with mock.patch.object(input_cache, "Configuration", _Config):
                    dev = SimpleNamespace(vendor_id=vid, product_id=pid)
                    mapping = db.get_mapping(dev)
                    warnings = [list(x) for x in handler.lines]
                    handler.lines.clear()
                    rows = None
                    if mapping is not None:
                        rows = []
                        for ident in _identifiers(db):
                            names = []
                            for mode in MODES:
                                _Config.mode = mode
                                names.append(mapping.input_name(ident))
                            rows.append(
                                [types.InputType.to_string(ident[0]), ident[1], names]
                            )
                queries.append(
                    {
                        "vendor_id": vid,
                        "product_id": pid,
                        "found": mapping is not None,
                        "log": warnings,
                        "rows": rows,
                    }
                )
            return {
                "name": name,
                "text": text,
                "loaded": loaded,
                "load_log": load_lines,
                "queries": queries,
            }
    finally:
        system.removeHandler(handler)
        system.setLevel(old_level)


def _layouts() -> list[dict]:
    def info(count, indexes, buttons, hats):
        entries = [SimpleNamespace(axis_index=i) for i in indexes]
        return SimpleNamespace(
            axis_count=count, axis_map=entries, button_count=buttons, hat_count=hats
        )

    cases = [
        (0, [0] * 8, 0, 0),
        (3, [1, 2, 3, 0, 0, 0, 0, 0], 12, 1),
        (8, [8, 7, 6, 5, 4, 3, 2, 1], 128, 4),
        (4, [2, 4, 6, 8, 0, 0, 0, 0], 0, 0),
        (9, [1, 2, 3, 4, 5, 6, 7, 8], 1, 1),
        (-1, [1, 2, 3, 4, 5, 6, 7, 8], 1, 1),
    ]
    result = []
    for count, indexes, buttons, hats in cases:
        try:
            axes, b, h = input_cache.layout_of(info(count, indexes, buttons, hats))
            answer = [list(axes), b, h]
        except IndexError:
            answer = None
        result.append(
            {
                "axis_count": count,
                "axis_map": indexes,
                "buttons": buttons,
                "hats": hats,
                "layout": answer,
            }
        )
    return result


def main() -> None:
    out = {
        "databases": [_record_case(name, text) for name, text in _cases()],
        "layouts": _layouts(),
    }
    target = (
        Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else EXPECTED
    )
    target.write_text(
        json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {target}")
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
