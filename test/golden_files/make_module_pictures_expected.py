# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the module store's pictures and staged edits for stage J1-E
(`core/src/module_pictures.rs`: put_picture, find_picture, picture_size, device_dirs,
background_key, device_photo_key, write_device_photo, stage_picture, stage_copied,
begin_edit, commit_edit, cancel_edit, recover_edit, remove_unused_pictures): each case
sets up a modules folder with real PNG files, runs calls of `gremlin.modules.store` and
records each result, the events the store raised in order (the live debug log's trace
lines, History's calls, the log lines, the claims refresh, the refused-save dialog, the
folder index resets) and the folder's files afterwards (text as text, pictures as a
SHA-1 and size).

`module_pictures_expected.json` is made by the Python of the commit this file was added
in. Run it from the repo root with a temporary profile folder:

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_module_pictures_expected.py

(`--check` compares a fresh run with the golden file). The Rust test data copy is
written too: `native/crates/core/src/module_pictures/testdata/expected.json`.
`native/crates/core/src/module_pictures/tests.rs` replays the cases on the Rust owner.
Never run with the real data folder.
"""

from __future__ import annotations

import contextlib
import hashlib
import json
import logging
import struct
import sys
import tempfile
import zlib
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "module_pictures_expected.json"
RUST_COPY = ROOT / "native/crates/core/src/module_pictures/testdata/expected.json"

GUID_A = "{AAAAAAAA-0000-4000-8000-000000000001}"
GUID_B = "{BBBBBBBB-0000-4000-8000-000000000002}"
KEY_A = GUID_A.strip("{}")
KEY_B = GUID_B.strip("{}")
KEY = "GremlinBackgroundKey"


def png_bytes(width: int, height: int, seed: int, text: str | None = None) -> bytes:
    """A real, deterministic PNG (`seed` changes the pixels, `text` is a tEXt chunk)."""

    def chunk(kind: bytes, body: bytes) -> bytes:
        crc = zlib.crc32(kind + body) & 0xFFFFFFFF
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", crc)

    rows = b"".join(
        b"\x00" + bytes((seed * 7 + x * 3 + y * 5) % 256 for x in range(width * 3))
        for y in range(height)
    )
    out = b"\x89PNG\r\n\x1a\n"
    out += chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
    if text is not None:
        out += chunk(b"tEXt", KEY.encode() + b"\x00" + text.encode("latin-1"))
    out += chunk(b"IDAT", zlib.compress(rows))
    return out + chunk(b"IEND", b"")


def blob(width: int, height: int, seed: int, text: str | None = None) -> dict:
    return {"hex": png_bytes(width, height, seed, text).hex()}


def id_doc(key: str, name: str) -> str:
    return json.dumps({"format": 1, "id": key, "name": name}, indent=2) + "\n"


def image_node(ref: str, plane: str = "background", **extra: Any) -> dict:  # noqa: ANN401
    node = {"kind": "draw", "shape": "image", "src": ref, "plane": plane, "id": ref}
    node.update(extra)
    return node


def module(name: str, key: str, nodes: list | None = None, **extra: Any) -> str:  # noqa: ANN401
    doc = {
        "kind": "control.hardware",
        "device": name,
        "boundGuidLocal": key,
        "nodes": nodes or [],
    }
    doc.update(extra)
    return json.dumps(doc, indent=2) + "\n"


def stick(
    folder: str,
    key: str,
    nodes: list | None = None,
    pics: dict | None = None,
    **extra: Any,  # noqa: ANN401
) -> dict:
    """The files of a device folder."""
    files: dict[str, Any] = {
        f"{folder}/device.json": id_doc(key, folder),
        f"{folder}/module.json": module(folder, key, nodes, **extra),
    }
    for name, data in (pics or {}).items():
        files[f"{folder}/pictures/{name}"] = data
    return files


A = ("Stick A", GUID_A)
B = ("Stick B", GUID_B)
PIC1 = blob(4, 3, 1)
PIC2 = blob(4, 3, 2)
PIC3 = blob(6, 2, 3)
PIC_BG = blob(8, 5, 4)

CASES: list[dict[str, Any]] = [
    {
        "name": "put_makes_the_folder_and_names_the_picture",
        "setup": {},
        "ops": [
            ["put", *A, "My Photo.png", PIC1],
            ["put", *A, "sub\\other.png", PIC2],
            ["put", *A, "My Photo.png", PIC2],
        ],
    },
    {
        "name": "put_never_takes_the_background_pictures_name",
        "setup": stick("Stick A", KEY_A),
        "ops": [
            ["put", *A, "device-photo.png", PIC1],
            ["put", *A, "Device-Photo.PNG", PIC2],
        ],
    },
    {
        "name": "put_from_a_path",
        "setup": {"ext/src.png": PIC3},
        "ops": [
            ["put_path", *A, "from-disk.png", "ext/src.png"],
            ["put_path", *A, "missing.png", "ext/none.png"],
        ],
    },
    {
        "name": "find_picture_in_every_place",
        "setup": {
            **stick("Stick A", KEY_A, pics={"a.png": PIC1}),
            "ext/out.png": PIC2,
            "staged/a.png": PIC3,
        },
        "ops": [
            ["find", "Stick A", "pictures/a.png", None],
            ["find", "Stick A", "a.png", None],
            ["find", "Stick A", "old-slug/a.png", None],
            ["find", "Stick A", "qml/maps/a.png", None],
            ["find", "Stick A", "pictures/none.png", None],
            ["find", "Stick A", "", None],
            ["find", "Stick A", "  ", None],
            ["find", "Stick A", "pictures/a.png", "staged"],
            ["find", "Stick A", "pictures/zzz.png", "staged"],
            ["find", "Stick A", "{EXT}/out.png", None],
            ["find", "Stick A", "file:///{EXT}/out.png", None],
            ["find", "Stick A", "file:///{EXT}/nothing.png", None],
            ["find", "Stick A", "FILE:///{EXT}/out.png", None],
        ],
    },
    {
        "name": "picture_size_reads_the_header",
        "setup": {
            **stick("Stick A", KEY_A, pics={"a.png": blob(7, 5, 1)}),
            "Stick A/pictures/broken.png": "not a picture",
        },
        "ops": [
            ["size", "Stick A", "pictures/a.png"],
            ["size", "Stick A", "a.png"],
            ["size", "Stick A", "pictures/none.png"],
            ["size", "Stick A", "pictures/broken.png"],
            ["size", "Stick A", ""],
            ["size", None, "pictures/a.png"],
        ],
    },
    {
        "name": "device_dirs_lists_ids_in_order",
        "setup": {
            **stick("Stick B", KEY_B),
            **stick("Stick A", KEY_A),
            "name-only/device.json": id_doc("name:vjoy_1", "vJoy 1"),
            "no-id/module.json": json.dumps({"kind": "control.hardware"}),
            "cache/x/device.json": id_doc("zzz", "cache"),
        },
        "ops": [["dirs"]],
    },
    {
        "name": "background_key_follows_the_visible_background",
        "setup": stick("Stick A", KEY_A, pics={"bg.png": PIC_BG}),
        "ops": [
            ["bkey", {"nodes": []}, "Stick A"],
            ["bkey", "no doc nodes", "Stick A"],
            [
                "bkey",
                {"device": "Stick A", "nodes": [image_node("pictures/bg.png")]},
                "Stick A",
            ],
            [
                "bkey",
                {
                    "device": "Stick A",
                    "nodes": [
                        image_node(
                            "pictures/bg.png",
                            srcUrl="x",
                            lookUrl="y",
                            selected=True,
                            _tmp=1,
                        )
                    ],
                },
                "Stick A",
            ],
            [
                "bkey",
                {
                    "device": "Stick A",
                    "nodes": [image_node("pictures/bg.png", hidden=True)],
                },
                "Stick A",
            ],
            [
                "bkey",
                {
                    "device": "Stick A",
                    "nodes": [
                        image_node("pictures/gone.png"),
                        image_node("pictures/bg.png"),
                    ],
                },
                "Stick A",
            ],
            [
                "bkey",
                {"device": "Stick A", "nodes": [image_node("pictures/bg.png")]},
                None,
            ],
            [
                "bkey",
                {
                    "device": "Stick A",
                    "nodes": [
                        {
                            "kind": "draw",
                            "shape": "rect",
                            "plane": "background",
                            "fx": 0.1,
                        }
                    ],
                },
                "Stick A",
            ],
            [
                "bkey",
                {
                    "device": "Stick A",
                    "nodes": [image_node("pictures/bg.png", fx=0.1234567, fw=1e-7)],
                },
                "Stick A",
            ],
        ],
    },
    {
        "name": "background_key_is_empty_for_outputs",
        "setup": {
            "vjoy-1/device.json": id_doc("name:vjoy_1", "vJoy 1"),
            "vjoy-1/pictures/bg.png": PIC_BG,
            "dest/device.json": id_doc(KEY_B, "Pad"),
            "ld/device.json": id_doc(
                "c2b2f3a0-5a94-4f2b-9b8e-1a0d6a0f0c11", "Logical Device"
            ),
        },
        "ops": [
            [
                "bkey",
                {"device": "vJoy 1", "nodes": [image_node("pictures/bg.png")]},
                "vjoy-1",
            ],
            [
                "bkey",
                {
                    "device": "Pad",
                    "direction": "dest",
                    "nodes": [image_node("pictures/bg.png")],
                },
                None,
            ],
            [
                "bkey",
                {"device": "Pad", "nodes": [image_node("pictures/bg.png")]},
                "vjoy-1",
            ],
            [
                "bkey",
                {"device": "Logical Device", "nodes": [image_node("pictures/bg.png")]},
                None,
            ],
            ["makes", {"device": "Stick A", "nodes": []}, None],
            ["makes", {"device": "vJoy 2"}, None],
            ["makes", {"pack": {"exportedName": "Gremlin Xbox 1"}}, None],
            ["makes", None, "vjoy-1"],
            ["makes", None, None],
        ],
    },
    {
        "name": "device_photo_key_and_write",
        "setup": stick("Stick A", KEY_A),
        "ops": [
            ["pkey", "Stick A"],
            ["wphoto", "Stick A", blob(3, 3, 9, "abc123")],
            ["pkey", "Stick A"],
            ["wphoto", "Stick A", blob(3, 3, 9)],
            ["pkey", "Stick A"],
            ["pkey", "No Such Folder"],
        ],
    },
    {
        "name": "device_photo_is_current_only_for_its_background",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[image_node("pictures/bg.png")],
            pics={"bg.png": PIC_BG},
        ),
        "ops": [
            ["current", "Stick A"],
            ["write_current_photo", "Stick A"],
            ["current", "Stick A"],
        ],
    },
    {
        "name": "stage_picture_keeps_every_added_picture",
        "setup": stick("Stick A", KEY_A, pics={"have.png": PIC1}),
        "ops": [
            ["stage", *A, "pasted.png", PIC1, ""],
            ["stage", *A, "pasted.png", PIC1, ""],
            ["stage", *A, "have.png", PIC1, ""],
            ["stage", *A, "have.png", PIC2, ""],
            ["stage", *A, "weird name?.png", PIC3, ""],
            ["stage", *A, "device-photo.png", PIC3, ""],
            ["stage", *A, "noext", PIC3, "win"],
        ],
    },
    {
        "name": "stage_picture_without_a_device_folder",
        "setup": {"ext/s.png": PIC2},
        "ops": [
            ["stage", *A, "first.png", PIC1, ""],
            ["stage_path", *A, "x.jpg", "ext/s.png", ""],
        ],
    },
    {
        "name": "stage_copied_from_another_device",
        "setup": {
            **stick("Stick A", KEY_A, pics={"same.png": PIC1, "clash.png": PIC1}),
            **stick(
                "Stick B",
                KEY_B,
                pics={"same.png": PIC1, "clash.png": PIC2, "new.png": PIC3},
            ),
        },
        "ops": [
            [
                "stage_copied",
                *A,
                "Stick B",
                [
                    "pictures/same.png",
                    "pictures/clash.png",
                    "pictures/new.png",
                    "pictures/missing.png",
                    "pictures/device-photo.png",
                    "  ",
                    "pictures/new.png",
                ],
                "",
            ]
        ],
    },
    {
        "name": "begin_edit_copies_the_module_and_its_pictures",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[
                image_node("pictures/a.png"),
                image_node("pictures/gone.png", plane="fore"),
            ],
            pics={"a.png": PIC1, "unnamed.png": PIC2},
        ),
        "ops": [
            ["begin", *A, ""],
            ["stage", *A, "later.png", PIC3, ""],
            ["begin", *A, ""],
            ["begin", *A, "win"],
        ],
    },
    {
        "name": "begin_edit_with_no_module_file",
        "setup": {"Stick A/device.json": id_doc(KEY_A, "Stick A")},
        "ops": [["begin", *A, ""]],
    },
    {
        "name": "commit_edit_moves_pictures_and_removes_unused",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[image_node("pictures/a.png", plane="fore")],
            pics={"a.png": PIC1, "unnamed.png": PIC2},
        ),
        "ops": [
            ["begin", *A, ""],
            ["stage", *A, "added.png", PIC3, ""],
            [
                "commit",
                *A,
                "",
                "Tester",
                {
                    "nodes": [
                        image_node("pictures/a.png", plane="fore"),
                        image_node("pictures/added.png", plane="fore"),
                    ]
                },
            ],
        ],
    },
    {
        "name": "commit_edit_without_begin_and_a_change_that_says_no",
        "setup": stick("Stick A", KEY_A, pics={"gone.png": PIC2}),
        "ops": [
            ["commit", *A, "", "Tester", {"nochange": True}],
            ["commit", *A, "win", "Tester", {"set": {"title": "x"}}],
        ],
    },
    {
        "name": "commit_edit_on_a_device_with_no_folder",
        "setup": {},
        "ops": [
            ["stage", *A, "first.png", PIC1, ""],
            [
                "commit",
                *A,
                "",
                "Tester",
                {"set": {"nodes": [image_node("pictures/first.png", plane="fore")]}},
            ],
        ],
    },
    {
        "name": "commit_edit_refuses_a_damaged_module_file",
        "setup": {
            "Stick A/device.json": id_doc(KEY_A, "Stick A"),
            "Stick A/module.json": "{ not json",
            "Stick A/pictures/keep.png": PIC1,
        },
        "ops": [
            ["begin", *A, ""],
            ["stage", *A, "x.png", PIC2, ""],
            ["commit", *A, "", "Tester", {"set": {"a": 1}}],
            ["state", *A, ""],
        ],
    },
    {
        "name": "commit_edit_keeps_a_device_picture_with_other_bytes",
        "setup": stick("Stick A", KEY_A),
        "ops": [
            ["begin", *A, ""],
            ["stage", *A, "clash.png", PIC1, ""],
            ["put", *A, "clash.png", PIC2],
            [
                "commit",
                *A,
                "",
                "Tester",
                {"set": {"nodes": [image_node("pictures/clash.png", plane="fore")]}},
            ],
        ],
    },
    {
        "name": "cancel_edit_drops_the_folder",
        "setup": stick("Stick A", KEY_A, pics={"a.png": PIC1}),
        "ops": [
            ["stage", *A, "x.png", PIC2, ""],
            ["cancel", *A, ""],
            ["cancel", *A, ""],
        ],
    },
    {
        "name": "recover_edit_every_state",
        "setup": {
            **stick("Stick A", KEY_A, pics={"a.png": PIC1}),
            **stick("Stick B", KEY_B),
        },
        "ops": [
            ["recover", *A, ""],
            ["begin", *A, ""],
            ["recover", *A, ""],
            ["begin", *A, ""],
            ["write_text", "Stick A/recovery.json", "{}"],
            ["recover", *A, ""],
            ["begin", *A, "win"],
            ["set_state", *A, "win", "finished"],
            ["recover", *A, "win"],
        ],
    },
    {
        "name": "recover_edit_puts_back_a_save_that_stopped",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[image_node("pictures/a.png", plane="fore")],
            pics={"a.png": PIC1},
        ),
        "ops": [
            ["begin", *A, ""],
            ["stage", *A, "added.png", PIC3, ""],
            ["set_state", *A, "", "committing"],
            # the crash came after the pictures moved and the module file was written
            ["write_text", "Stick A/pictures/added.png-from-edit", "x"],
            ["put", *A, "added.png", PIC3],
            ["delete_file", "Stick A/pictures/a.png"],
            [
                "write_text",
                "Stick A/module.json",
                module(
                    "Stick A", KEY_A, [image_node("pictures/added.png", plane="fore")]
                ),
            ],
            ["recover", *A, ""],
            ["recover", *A, ""],
        ],
    },
    {
        "name": "recover_edit_removes_a_module_file_that_was_new",
        "setup": {"Stick A/device.json": id_doc(KEY_A, "Stick A")},
        "ops": [
            ["begin", *A, ""],
            ["set_state", *A, "", "committing"],
            ["write_text", "Stick A/module.json", module("Stick A", KEY_A)],
            ["recover", *A, ""],
        ],
    },
    {
        "name": "remove_unused_pictures_by_what_is_named",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                nodes=[image_node("pictures/Named.PNG", plane="fore")],
                pics={"named.png": PIC1, "other.png": PIC2, "bg.png": PIC3},
                deviceImage="pictures/img.png",
            ),
            "Stick A/pictures/img.png": PIC1,
            "Stick A/pictures/device-photo.png": PIC2,
            "Stick A/pictures/rec.png": PIC3,
            "Stick A/recovery.json": json.dumps(
                {"nodes": [image_node("pictures/rec.png", plane="fore")]}
            ),
        },
        "ops": [
            ["unused", *A, None],
            ["unused", *A, None],
            ["unused", *A, ["pictures/bg.png", "{EXT}/x.png", "file:///{EXT}/y.png"]],
        ],
    },
    {
        "name": "remove_unused_pictures_keeps_everything_while_a_file_is_damaged",
        "setup": {
            "Stick A/device.json": id_doc(KEY_A, "Stick A"),
            "Stick A/module.json": "broken",
            "Stick A/pictures/a.png": PIC1,
            "Stick B/device.json": id_doc(KEY_B, "Stick B"),
            "Stick B/module.json": module("Stick B", KEY_B),
            "Stick B/recovery.json": "broken",
            "Stick B/pictures/a.png": PIC1,
        },
        "ops": [
            ["unused", *A, None],
            ["unused", *B, None],
            ["unused", "Nobody", "", None],
        ],
    },
    {
        "name": "background_picture_of_a_device_is_named_when_there_is_a_background",
        "setup": stick(
            "Stick A",
            KEY_A,
            nodes=[image_node("pictures/bg.png")],
            pics={"bg.png": PIC_BG, "device-photo.png": PIC1, "dead.png": PIC2},
        ),
        "ops": [["unused", *A, None]],
    },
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
        if record.levelname == "ERROR" and "module.json: it " in text:
            return  # ModuleFileDamaged logs itself; Rust's has no hook for it
        self.sink.append(["log", record.levelname, self.clean(text)])


def _tree(root: Path) -> dict[str, str]:
    found: dict[str, str] = {}
    for path in sorted(root.rglob("*"), key=lambda p: p.as_posix().lower()):
        rel = path.relative_to(root).as_posix()
        if path.is_dir():
            found[rel] = "<dir>"
        elif path.suffix.lower() in (".png", ".jpg") or "." not in path.name:
            data = path.read_bytes()
            found[rel] = f"sha1:{hashlib.sha1(data).hexdigest()[:16]}:{len(data)}"
        else:
            found[rel] = path.read_bytes().decode("utf-8")
    return found


def _fill(value: Any, ext: str) -> Any:  # noqa: ANN401
    if isinstance(value, str):
        return value.replace("{EXT}", ext)
    if isinstance(value, list):
        return [_fill(v, ext) for v in value]
    if isinstance(value, dict):
        return {k: _fill(v, ext) for k, v in value.items()}
    return value


def _put_files(base: Path, files: dict) -> None:
    for rel, data in files.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        raw = bytes.fromhex(data["hex"]) if isinstance(data, dict) else data.encode()
        target.write_bytes(raw)


def _source(op_blob: Any) -> bytes:  # noqa: ANN401
    return bytes.fromhex(op_blob["hex"])


def run() -> list[dict[str, Any]]:
    from gremlin import history_modules
    from gremlin.modules import module_file as module_file_io
    from gremlin.modules import registry, store

    out: list[dict[str, Any]] = []
    for case in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            top = Path(tmp).resolve()
            root = top / "modules"
            ext = top / "ext"
            root.mkdir()
            ext.mkdir()
            ext_text = ext.as_posix()
            setup = _fill(case["setup"], ext_text)
            # files under ext/ are outside the modules folder
            _put_files(top, {k: v for k, v in setup.items() if k.startswith("ext/")})
            _put_files(
                root, {k: v for k, v in setup.items() if not k.startswith("ext/")}
            )
            ops = _fill(case["ops"], ext_text)

            def clean(text: str, root: Path = root, top: Path = top) -> str:
                text = str(text).replace("\\", "/")
                return text.replace(root.as_posix(), "<root>").replace(
                    (top / "ext").as_posix(), "<ext>"
                )

            def abs_of(
                rel: str | None, root: Path = root, top: Path = top
            ) -> Path | None:
                if rel is None:
                    return None
                return (top / rel) if rel.startswith("ext/") else (root / rel)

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
            }
            handler = _Lines(events, clean)
            logger = logging.getLogger("system")
            logger.addHandler(handler)
            store.folder = lambda root=root: root  # type: ignore[assignment]
            registry.trace = (  # type: ignore[assignment]
                lambda action, window, function, path, result: events.append(
                    ["trace", action, window, function, clean(str(path)), result]
                )
            )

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
            results: list = []
            try:
                for op in ops:
                    results.append(_do(op, store, abs_of, clean, root))
            finally:
                logger.removeHandler(handler)
                store.folder = real["folder"]  # type: ignore[assignment]
                registry.trace = real["trace"]  # type: ignore[assignment]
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
                    "tree": _tree(top),
                }
            )
    return out


def _do(op: list, store: Any, abs_of: Any, clean: Any, root: Path) -> Any:  # noqa: ANN401, C901, PLR0911, PLR0912
    kind = op[0]
    if kind == "put":
        return store.put_picture(op[1], op[2], _source(op[4]), op[3])
    if kind == "put_path":
        try:
            return store.put_picture(op[1], op[2], abs_of(op[4]), op[3])
        except OSError:
            return "OSError"
    if kind == "find":
        found = store.find_picture(
            abs_of(op[1]), op[2], abs_of(op[3]) if op[3] else None
        )
        return clean(str(found)) if found else None
    if kind == "size":
        folder = abs_of(op[1])
        return list(store.picture_size(folder, op[2]))
    if kind == "dirs":
        return [[k, clean(str(v))] for k, v in store.device_dirs().items()]
    if kind == "bkey":
        doc = op[1]
        return store.background_key(doc, abs_of(op[2]))
    if kind == "makes":
        return store.makes_device_photo(op[1], abs_of(op[2]))
    if kind == "pkey":
        return store.device_photo_key(abs_of(op[1]))
    if kind == "wphoto":
        store.write_device_photo(abs_of(op[1]), _source(op[2]))
        return None
    if kind == "current":
        return store.device_photo_current(abs_of(op[1]))
    if kind == "write_current_photo":
        folder = abs_of(op[1])
        doc = store.read_path(store.module_file_in(folder))
        png = png_bytes(3, 3, 9, store.background_key(doc, folder))
        store.write_device_photo(folder, png)
        return {"hex": png.hex()}
    if kind == "stage":
        return store.stage_picture(op[1], op[2], _source(op[4]), op[3], op[5])
    if kind == "stage_path":
        return store.stage_picture(op[1], op[2], abs_of(op[4]), op[3], op[5])
    if kind == "stage_copied":
        moved = store.stage_copied(op[1], op[2], abs_of(op[3]), op[4], op[5])
        return dict(sorted(moved.items()))
    if kind == "begin":
        return clean(str(store.begin_edit(op[1], op[2], op[3])))
    if kind == "commit":
        change = op[5]

        def make(doc: dict) -> object:
            if change.get("nochange"):
                return False
            doc.update(change["set"] if "set" in change else change)
            return None

        return store.commit_edit(op[1], op[2], make, op[3], op[4])
    if kind == "cancel":
        store.cancel_edit(op[1], op[2], op[3])
        return None
    if kind == "recover":
        return store.recover_edit(op[1], op[2], op[3])
    if kind == "unused":
        removed = store.remove_unused_pictures(op[1], op[2], op[3])
        return [clean(str(p)) for p in removed]
    if kind == "state":
        temp = store.edit_temp_dir(op[1], op[2], op[3])
        path = temp / "state.json"
        return path.read_text(encoding="utf-8") if path.is_file() else None
    if kind == "set_state":
        temp = store.edit_temp_dir(op[1], op[2], op[3])
        if op[4] == "finished":
            (temp / "state.json").unlink(missing_ok=True)
        else:
            (temp / "state.json").write_text(
                json.dumps({"phase": op[4]}) + "\n", encoding="utf-8"
            )
        return None
    if kind == "write_text":
        target = abs_of(op[1])
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(op[2], encoding="utf-8", newline="")
        return None
    if kind == "delete_file":
        abs_of(op[1]).unlink()
        return None
    raise AssertionError(kind)


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    cases = run()
    text = json.dumps(cases, indent=1, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        sys.exit(0 if EXPECTED.read_text(encoding="utf-8") == text else 1)
    EXPECTED.write_text(text, encoding="utf-8")
    RUST_COPY.parent.mkdir(parents=True, exist_ok=True)
    RUST_COPY.write_text(text, encoding="utf-8")
    print(f"wrote {EXPECTED} ({len(cases)} cases)")


if __name__ == "__main__":
    main()
