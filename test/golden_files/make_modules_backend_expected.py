# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the Modules page's backend for stage J2-W9A
(`native/crates/ui/src/backends/modules.rs`: `RustModulesBackend`).

Each case sets up a modules folder with real PNG files, runs calls of the Python
program's own page backend (`gremlin.ui.rust_install._ModulesBackend` over
`gremlin.ui.module_model` and `gremlin.modules.store`) and records each result, the
events in order (the live debug log's trace lines, the `Persist ...` lines, History's
calls, the log lines, the refused-save dialog) and the folder's files afterwards (text
as text, pictures as a SHA-1 and size). Small tables are added: CPython's set order of
int lists (`set_order`), the `OSError` classes of Windows errors, `Path.as_uri()`, and
`set_device_photo`, `shown_photo_ref`, `fit_in_box`, `device_image_name` of the store.

`modules_backend_expected.json` is made by the Python of the commit this file was
added in. Run it from the repo root with a temporary profile folder and the built
extension (`python tools/build_ui.py --debug`; `module_apply_claim` and
`module_apply_view` are its):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_modules_backend_expected.py

(`--check` compares a fresh run with the golden file). The Rust test data copy is
written too: `native/crates/ui/src/backends/modules/testdata/expected.json`. Never run
with the real data folder.
"""

from __future__ import annotations

import base64
import contextlib
import json
import logging
import os
import re
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import make_module_pictures_expected as pics  # noqa: E402

EXPECTED = HERE / "modules_backend_expected.json"
RUST_COPY = ROOT / "native/crates/ui/src/backends/modules/testdata/expected.json"

blob = pics.blob
stick = pics.stick
image_node = pics.image_node

GUID_A, GUID_B = pics.GUID_A, pics.GUID_B
KEY_A, KEY_B = pics.KEY_A, pics.KEY_B
A = ("Stick A", GUID_A)
B = ("Stick B", GUID_B)
LOGICAL = "F0AF472F-8E17-493B-A1EB-7333EE8543F2"
PIC1, PIC2, PIC3 = blob(4, 3, 1), blob(4, 3, 2), blob(6, 2, 3)
PIC_BG = blob(8, 5, 4)

CLAIM = {
    "buttons": [1, 2, 3],
    "axes": [1],
    "hats": [],
    "friendly": {"button:1": "Fire", "axis:1": "Pitch"},
}


def logical_files(**extra: Any) -> dict:  # noqa: ANN401
    """The Logical Device's folder."""
    files = {
        "Logical Device/device.json": pics.id_doc(LOGICAL.lower(), "Logical Device"),
        "Logical Device/module.json": pics.module(
            "Logical Device", LOGICAL.lower(), **extra
        ),
    }
    return files


def claim_input(**extra: Any) -> dict:  # noqa: ANN401
    base = {
        "buttons": [1, 2],
        "axes": [1, 2],
        "hats": [1],
        "keys": [],
        "edited": [["button:1", "Trigger"]],
        "claimed_keys": ["button:1", "axis:1", "axis:2", "hat:1"],
    }
    base.update(extra)
    return base


def claim_args(name: str, guid: str, folder: str, **extra: Any) -> dict:  # noqa: ANN401
    args = {
        "name": name,
        "guid": guid,
        "path": "{ROOT}/" + folder + "/module.json",
        "photo": "",
        "remove_image": False,
        "direction": "source",
        "keyboard": False,
        "input": claim_input(),
    }
    args.update(extra)
    return args


def row(slug: str, name: str, raw: str, guid: str, direction: str = "source") -> dict:
    return {
        "slug": slug,
        "name": name,
        "raw_name": raw,
        "guid": guid,
        "direction": direction,
    }


