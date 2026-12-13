# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of the module store's device-folder writers for stage J1-E's
finish (`core/src/module_folders.rs`: ensure_device_dir, rename_device_dir,
sync_dir_name, delete): each case sets up a modules folder, runs one call of
`gremlin.modules.store` and records its result, the events the store raised in
order (the live debug log's trace line, the folder index reset, the burst
notice, the claims refresh) and the folder's files afterwards.

`module_folders_expected.json` was made by the Python of commit 4cb9187a. Run it
from a checkout of that commit
(`git worktree add --detach <dir> 4cb9187a`, then from <dir>):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_module_folders_expected.py --old

and copy the file back (also to the Rust test data below). Without `--old` the run
uses the current module (`--check` compares it with the golden file).
`native/crates/core/src/module_folders/tests.rs` replays the cases on the Rust
owner. Never run with the real data folder.
"""

from __future__ import annotations

import json
import logging
import sys
import tempfile
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "module_folders_expected.json"
RUST_COPY = ROOT / "native/crates/core/src/module_folders/testdata/expected.json"

GUID_A = "{AAAAAAAA-0000-4000-8000-000000000001}"
GUID_B = "{BBBBBBBB-0000-4000-8000-000000000002}"
STICK_DOC = {"kind": "control.hardware", "device": "Stick", "nodes": []}


def _id_doc(key: str, name: str) -> str:
    return json.dumps({"format": 1, "id": key, "name": name}, indent=2) + "\n"


def _module(name: str, guid: str) -> str:
    doc = dict(STICK_DOC, device=name, boundGuidLocal=guid)
    return json.dumps(doc, indent=2) + "\n"


# (name, setup {relative path: text}, operation)
CASES: list[dict[str, Any]] = [
    {"name": "ensure_new_folder", "setup": {}, "ops": [["ensure", "Stick A", GUID_A]]},
    {
        "name": "ensure_twice",
        "setup": {},
        "ops": [["ensure", "Stick A", GUID_A], ["ensure", "Stick A", GUID_A]],
    },
    {
        "name": "ensure_fills_a_missing_id_file",
        "setup": {"Stick A/module.json": _module("Stick A", GUID_A.strip("{}"))},
        "ops": [["ensure", "Stick A", GUID_A]],
    },
    {
        "name": "ensure_name_only_output",
        "setup": {},
        "ops": [["ensure", "vJoy 1", ""]],
    },
    {
        "name": "sync_renames_the_folder",
        "setup": {
            "Old Name/device.json": _id_doc(GUID_A.strip("{}"), "Old Name"),
            "Old Name/module.json": _module("Old Name", GUID_A.strip("{}")),
        },
        "ops": [["sync", "New Name", GUID_A]],
    },
    {
        "name": "sync_takes_the_next_free_number",
        "setup": {
            "Old/device.json": _id_doc(GUID_A.strip("{}"), "Old"),
            "New Name/device.json": _id_doc(GUID_B.strip("{}"), "New Name"),
        },
        "ops": [["sync", "New Name", GUID_A]],
    },
    {
        "name": "sync_leaves_a_matching_folder",
        "setup": {"Stick A/device.json": _id_doc(GUID_A.strip("{}"), "Stick A")},
        "ops": [["sync", "Stick A", GUID_A]],
    },
    {
        "name": "sync_without_a_folder",
        "setup": {},
        "ops": [["sync", "Stick A", GUID_A]],
    },
    {
        "name": "rename_to_an_alias",
        "setup": {
            "Stick/device.json": _id_doc(GUID_A.strip("{}"), "Stick"),
            "Stick/module.json": _module("Stick", GUID_A.strip("{}")),
        },
        "ops": [["rename", "Stick", GUID_A, "My   Stick"]],
    },
    {
        "name": "rename_without_a_folder",
        "setup": {},
        "ops": [["rename", "Stick", GUID_A, "My Stick"]],
    },
    {
        "name": "rename_fixes_the_shown_name_in_the_id_file",
        "setup": {"Stick/device.json": _id_doc(GUID_A.strip("{}"), "Other")},
        "ops": [["rename", "Stick", GUID_A, "Stick"]],
    },
    {
        "name": "delete_the_file_keeps_the_folder",
        "setup": {
            "Stick/device.json": _id_doc(GUID_A.strip("{}"), "Stick"),
            "Stick/module.json": _module("Stick", GUID_A.strip("{}")),
            "Stick/pictures/a.png": "png",
        },
        "ops": [["delete", "Stick", GUID_A, False, "Tester"]],
    },
    {
        "name": "delete_the_device_takes_the_folder_and_its_edit_folders",
        "setup": {
            "Stick/device.json": _id_doc(GUID_A.strip("{}"), "Stick"),
            "Stick/module.json": _module("Stick", GUID_A.strip("{}")),
            "Stick/pictures/a.png": "png",
            f"cache/edit/{GUID_A.strip('{}')}/work.txt": "w",
            f"cache/edit-win/{GUID_A.strip('{}')}/work.txt": "w",
            f"cache/edit/{GUID_B.strip('{}')}/work.txt": "other",
        },
        "ops": [["delete", "Stick", GUID_A, True, "Tester"]],
    },
    {
        "name": "delete_with_no_folder",
        "setup": {},
        "ops": [["delete", "Stick", GUID_A, True, "Tester"]],
    },
    {
        "name": "delete_with_no_module_file",
        "setup": {"Stick/device.json": _id_doc(GUID_A.strip("{}"), "Stick")},
        "ops": [["delete", "Stick", GUID_A, False, "Tester"]],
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
        self.sink.append(["log", record.levelname, self.clean(text)])


def _tree(root: Path) -> dict[str, str]:
    found: dict[str, str] = {}
    for path in sorted(root.rglob("*")):
        rel = path.relative_to(root).as_posix()
        found[rel] = "<dir>" if path.is_dir() else path.read_text(encoding="utf-8")
    return found


def run() -> list[dict[str, Any]]:
    from gremlin.modules import registry, store

    out: list[dict[str, Any]] = []
    for case in CASES:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve() / "modules"
            root.mkdir()
            for rel, text in case["setup"].items():
                target = root / rel
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text, encoding="utf-8", newline="")

            def clean(text: str, root: Path = root) -> str:
                return str(text).replace(str(root), "<root>").replace("\\", "/")

            events: list = []
            real = {
                "folder": store.folder,
                "trace": registry.trace,
                "dirs": store._dirs_changed,
                "notify": store.notify_module_files,
                "saved": store._saved,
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
            store.notify_module_files = lambda: events.append(["notify"])  # type: ignore[assignment]
            store._saved = lambda: events.append(["saved"])  # type: ignore[assignment]
            store._dirs_changed()
            events.clear()
            results: list = []
            try:
                for op in case["ops"]:
                    kind = op[0]
                    if kind == "ensure":
                        made = store.ensure_device_dir(op[1], op[2])
                        results.append(clean(str(made)))
                    elif kind == "sync":
                        store.sync_dir_name(op[1], op[2])
                        results.append(None)
                    elif kind == "rename":
                        ok, why = store.rename_device_dir(op[1], op[2], op[3])
                        results.append([ok, clean(why)])
                    elif kind == "delete":
                        results.append(
                            clean(
                                store.delete(
                                    op[1], op[2], pictures=op[3], who=op[4]
                                )
                            )
                        )
                    else:
                        raise AssertionError(kind)
            finally:
                logger.removeHandler(handler)
                store.folder = real["folder"]  # type: ignore[assignment]
                registry.trace = real["trace"]  # type: ignore[assignment]
                store._dirs_changed = real["dirs"]  # type: ignore[assignment]
                store.notify_module_files = real["notify"]  # type: ignore[assignment]
                store._saved = real["saved"]  # type: ignore[assignment]
                store._dirs_changed()
            out.append(
                {
                    "name": case["name"],
                    "setup": case["setup"],
                    "ops": case["ops"],
                    "results": results,
                    "events": events,
                    "tree": _tree(root),
                }
            )
    return out


def main() -> None:
    sys.path.insert(0, str(Path.cwd() if "--old" in sys.argv else ROOT))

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
