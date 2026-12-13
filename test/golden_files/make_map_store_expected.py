# -*- coding: utf-8; -*-
# ruff: noqa: ANN401, E501
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the Device Mapping Editor's store and the device photo maker's store for
stage J2-W9B (`native/crates/ui/src/backends/map_store.rs`: `RustMapStore`, `RustPhotoStore`).

Each case sets up a modules folder with real PNG files and runs calls of the program's own
`rust_install._ProfileHardwareBackend` (the editor's store) and `rust_install._PhotoBackend`
(the maker's store) over `gremlin.modules.store`, recording each result, the events raised in
order (the live debug log's trace lines, History's calls, the log lines, the refused-save
dialog, the module-files notice, the folder index resets) and the folder's files afterwards
(text as text, pictures as a SHA-1 and size). `with_key` (Qt's picture work) is recorded as a
SHA-1 of the PNG bytes, made on the off-screen platform.

`map_store_expected.json` is made by the Python of the commit this file was added in. Run it
from the repo root with a temporary profile folder:

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_map_store_expected.py

(`--check` compares a fresh run with the golden file). `native/crates/ui/src/backends/
map_store/tests.rs` replays the cases on the Rust stores. Never run with the real data folder.
"""

from __future__ import annotations

import contextlib
import hashlib
import json
import logging
import os
import sys
import tempfile
from pathlib import Path
from typing import Any

os.environ["QT_QPA_PLATFORM"] = "offscreen"

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "map_store_expected.json"

sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from make_module_pictures_expected import (  # noqa: E402
    GUID_A,
    GUID_B,
    KEY_A,
    KEY_B,
    blob,
    id_doc,
    image_node,
    stick,
)

KEY_D = "DDDDDDDD-0000-4000-8000-000000000004"
BG_KEY = "645eab9ca855361ec2d3"  # background_key of the one-picture background below
A = ("Stick A", GUID_A)
B = ("Stick B", GUID_B)
PIC1 = blob(4, 3, 1)
PIC2 = blob(4, 3, 2)
PIC3 = blob(6, 2, 3)
PIC_BG = blob(8, 5, 4)
BLACK = blob(5, 4, 11)
WHITE = blob(5, 4, 12)
WHITE_SMALL = blob(3, 3, 12)


def _tree(root: Path) -> dict[str, str]:
    found: dict[str, str] = {}
    for path in sorted(root.rglob("*"), key=lambda q: q.as_posix().lower()):
        rel = path.relative_to(root).as_posix()
        if path.is_dir():
            found[rel] = "<dir>"
        elif path.suffix.lower() in (".png", ".jpg", ".bin") or "." not in path.name:
            data = path.read_bytes()
            found[rel] = f"sha1:{hashlib.sha1(data).hexdigest()[:16]}:{len(data)}"
        else:
            data = path.read_bytes()
            try:
                found[rel] = data.decode("utf-8")
            except UnicodeDecodeError:
                found[rel] = f"hex:{data.hex()}"
    return found


def p(rel: str) -> dict:
    return {"p": rel}


def m(method: str, *args: Any) -> list:  # noqa: ANN401
    return ["map", method, *args]


def ph(method: str, *args: Any) -> list:  # noqa: ANN401
    return ["photo", method, *args]


def change(**doc: Any) -> dict:  # noqa: ANN401
    return {"change": doc}


NOCHANGE = {"nochange": True}

CASES: list[dict[str, Any]] = [
    {
        "name": "paths_of_the_editors_store",
        "setup": {
            **stick("Stick A", KEY_A),
            **stick("Stick B", KEY_B),
            "templates/My Tpl/template.json": "{}",
            "cache/x/module.json": "{}",
            "bare/device.json": id_doc("zz", "bare"),
        },
        "ops": [
            m("folder"),
            m("device_dir", *A),
            m("device_dir", "Stick New", "{CCCCCCCC-0000-4000-8000-000000000003}"),
            m("module_file", *A),
            m("module_file_in", p("Stick B")),
            m("templates_dir"),
            m("template_dir", "My Tpl"),
            m("template_dir", 'A: weird/name*?"'),
            m("template_dir", "con"),
            m("recovery_path", *B),
            m("module_files"),
            m("edit_temp_dir", *A, ""),
            m("edit_temp_dir", *A, "Library"),
            m("staged_dir", *A, ""),
            m("staged_dir", *B, "Library"),
        ],
    },
    {
        "name": "ensure_device_dir_and_reads",
        "setup": {
            **stick("Stick A", KEY_A),
            "Stick C": "a file where the folder would go",
            "bad/device.json": id_doc("bad-id", "bad"),
            "bad/module.json": "{ not json",
            "utf/device.json": id_doc("utf-id", "utf"),
            "ext/n.txt": "x",
        },
        "ops": [
            m("ensure_device_dir", *A),
            m(
                "ensure_device_dir",
                "Stick New",
                "{CCCCCCCC-0000-4000-8000-000000000003}",
            ),
            m("ensure_device_dir", "Stick C", "{DDDDDDDD-0000-4000-8000-000000000004}"),
            m("read_path", p("Stick A/module.json")),
            m("read_path", p("nothing/module.json")),
            m("read_path", p("bad/module.json")),
            m("read_text", p("Stick A/module.json")),
            m("read_text", p("nothing/module.json")),
            m(
                "write_text",
                p("utf/module.json"),
                {"hex": "ff fe 00 41".replace(" ", "")},
            ),
            m("read_text", p("utf/module.json")),
            m("damage_of", p("Stick A/module.json")),
            m("damage_of", p("bad/module.json")),
            m("damage_of", p("nothing/module.json")),
            m("damage_of", p("utf/module.json")),
            m("report_refused", p("bad/module.json"), "it is not valid JSON"),
            m(
                "trace",
                "SAVE",
                "Device Mapping Editor",
                "save",
                "somewhere/module.json",
                "ok",
            ),
            m("warn", "a line for the system log"),
        ],
    },
    {
        "name": "named_refs_and_image_names",
        "setup": stick("Stick A", KEY_A),
        "ops": [
            m(
                "named_refs",
                {
                    "doc": {
                        "device": "Stick A",
                        "nodes": [
                            image_node("pictures/a.png"),
                            image_node("pictures/b.png", plane="foreground"),
                            {"kind": "draw", "shape": "rect"},
                        ],
                        "deviceImage": "pictures/device-image.png",
                    }
                },
            ),
            m(
                "named_refs",
                {"doc": {"device": "vJoy 1", "nodes": [image_node("pictures/a.png")]}},
            ),
            m("named_refs", {"doc": {}}),
            m("device_image_name", "C:/pics/Photo.PNG"),
            m("device_image_name", "x.jpeg"),
            m("device_image_name", "x.gif"),
            m("device_image_name", "x"),
            m("device_image_name", ""),
            m("device_image_name", ".png"),
            m("device_image_name", "a.b.WEBP"),
        ],
    },
    {
        "name": "pictures_staged_and_saved",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                nodes=[image_node("pictures/a.png")],
                pics={"a.png": PIC1, "unused.png": PIC2},
            ),
            "ext/src.png": PIC3,
            "ext/other/b.png": PIC_BG,
        },
        "ops": [
            m("begin_edit", *A, ""),
            m("stage_picture", *A, {"hex": PIC3["hex"]}, "My Pic.png", ""),
            m("stage_picture", *A, p("ext/src.png"), "from-disk.png", ""),
            m("stage_picture", *A, p("ext/none.png"), "missing.png", ""),
            m("stage_picture", *A, {"hex": PIC2["hex"]}, "device-photo.png", ""),
            m("stage_copied", *A, p("Stick A"), ["pictures/a.png"], ""),
            m("stage_copied", *A, p("Stick A"), ["pictures/none.png"], ""),
            m("picture_size", p("Stick A"), "pictures/a.png"),
            m("picture_size", p("Stick A"), "pictures/none.png"),
            m("picture_size", "", "pictures/a.png"),
            m(
                "commit_edit",
                *A,
                change(
                    nodes=[
                        image_node("pictures/a.png"),
                        image_node("pictures/My Pic.png"),
                    ]
                ),
                "",
                "Device Mapping Editor",
            ),
            m("put_picture_at", p("Stick A/pictures/direct.png"), p("ext/other/b.png")),
            m("put_picture_at", p("Stick A/pictures/direct2.png"), p("ext/none.png")),
            m("write_bytes", p("Stick A/export.bin"), PIC1),
            m("write_bytes", p("Stick A/deep/er/export.bin"), PIC2),
            m("remove_unused_pictures", *A),
            m("picture_size", p("Stick A"), "pictures/My Pic.png"),
        ],
    },
    {
        "name": "an_edit_is_cancelled_and_one_is_recovered",
        "setup": stick("Stick A", KEY_A, pics={"a.png": PIC1}),
        "ops": [
            m("begin_edit", *A, "Library"),
            m("stage_picture", *A, {"hex": PIC3["hex"]}, "gone.png", "Library"),
            m("cancel_edit", *A, "Library"),
            m("recover_edit", *A, "Library"),
            m("begin_edit", *A, ""),
            m("stage_picture", *A, {"hex": PIC2["hex"]}, "kept.png", ""),
            m("recover_edit", *A, ""),
            m("commit_edit", *A, NOCHANGE, "", "Device Mapping Editor"),
            m("recover_edit", *A, ""),
        ],
    },
    {
        "name": "a_damaged_module_file_refuses_the_save",
        "setup": {
            **stick("Stick A", KEY_A, pics={"a.png": PIC1}),
            "Stick A/module.json": "{ not json",
        },
        "ops": [
            m(
                "update_path",
                p("Stick A/module.json"),
                change(x=1),
                "Device Mapping Editor",
            ),
            m("commit_edit", *A, change(x=1), "", "Device Mapping Editor"),
            m("damage_of", p("Stick A/module.json")),
        ],
    },
    {
        "name": "update_path_writes_what_changed",
        "setup": stick("Stick A", KEY_A),
        "ops": [
            m(
                "update_path",
                p("Stick A/module.json"),
                change(note="hello"),
                "Device Mapping Editor",
            ),
            m(
                "update_path",
                p("Stick A/module.json"),
                NOCHANGE,
                "Device Mapping Editor",
            ),
            m(
                "update_path",
                p("Stick A/module.json"),
                change(note="again"),
                "Template",
            ),
            m("read_path", p("Stick A/module.json")),
            m("update_path", p("Stick New/module.json"), change(a=1), "Template"),
        ],
    },
    {
        "name": "the_photo_makers_store",
        "setup": {
            **stick(
                "Stick A",
                KEY_A,
                nodes=[image_node("pictures/bg.png")],
                pics={"bg.png": PIC_BG},
            ),
            **stick("Stick B", KEY_B),
            **stick(
                "Stick D",
                KEY_D,
                nodes=[image_node("pictures/bg.png")],
                pics={"bg.png": PIC_BG, "device-photo.png": blob(3, 3, 9, BG_KEY)},
            ),
        },
        "ops": [
            ph("device_dir", *A),
            ph("device_dir", "Stick New", "{CCCCCCCC-0000-4000-8000-000000000003}"),
            ph("device_dirs"),
            ph("read_doc", p("Stick A")),
            ph("read_doc", p("Stick B")),
            ph("read_doc", p("No Folder")),
            ph("background_key", "@doc:Stick A", p("Stick A")),
            ph("device_photo_key", p("Stick A")),
            ph("device_photo_exists", p("Stick A")),
            ph("temp_dir"),
            ph("local_file_url", p("Stick A/pictures/my photo.png")),
            ph("local_file_url", p("work/a#b%c.png")),
            ph("notify_module_files"),
            ph("log_exception", "Device photo failed"),
            ph("warn", "a warning"),
            ph("device_photo_key", p("Stick D")),
            ph("device_photo_exists", p("Stick D")),
            ph("write_device_photo", p("Stick B"), PIC1),
            ph("device_photo_key", p("Stick B")),
            ph("write_device_photo", p("Stick B"), blob(3, 3, 9, "other")),
            ph("device_photo_key", p("Stick B")),
            ph("remove_device_photo", p("Stick D")),
            ph("remove_device_photo", p("Stick D")),
            ph("device_photo_exists", p("Stick D")),
            ph("remove_device_photo", p("Stick B")),
            ph("start_delay_ms"),
            ph("job_timeout_ms"),
            ph("token_shape"),
        ],
    },
    {
        "name": "the_photo_from_two_renders",
        "setup": {
            "work/black.png": BLACK,
            "work/white.png": WHITE,
            "work/white-small.png": WHITE_SMALL,
            "work/broken.png": "not a picture",
        },
        "ops": [
            ph("with_key", p("work/black.png"), p("work/white.png"), "key-123"),
            ph("with_key", p("work/black.png"), p("work/white-small.png"), "key-123"),
            ph("with_key", p("work/black.png"), p("work/none.png"), "key-123"),
            ph("with_key", p("work/broken.png"), p("work/white.png"), "key-123"),
        ],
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


def _put_files(base: Path, files: dict) -> None:
    for rel, data in files.items():
        target = base / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        raw = bytes.fromhex(data["hex"]) if isinstance(data, dict) else data.encode()
        target.write_bytes(raw)


def run() -> list[dict[str, Any]]:
    from PySide6 import QtGui

    from gremlin import history_modules
    from gremlin.modules import module_file as module_file_io
    from gremlin.modules import registry, store
    from gremlin.ui import rust_install

    app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
    assert app.platformName() == "offscreen", app.platformName()
    import gremlin.activity_log as activity_log

    out: list[dict[str, Any]] = []
    for case in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            top = Path(tmp).resolve()
            root = top / "modules"
            root.mkdir()
            setup = case["setup"]
            _put_files(
                top, {k: v for k, v in setup.items() if k.startswith(("ext/", "work/"))}
            )
            _put_files(
                root,
                {k: v for k, v in setup.items() if not k.startswith(("ext/", "work/"))},
            )

            def clean(text: str, root: Path = root, top: Path = top) -> str:
                # an OSError's repr doubles the backslashes of a path
                text = str(text).replace("\\\\", "\\").replace("\\", "/")
                return text.replace(root.as_posix(), "<root>").replace(
                    top.as_posix(), "<top>"
                )

            def abs_of(rel: str, root: Path = root, top: Path = top) -> str:
                if rel == "":
                    return ""
                base = top if rel.startswith(("ext/", "work/")) else root
                return str(base / rel)

            events: list = []
            real = {
                "folder": store.folder,
                "trace": registry.trace,
                "act": activity_log.trace,
                "dirs": store._dirs_changed,
                "saved": store._saved,
                "reload": store._reload_internal,
                "refused": module_file_io.report_refused,
                "before": history_modules.before_change,
                "note": history_modules.note_write,
                "deleting": history_modules.deleting,
                "notify": store.notify_module_files,
            }
            handler = _Lines(events, clean)
            logger = logging.getLogger("system")
            logger.addHandler(handler)
            store.folder = lambda root=root: root  # type: ignore[assignment]

            def trace(action, window, function, path, result):  # noqa: ANN001, ANN202
                events.append(
                    ["trace", action, window, function, clean(str(path)), result]
                )

            registry.trace = trace  # type: ignore[assignment]
            activity_log.trace = trace  # type: ignore[assignment]

            def dirs() -> None:
                events.append(["dirs_changed"])
                real["dirs"]()

            store._dirs_changed = dirs  # type: ignore[assignment]
            store._saved = lambda: events.append(["saved"])  # type: ignore[assignment]
            store._reload_internal = lambda path: events.append(  # type: ignore[assignment]
                ["reload_internal", clean(str(path))]
            )
            store.notify_module_files = lambda: events.append(["notify_module_files"])  # type: ignore[assignment]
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
            map_store = rust_install._ProfileHardwareBackend()
            photo_store = rust_install._PhotoBackend()
            try:
                for op in case["ops"]:
                    results.append(
                        _do(op, map_store, photo_store, store, abs_of, clean, case)
                    )
            finally:
                logger.removeHandler(handler)
                store.folder = real["folder"]  # type: ignore[assignment]
                registry.trace = real["trace"]  # type: ignore[assignment]
                activity_log.trace = real["act"]  # type: ignore[assignment]
                store._dirs_changed = real["dirs"]  # type: ignore[assignment]
                store._saved = real["saved"]  # type: ignore[assignment]
                store._reload_internal = real["reload"]  # type: ignore[assignment]
                store.notify_module_files = real["notify"]  # type: ignore[assignment]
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


def _arg(value: Any, abs_of: Any, case: dict) -> Any:  # noqa: ANN401
    if isinstance(value, dict):
        if "p" in value:
            return abs_of(value["p"])
        if "hex" in value:
            return bytes.fromhex(value["hex"])
        if "doc" in value:
            return json.dumps(value["doc"])
        if "change" in value or "nochange" in value:
            return value
    if isinstance(value, str) and value.startswith("@doc:"):
        return json.dumps(_doc_of(case, value[5:]))
    return value


def _doc_of(case: dict, folder: str) -> Any:  # noqa: ANN401
    return json.loads(case["setup"][f"{folder}/module.json"])


def _callable(spec: dict) -> Any:  # noqa: ANN401
    def make(doc: dict) -> object:
        if spec.get("nochange"):
            return False
        doc.update(spec["change"])
        return None

    return make


def _norm(value: Any, clean: Any) -> Any:  # noqa: ANN401
    if isinstance(value, bytes):
        return {"sha1": hashlib.sha1(value).hexdigest()[:16], "len": len(value)}
    if isinstance(value, str):
        return clean(value)
    if isinstance(value, tuple | list):
        return [_norm(v, clean) for v in value]
    if isinstance(value, dict):
        return {k: _norm(v, clean) for k, v in sorted(value.items())}
    if isinstance(value, set | frozenset):
        return sorted(_norm(v, clean) for v in value)
    return value


def _do(  # noqa: PLR0911, PLR0912, C901, PLR0913, PLR0917
    op: list,
    map_store: Any,
    photo_store: Any,
    store: Any,
    abs_of: Any,
    clean: Any,
    case: dict,  # noqa: ANN401
) -> Any:  # noqa: ANN401
    which, method, *raw = op
    args = [_arg(a, abs_of, case) for a in raw]
    target = map_store if which == "map" else photo_store
    if method == "write_text":
        path = Path(args[0])
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(args[1])
        return None
    if method == "token_shape":
        token = photo_store.new_token()
        return [len(token), all(c in "0123456789abcdef" for c in token)]
    if method in ("update_path", "commit_edit"):
        # the change is the third argument of commit_edit and the second of update_path
        index = 1 if method == "update_path" else 2
        args[index] = _callable(raw[index])
    if method == "stage_picture":
        # (name, guid, src, as_name, owner): bytes stay bytes, a path stays text
        pass
    if method == "with_key":
        result = photo_store.with_key(*args)
        return _norm(result, clean) if result is not None else None
    if method == "write_bytes":
        args[1] = bytes(args[1])
    try:
        result = getattr(target, method)(*args)
    except Exception as exc:  # noqa: BLE001 - recorded, so a surprise shows in the golden file
        return ["raised", type(exc).__name__, clean(str(exc))]
    if method in ("read_path", "read_doc"):
        return json.loads(result)
    return _norm(result, clean)


def main() -> None:
    cases = run()
    text = json.dumps(cases, indent=1, ensure_ascii=False) + "\n"
    if "--check" in sys.argv:
        sys.exit(0 if EXPECTED.read_text(encoding="utf-8") == text else 1)
    EXPECTED.write_text(text, encoding="utf-8")
    print(f"wrote {EXPECTED} ({len(cases)} cases)")


if __name__ == "__main__":
    main()