CASES: list[dict[str, Any]] = [
    {
        "name": "card_reads",
        "setup": {
            **stick("Stick A", KEY_A, claim=CLAIM, boundName="Old Name"),
            **stick("Stick B", KEY_B, deviceImage="pictures/device-image.png"),
            "Stick C/device.json": pics.id_doc(
                "cccccccc-0000-4000-8000-000000000003", "Stick C"
            ),
            "Stick C/module.json": "{ not json",
            "name-only/device.json": pics.id_doc("name:vjoy_1", "vJoy 1"),
            "name-only/module.json": pics.module("vJoy 1", "", direction="dest"),
        },
        "ops": [
            ["card_key", "Stick A"],
            ["card_key", ""],
            ["card_key", "  "],
            ["card_key", "\u00c4\u00d6 Stick (2)"],
            ["card_key", "vJoy 1"],
            ["module_exists", *A],
            ["module_exists", "Stick Z", "{ZZZZZZZZ-0000-4000-8000-00000000000F}"],
            ["module_exists", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["module_damage", *A],
            ["module_damage", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["module_damage", "Stick Z", ""],
            ["claimed_counts", *A],
            ["claimed_counts", *B],
            ["claimed_counts", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["claimed_counts", "Stick Z", ""],
            ["old_card_key", GUID_A],
            ["old_card_key", KEY_B.upper()],
            ["old_card_key", "{DDDDDDDD-0000-4000-8000-00000000000D}"],
            ["old_card_key", ""],
            ["old_card_key", "name:vjoy_1"],
            ["old_card_key", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["read_doc", *A],
            ["read_doc", "Stick Z", ""],
            ["read_doc", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["open_module", *A],
            ["open_module", "Stick Z", ""],
            ["open_module", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["module_stamp", *A, "size"],
            ["module_stamp", "Stick Z", "", "size"],
        ],
    },
    {
        "name": "has_image_rules",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                pics={"device-image.png": PIC1},
                deviceImage="pictures/device-image.png",
            ),
            **stick("Stick B", KEY_B, deviceImage="pictures/gone.png"),
            **stick(
                "Stick C",
                "cccccccc-0000-4000-8000-000000000003",
                pics={"old.png": PIC2},
                deviceImage="Stick C/old.png",
            ),
            **stick("Stick D", "dddddddd-0000-4000-8000-000000000004"),
        },
        "ops": [
            ["has_image", row("stick_a", "Stick A", "Stick A", GUID_A)],
            ["has_image", row("stick_a", "Stick A", "", GUID_A)],
            ["has_image", row("stick_a", "Shown", "Stick A", GUID_A)],
            ["has_image", row("stick_a", "Stick A", "Stick A", GUID_A, "dest")],
            ["has_image", row("logical", "Stick A", "Stick A", GUID_A)],
            ["has_image", row("stick_b", "Stick B", "Stick B", GUID_B)],
            [
                "has_image",
                row(
                    "stick_c",
                    "Stick C",
                    "Stick C",
                    "{CCCCCCCC-0000-4000-8000-000000000003}",
                ),
            ],
            [
                "has_image",
                row(
                    "stick_d",
                    "Stick D",
                    "Stick D",
                    "{DDDDDDDD-0000-4000-8000-000000000004}",
                ),
            ],
            ["has_image", row("stick_z", "Stick Z", "Stick Z", "")],
        ],
    },
    {
        "name": "image_state_reads",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                pics={"device-image.png": PIC1},
                deviceImage="pictures/device-image.png",
            ),
            **stick("Stick B", KEY_B, deviceImage="pictures/gone.png"),
            **stick(
                "Stick C",
                "cccccccc-0000-4000-8000-000000000003",
                pics={"old.jpg": PIC2},
                deviceImage="Stick C/old.jpg",
            ),
        },
        "ops": [
            ["image_state", *A],
            ["image_state", *B],
            ["image_state", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            ["image_state", "Stick Z", ""],
        ],
    },
    {
        "name": "put_image_state_undo",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                pics={"device-image.png": PIC1},
                deviceImage="pictures/device-image.png",
            ),
            **stick("Stick B", KEY_B, pics={"device-image.png": PIC2}),
        },
        "ops": [
            # Undo of a Remove Image: the key and the file come back.
            ["remove_device_image", *A],
            [
                "put_image_state",
                {
                    "name": "Stick A",
                    "guid": GUID_A,
                    "ref": "pictures/device-image.png",
                    "files": {"device-image.png": PIC1},
                },
            ],
            # The same state again: nothing to write.
            [
                "put_image_state",
                {
                    "name": "Stick A",
                    "guid": GUID_A,
                    "ref": "pictures/device-image.png",
                    "files": {"device-image.png": PIC1},
                },
            ],
            # Undo of an Add Image: no image state; the old file goes.
            [
                "put_image_state",
                {"name": "Stick A", "guid": GUID_A, "ref": "", "files": {}},
            ],
            # A new image on a device that had none.
            [
                "put_image_state",
                {
                    "name": "Stick B",
                    "guid": GUID_B,
                    "ref": "pictures/device-image.png",
                    "files": {"device-image.png": PIC2},
                },
            ],
            # A device with no folder yet.
            [
                "put_image_state",
                {
                    "name": "Stick N",
                    "guid": "",
                    "ref": "pictures/device-image.png",
                    "files": {"device-image.png": PIC3},
                },
            ],
        ],
    },
    {
        "name": "put_image_state_keeps_a_named_picture",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[image_node("pictures/shared.png")],
            pics={"shared.png": PIC1, "device-image.png": PIC2},
            deviceImage="pictures/shared.png",
        ),
        "ops": [
            [
                "put_image_state",
                {
                    "name": "Stick A",
                    "guid": GUID_A,
                    "ref": "pictures/device-image.png",
                    "files": {},
                },
            ],
        ],
    },
    {
        "name": "card_image_set_and_remove",
        "setup": {
            **stick(
                "Stick A", KEY_A, pics={"old.png": PIC3}, deviceImage="pictures/old.png"
            ),
            **stick("Stick B", KEY_B),
            "vjoy-1/device.json": pics.id_doc("name:vjoy_1", "vJoy 1"),
            "vjoy-1/module.json": pics.module("vJoy 1", "", direction="dest"),
            **logical_files(),
            "Stick D/device.json": pics.id_doc(
                "dddddddd-0000-4000-8000-000000000004", "Stick D"
            ),
            "Stick D/module.json": "[1, 2",
            "ext/pic.png": PIC1,
            "ext/pic2.jpg": PIC2,
            "ext/same.png": PIC1,
            "ext/note.txt": "text",
        },
        "ops": [
            ["local_file", "{EXT}/pic.png"],
            ["local_file", "file:///{EXT}/pic.png"],
            ["local_file", "{EXT}/missing.png"],
            ["local_file", ""],
            ["local_file", "  "],
            ["local_file", "{EXT}"],
            ["set_device_image", *A, "{EXT}/pic.png"],
            ["set_device_image", *A, "{EXT}/pic2.jpg"],
            ["set_device_image", *B, "file:///{EXT}/pic.png"],
            ["set_device_image", *B, "{EXT}/same.png"],
            ["set_device_image", *B, "{EXT}/missing.png"],
            ["set_device_image", "vJoy 1", "", "{EXT}/pic.png"],
            ["set_device_image", "Logical Device", LOGICAL, "{EXT}/pic.png"],
            [
                "set_device_image",
                "Stick D",
                "{DDDDDDDD-0000-4000-8000-000000000004}",
                "{EXT}/pic.png",
            ],
            ["set_device_image", "Stick N", "", "{EXT}/note.txt"],
            ["remove_device_image", *A],
            ["remove_device_image", *A],
            ["remove_device_image", "Stick Z", ""],
            [
                "remove_device_image",
                "Stick D",
                "{DDDDDDDD-0000-4000-8000-000000000004}",
            ],
            ["remove_device_image", *B],
        ],
    },
    {
        "name": "logical_picture_round_trip",
        "setup": {**logical_files(), "ext/pic.png": PIC1, "ext/pic2.jpg": PIC2},
        "ops": [
            ["logical_damaged"],
            ["logical_has_photo"],
            ["logical_picture"],
            ["set_logical_image", "{EXT}/pic.png"],
            ["logical_has_photo"],
            ["logical_picture"],
            ["set_logical_image", "{EXT}/pic2.jpg"],
            ["logical_picture"],
            ["set_logical_image", "{EXT}/missing.png"],
            ["remove_logical_image"],
            ["logical_has_photo"],
            ["logical_picture"],
            ["remove_logical_image"],
        ],
    },
    {
        "name": "logical_picture_undo",
        "setup": {**logical_files(), "ext/pic.png": PIC1, "ext/pic2.jpg": PIC2},
        "ops": [
            ["set_logical_image", "{EXT}/pic.png"],
            ["keep", "logical_picture", "shot"],
            ["remove_logical_image"],
            ["put_logical_picture", {"$keep": "shot"}],
            ["logical_picture"],
            ["set_logical_image", "{EXT}/pic2.jpg"],
            ["put_logical_picture", {"$keep": "shot"}],
            ["logical_picture"],
            ["put_logical_picture", {"files": {}, "node": None, "index": 0}],
            ["logical_picture"],
            ["put_logical_picture", {"$keep": "shot"}],
            ["logical_picture"],
        ],
    },
    {
        "name": "logical_file_damaged",
        "setup": {
            "Logical Device/device.json": pics.id_doc(
                LOGICAL.lower(), "Logical Device"
            ),
            "Logical Device/module.json": "{ no",
            "ext/pic.png": PIC1,
        },
        "ops": [
            ["logical_damaged"],
            ["set_logical_image", "{EXT}/pic.png"],
            ["logical_picture"],
            ["logical_has_photo"],
        ],
    },
    {
        "name": "output_configuration_view",
        "setup": {
            **stick("Stick A", KEY_A, view={"layout": "x"}),
            "Stick C/device.json": pics.id_doc(
                "cccccccc-0000-4000-8000-000000000003", "Stick C"
            ),
            "Stick C/module.json": "{ no",
        },
        "ops": [
            ["view_doc", *A],
            ["view_doc", "Stick Z", ""],
            ["view_doc", "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}"],
            [
                "save_view",
                *A,
                json.dumps({"layout": "grid", "padAX": 3, "meters": [1, 2]}),
            ],
            ["save_view", "vJoy 3", "", json.dumps({"layout": "list"})],
            [
                "save_view",
                "vJoy 3",
                "",
                json.dumps({"layout": "wide", "colorLive": "#ff0000"}),
            ],
            [
                "save_view",
                "Stick C",
                "{CCCCCCCC-0000-4000-8000-000000000003}",
                json.dumps({"layout": "grid"}),
            ],
            ["save_view", *B, "{}"],
            ["view_doc", "vJoy 3", ""],
        ],
    },
    {
        "name": "claim_saves",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                pics={"device-image.png": PIC1},
                deviceImage="pictures/device-image.png",
            ),
            **stick("Stick B", KEY_B, claim=CLAIM),
            "vjoy-1/device.json": pics.id_doc("name:vjoy_1", "vJoy 1"),
            "vjoy-1/module.json": pics.module("vJoy 1", "", direction="dest"),
            "Stick C/device.json": pics.id_doc(
                "cccccccc-0000-4000-8000-000000000003", "Stick C"
            ),
            "Stick C/module.json": "{ no",
            "ext/pic.png": PIC2,
        },
        "ops": [
            ["claim_path", *A],
            ["claim_path", "Stick N", ""],
            ["write_claim", claim_args("Stick A", GUID_A, "Stick A")],
            [
                "write_claim",
                claim_args("Stick B", GUID_B, "Stick B", remove_image=True),
            ],
            [
                "write_claim",
                claim_args("Stick A", GUID_A, "Stick A", remove_image=True),
            ],
            [
                "write_claim",
                claim_args(
                    "Stick N",
                    "",
                    "Stick N",
                    input=claim_input(buttons=[4], axes=[], hats=[]),
                ),
            ],
            [
                "write_claim",
                claim_args(
                    "vJoy 1", "", "vjoy-1", direction="dest", photo="pictures/photo.png"
                ),
            ],
            [
                "write_claim",
                claim_args(
                    "Stick C", "{CCCCCCCC-0000-4000-8000-000000000003}", "Stick C"
                ),
            ],
            ["read_doc", *B],
        ],
    },
    {
        "name": "claim_save_through_an_open_edit",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                pics={"device-image.png": PIC1},
                deviceImage="pictures/device-image.png",
            ),
            "ext/pic.png": PIC2,
        },
        "ops": [
            ["begin_edit", *A],
            ["stage", *A, "{EXT}/pic.png", "photo.png"],
            [
                "write_claim",
                claim_args("Stick A", GUID_A, "Stick A", photo="pictures/photo.png"),
            ],
            ["write_claim", claim_args("Stick A", GUID_A, "Stick A")],
        ],
    },
    {
        "name": "store_slots",
        "setup": {
            **stick("Stick A", KEY_A),
            "Stick A/imported/old.json": "{}",
            **stick("Stick B", KEY_B),
            **stick("Stick D", "dddddddd-0000-4000-8000-000000000004"),
        },
        "ops": [
            ["store_call", "module_file_for", "Stick A", GUID_A],
            ["store_call", "module_file_for", "Stick N", ""],
            ["store_call", "id_key", "Stick A", GUID_A],
            ["store_call", "id_key", "vJoy 2", ""],
            ["store_call", "maps_folder_url"],
            ["store_call", "imported_folder_url", "", ""],
            ["store_call", "imported_folder_url", "Stick A", GUID_A],
            ["store_call", "imported_folder_url", "Stick B", GUID_B],
            ["store_call", "imported_folder_url", "Stick N", ""],
            ["store_call", "module_file_exists", "Stick A", GUID_A],
            ["store_call", "module_file_exists", "Stick N", ""],
        ],
    },
]

# CPython's set order of int lists.
SET_ORDER_LISTS: list[list[int]] = [
    [],
    [5],
    [3, 1, 2],
    [8, 16, 24, 32, 40],
    [1, 1, 1, 2, 2],
    [0x10000 | n for n in (30, 28, 1, 75, 54)],
    [30, 28, 1, 75, 54, 29, 31, 73, 74, 0x10000 | 77, 0x10000 | 78],
    list(range(40, 0, -1)),
    [7 * n for n in range(25)],
    [-1, -2, 5, -9, 0],
    [2**40 + 3, 2**33, 7, 2**61 - 2, 2**61, 2**61 + 5, 12345678901234],
    [(n * 2654435761) % 100003 for n in range(300)],
    [n * 8 for n in range(60)],
]

# Windows error numbers.
WIN_ERRORS = [2, 3, 5, 32, 80, 123, 183, 267]
URI_PATHS = [
    "C:\\Users\\Someone\\Documents\\modules",
    "C:\\Users\\Some One\\Gremlin Platforms\\modules\\Stick A\\imported",
    "D:\\x\\\u00e9t\u00e9 \u00fc\\a+b#c&d",
    "\\\\server\\share\\a b\\c",
]


class _Lines(logging.Handler):
    def __init__(self, sink: list, clean: Any) -> None:  # noqa: ANN401
        super().__init__(logging.DEBUG)
        self.sink = sink
        self.clean = clean

    def emit(self, record: logging.LogRecord) -> None:
        text = record.getMessage()
        if "No parameter with key" in text:
            return  # History reading a setting no test registers: not the store's
        if record.levelname == "ERROR" and ("module.json: " in text):
            return  # ModuleFileDamaged logs itself; Rust's has no hook for it
        self.sink.append(["log", record.levelname, self.clean(text)])


def _b64(files: dict) -> dict:
    return {
        name: base64.b64encode(bytes.fromhex(data["hex"])).decode("ascii")
        for name, data in files.items()
    }


def _fill(value: Any, **names: str) -> Any:  # noqa: ANN401
    if isinstance(value, str):
        for key, text in names.items():
            value = value.replace("{" + key + "}", text)
        return value
    if isinstance(value, list):
        return [_fill(v, **names) for v in value]
    if isinstance(value, dict):
        return {k: _fill(v, **names) for k, v in value.items()}
    return value


def run_cases() -> list[dict[str, Any]]:
    from gremlin import activity_log, history_modules, logical_device_file
    from gremlin.modules import module_file as module_file_io
    from gremlin.modules import registry, store
    from gremlin.ui import hardware_profile, rust_install
    from gremlin.ui import module_model as mm

    out: list[dict[str, Any]] = []
    for case in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            top = Path(tmp).resolve()
            root = top / "modules"
            ext = top / "ext"
            root.mkdir()
            ext.mkdir()
            names = {"EXT": ext.as_posix(), "ROOT": root.as_posix()}
            setup = _fill(case["setup"], **names)
            pics._put_files(
                top, {k: v for k, v in setup.items() if k.startswith("ext/")}
            )
            pics._put_files(
                root, {k: v for k, v in setup.items() if not k.startswith("ext/")}
            )
            ops = _fill(case["ops"], **names)

            def clean(text: str, root: Path = root, top: Path = top) -> str:
                # A path as str(), as repr() writes it (doubled backslashes), as posix.
                text = str(text)
                for path, tag in ((root, "<root>"), (top / "ext", "<ext>")):
                    for form in (
                        str(path).replace("\\", "\\\\"),
                        str(path),
                        path.as_posix(),
                    ):
                        text = text.replace(form, tag)
                return text.replace("\\", "/")

            events: list = []
            real = {
                "folder": store.folder,
                "trace": registry.trace,
                "dirs": store._dirs_changed,
                "saved": store._saved,
                "reload": store._reload_internal,
                "refused": module_file_io.report_refused,
                "before": history_modules.before_change,
                "note": history_modules.note_write,
                "deleting": history_modules.deleting,
                "al_trace": activity_log.trace,
                "mm_trace": mm.trace,
                "mm_plog": mm.persist_log,
                "hw_plog": hardware_profile.persist_log,
                "connected": mm._device_connected,
                "ldpath": logical_device_file.path,
            }
            handler = _Lines(events, clean)
            logger = logging.getLogger("system")
            logger.addHandler(handler)
            store.folder = lambda root=root: root  # type: ignore[assignment]

            def trace(
                action: str, window: str, function: str, path: object, result: str
            ) -> None:
                events.append(
                    ["trace", action, window, function, clean(str(path)), result]
                )

            registry.trace = trace  # type: ignore[assignment]
            activity_log.trace = trace  # type: ignore[assignment]
            mm.trace = trace  # type: ignore[assignment]

            def plog(line: str) -> None:
                events.append(["plog", clean(line)])

            mm.persist_log = plog  # type: ignore[assignment]
            hardware_profile.persist_log = plog  # type: ignore[assignment]
            mm._device_connected = lambda guid, name="": False  # type: ignore[assignment]
            logical_device_file.path = lambda root=root: (
                root / "Logical Device" / "module.json"
            )  # type: ignore[assignment]

            def dirs() -> None:
                events.append(["dirs_changed"])
                real["dirs"]()

            store._dirs_changed = dirs  # type: ignore[assignment]
            store._saved = lambda: events.append(["saved"])  # type: ignore[assignment]
            store._reload_internal = lambda path: events.append(  # type: ignore[assignment]
                ["reload_internal", clean(str(path))]
            )
            module_file_io.report_refused = lambda error: events.append(  # type: ignore[assignment]
                ["refused", clean(str(error.path)), clean(error.reason)]
            )
            history_modules.before_change = lambda path: events.append(  # type: ignore[assignment]
                ["history", "before_change", clean(str(path))]
            )
            history_modules.note_write = lambda path, text, old: events.append(  # type: ignore[assignment]
                ["history", "note_write", clean(str(path)), text, old]
            )

            @contextlib.contextmanager
            def deleting(path: Path, moved_to: Path | None = None) -> Any:  # noqa: ANN401
                events.append(
                    [
                        "history",
                        "deleting",
                        clean(str(path)),
                        clean(str(moved_to)) if moved_to else None,
                    ]
                )
                yield

            history_modules.deleting = deleting  # type: ignore[assignment]
            store._dirs_changed()
            events.clear()
            backend = rust_install._ModulesBackend()
            kept: dict[str, Any] = {}
            results: list = []
            try:
                for op in ops:
                    results.append(_do(op, backend, store, kept, clean, root))
            finally:
                logger.removeHandler(handler)
                store.folder = real["folder"]  # type: ignore[assignment]
                registry.trace = real["trace"]  # type: ignore[assignment]
                activity_log.trace = real["al_trace"]  # type: ignore[assignment]
                mm.trace = real["mm_trace"]  # type: ignore[assignment]
                mm.persist_log = real["mm_plog"]  # type: ignore[assignment]
                hardware_profile.persist_log = real["hw_plog"]  # type: ignore[assignment]
                mm._device_connected = real["connected"]  # type: ignore[assignment]
                logical_device_file.path = real["ldpath"]  # type: ignore[assignment]
                store._dirs_changed = real["dirs"]  # type: ignore[assignment]
                store._saved = real["saved"]  # type: ignore[assignment]
                store._reload_internal = real["reload"]  # type: ignore[assignment]
                module_file_io.report_refused = real["refused"]  # type: ignore[assignment]
                history_modules.before_change = real["before"]  # type: ignore[assignment]
                history_modules.note_write = real["note"]  # type: ignore[assignment]
                history_modules.deleting = real["deleting"]  # type: ignore[assignment]
                store._dirs_changed()
            out.append(
                {
                    "name": case["name"],
                    "setup": case["setup"],
                    "ops": case["ops"],
                    "results": results,
                    "events": events,
                    "tree": pics._tree(top),
                }
            )
    return out


def _do(op: list, backend: Any, store: Any, kept: dict, clean: Any, root: Path) -> Any:  # noqa: ANN401, C901, PLR0911, PLR0912
    kind = op[0]
    if kind in (
        "card_key",
        "module_exists",
        "module_damage",
        "claimed_counts",
        "old_card_key",
    ):
        result = getattr(backend, kind)(*op[1:])
        return list(result) if isinstance(result, tuple) else result
    if kind == "has_image":
        return backend.has_image(json.dumps(op[1]))
    if kind in ("image_state", "logical_picture"):
        return json.loads(getattr(backend, kind)(*op[1:]))
    if kind == "keep":
        kept[op[2]] = json.loads(getattr(backend, op[1])())
        return kept[op[2]]
    if kind == "put_image_state":
        state = {**op[1], "files": _b64(op[1]["files"])}
        return clean(backend.put_image_state(json.dumps(state)))
    if kind == "put_logical_picture":
        state = kept[op[1]["$keep"]] if "$keep" in op[1] else op[1]
        return clean(backend.put_logical_picture(json.dumps(state)))
    if kind in (
        "local_file",
        "set_device_image",
        "remove_device_image",
        "logical_damaged",
        "logical_has_photo",
        "set_logical_image",
        "remove_logical_image",
    ):
        return backend_call(backend, kind, op[1:])
    if kind == "view_doc":
        return json.loads(backend.view_doc(*op[1:]))
    if kind == "save_view":
        result = backend.save_view(*op[1:])
        return clean(result) if result else result
    if kind == "claim_path":
        path, error = backend.claim_path(*op[1:])
        return [clean(path) if path else path, clean(error)]
    if kind == "write_claim":
        result = backend.write_claim(json.dumps(op[1]))
        if result is None:
            return None
        return [json.loads(result[0]), result[1]]
    if kind == "open_module":
        return json.loads(backend.open_module(*op[1:]))
    if kind == "read_doc":
        return json.loads(backend.read_doc(*op[1:]))
    if kind == "module_stamp":
        path, stamp = backend.module_stamp(*op[1:3])
        return [clean(path), None if stamp is None else stamp[1]]
    if kind == "begin_edit":
        store.begin_edit(op[1], op[2], "setup")
        return True
    if kind == "stage":
        return store.stage_picture(op[1], op[2], Path(op[3]), op[4], "setup")
    if kind == "store_call":
        result = json.loads(backend.store_call(op[1], list(op[2:])))
        return clean(result) if isinstance(result, str) else result
    raise AssertionError(kind)


def backend_call(backend: Any, name: str, args: list) -> Any:  # noqa: ANN401
    return getattr(backend, name)(*args)


PHOTO_BLOB = blob(7, 5, 1)

BG = "pictures/a.png"
PHOTO_CASES: list[dict[str, Any]] = [
    {"doc": {}, "ref": BG},
    {"doc": {"nodes": "x"}, "ref": BG},
    {"doc": {"nodes": []}, "ref": "  pictures/a.png  "},
    {
        "doc": {"nodes": [{"kind": "draw", "shape": "rect", "plane": "background"}]},
        "ref": BG,
    },
    {"doc": {"nodes": []}, "ref": "pictures/none.png"},
    {"doc": {"nodes": []}, "ref": ""},
    {
        "doc": {
            "nodes": [
                image_node(
                    "pictures/old.png",
                    fx=0.2,
                    fy=0.1,
                    fw=0.5,
                    fh=0.5,
                    crop=[1, 2],
                    srcUrl="u",
                    lookUrl="l",
                )
            ]
        },
        "ref": BG,
    },
    {
        "doc": {
            "nodes": [
                image_node("pictures/old.png", fx="0.2", fy=0.1, fw=0.5, fh="0.5")
            ]
        },
        "ref": BG,
    },
    {
        "doc": {
            "nodes": [image_node("pictures/old.png", fx="bad", fy=0.1, fw=0.5, fh=0.5)]
        },
        "ref": BG,
    },
    {
        "doc": {
            "nodes": [image_node("pictures/old.png", fx=None, fy=0.1, fw=0.5, fh=0.5)]
        },
        "ref": BG,
    },
    {"doc": {"nodes": [image_node(BG, fx=0.2)]}, "ref": BG},
    {"doc": {"nodes": [image_node("pictures/old.png")]}, "ref": ""},
    {
        "doc": {
            "nodes": [
                {"kind": "draw", "shape": "rect"},
                image_node("pictures/old.png"),
                image_node("pictures/two.png"),
            ]
        },
        "ref": "",
    },
    {"doc": {"nodes": [{"kind": "draw", "shape": "rect"}]}, "ref": BG},
]
SHOWN_CASES: list[dict[str, Any]] = [
    {
        "doc": {"device": "Stick A", "deviceImage": "pictures/device-image.png"},
        "exists": ["pictures/device-image.png"],
    },
    {
        "doc": {"device": "Stick A", "deviceImage": "pictures/device-image.png"},
        "exists": [],
    },
    {
        "doc": {"device": "Stick A", "nodes": [image_node("pictures/bg.png")]},
        "exists": ["pictures/device-photo.png"],
    },
    {
        "doc": {"device": "Stick A", "nodes": [image_node("pictures/bg.png")]},
        "exists": [],
    },
    {
        "doc": {
            "device": "Stick A",
            "deviceImage": "pictures/d.png",
            "nodes": [image_node("pictures/bg.png")],
        },
        "exists": ["pictures/d.png", "pictures/device-photo.png"],
    },
    {
        "doc": {
            "device": "vJoy 1",
            "deviceImage": "pictures/d.png",
            "nodes": [image_node("pictures/bg.png")],
        },
        "exists": ["pictures/d.png", "pictures/device-photo.png"],
    },
    {
        "doc": {
            "device": "Pad",
            "direction": "dest",
            "nodes": [image_node("pictures/bg.png", hidden=True)],
        },
        "exists": ["pictures/device-photo.png"],
    },
    {
        "doc": {
            "device": "Stick A",
            "nodes": [image_node("pictures/bg.png", hidden=True)],
        },
        "exists": ["pictures/device-photo.png"],
    },
]
IMAGE_NAMES = [
    "a.PNG",
    "x/y/pic.JpEg",
    "w\\z.webp",
    "noext",
    "file.gif",
    "",
    ".hidden",
    "a.b.bmp",
    "C:/x/y.BMP",
]
BOXES = [
    ((0.125, 0.125, 0.75, 0.75), 7, 5),
    ((0.125, 0.125, 0.75, 0.75), 0, 5),
    ((0.125, 0.125, 0.75, 0.75), 4, 0),
    ((0.2, 0.1, 0.5, 0.5), 1000, 10),
    ((0.0, 0.0, 1.0, 1.0), 3, 3000),
    ((0.1, 0.2, 0.3, 0.4), 640, 480),
]


def photo_tables() -> dict[str, Any]:
    from gremlin.modules import store

    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve() / "Stick A"
        (folder / "pictures").mkdir(parents=True)
        (folder / "pictures" / "a.png").write_bytes(bytes.fromhex(PHOTO_BLOB["hex"]))
        photo = []
        for case in PHOTO_CASES:
            doc = json.loads(json.dumps(case["doc"]))
            store.set_device_photo(doc, case["ref"], folder)
            photo.append({**case, "out": doc})
    shown = []
    for case in SHOWN_CASES:
        exists = set(case["exists"])
        out = store.shown_photo_ref(
            case["doc"], lambda ref, exists=exists: ref in exists
        )
        shown.append({**case, "out": out})
    fits = [
        {"box": list(box), "w": w, "h": h, "out": list(store.fit_in_box(box, w, h))}
        for box, w, h in BOXES
    ]
    names = [{"src": n, "out": store.device_image_name(n)} for n in IMAGE_NAMES]
    return {
        "photo_blob": PHOTO_BLOB,
        "set_device_photo": photo,
        "shown_photo_ref": shown,
        "fit_in_box": fits,
        "device_image_name": names,
    }


def tables() -> dict[str, Any]:
    from pathlib import PureWindowsPath

    order = [
        {"keys": keys, "out": list({int(k) for k in keys})} for keys in SET_ORDER_LISTS
    ]
    reprs = []
    for code in WIN_ERRORS:
        error = OSError(None, "x", "p", code)
        reprs.append(
            {"winerror": code, "errno": error.errno, "cls": type(error).__name__}
        )
    uris = [{"path": p, "uri": PureWindowsPath(p).as_uri()} for p in URI_PATHS]
    return {
        "set_order": order,
        "os_error_repr": reprs,
        "as_uri": uris,
        **photo_tables(),
    }


def main() -> None:
    sys.path.insert(0, str(ROOT))
    data = {"cases": run_cases(), **tables()}
    text = json.dumps(data, indent=1, ensure_ascii=False) + "\n"
    # A new background layer's id is random: blank it so a run reads like the last.
    text = re.sub(r"d_bg[0-9a-f]{12}", "d_bg0123456789ab", text)
    if "--check" in sys.argv:
        same = EXPECTED.read_text(encoding="utf-8") == text
        print("same" if same else "different", flush=True)
        os._exit(0 if same else 1)
    EXPECTED.write_text(text, encoding="utf-8")
    RUST_COPY.parent.mkdir(parents=True, exist_ok=True)
    RUST_COPY.write_text(text, encoding="utf-8")
    print(f"wrote {EXPECTED} ({len(data['cases'])} cases)", flush=True)
    # Importing the program starts its device threads: leave without waiting for them.
    os._exit(0)


if __name__ == "__main__":
    main()
