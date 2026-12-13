# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN001, ANN202

"""Builds native/crates/app/src/history_host/testdata/expected.json: what the Python program
answers where History asks the rest of the program (`history_restore._restore_module`,
`_restore_settings`, `_restore_input`, `device_pack.module_text`, `settings_layout`,
`device_library.history_text`, `PluginManager` names), read by the Rust
`app/src/history_host/tests.rs`.

Recorded per scenario: the setup, the answer (ok, message), the files under the modules folder
afterwards and the module History entries the restore made; for settings the values afterwards;
for inputs the open profile's XML afterwards. Paths are written relative to the run's temporary
folders.

The Python program needs its built Rust module (`gremlin_ui.pyd`); run it from a checkout that
has one (`--repo` names it; default: this checkout):

    python test/golden_files/make_history_host_expected.py --repo <checkout with gremlin_ui.pyd>

It sets a temporary USERPROFILE itself and never loads real vJoy.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
OUT = ROOT / "native/crates/app/src/history_host/testdata/expected.json"
OPS_IN = ROOT / "native/crates/core/src/profile_model/testdata/ops_in.xml"
GUID = "AAAAAAAA-0000-0000-0000-000000000001"
STICK = "11111111-1111-4111-8111-111111111111"


def sha1(data: bytes) -> str:
    return hashlib.sha1(data).hexdigest()


def tree(base: Path) -> dict[str, str]:
    """Each file under base: its text (json) or its SHA-1."""
    out: dict[str, str] = {}
    for item in sorted(base.rglob("*")):
        if not item.is_file():
            continue
        data = item.read_bytes()
        rel = item.relative_to(base).as_posix()
        out[rel] = (
            data.decode("utf-8") if item.suffix == ".json" else "sha1:" + sha1(data)
        )
    return out


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", default=str(ROOT))
    args = parser.parse_args()
    os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="history_host_")
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(Path(args.repo).resolve()))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False

    from gremlin import (
        config,
        device_library,
        device_pack,
        history,
        history_restore,
        settings_layout,
        shared_state,
    )
    from gremlin.modules import store
    from gremlin.plugin_manager import PluginManager
    from gremlin.profile import Profile

    texts = json.loads((HERE / "history_describe.json").read_text(encoding="utf-8"))[
        "host"
    ]

    def couldnt(call):  # noqa: ANN001, ANN202
        """`history_restore.restore`'s `except Exception`."""
        try:
            ok, message = call()
        except Exception as exc:  # noqa: BLE001
            return [False, f"It couldn't be put back: {exc}"]
        return [bool(ok), message]

    # ---- texts: more module documents than the describe golden has -------------------
    docs = [
        (
            {
                "claim": {
                    "buttons": [1, 2],
                    "axes": [1],
                    "hats": [1],
                    "friendly": {
                        "button:1": "Fire",
                        "axis:1": "Roll",
                        "key:30": "Letter",
                        "osc:abc": "Fader",
                    },
                },
                "inputs": [{"uid": "abc", "label": "/fader"}],
            },
            None,
        ),
        (
            {
                "claim": {"buttons": [3]},
                "calibration": {"axes": {"1": {"min": -1.0, "max": 1.0}}},
                "view": {"layout": "stacked", "showPads": True, "meterWidth": 12},
            },
            ["claim", "view"],
        ),
        (
            {
                "layout": {
                    "groups": ["Left"],
                    "order": ["button:1", "axis:2"],
                    "group_of": {"button:1": "Left"},
                },
                "nodes": [
                    {"shape": "image", "plane": "background", "src": "old/photo.png"},
                    {"kind": "chip", "label": "A"},
                ],
            },
            ["layout", "nodes"],
        ),
        (
            {
                "nodes": [
                    {"shape": "image", "plane": "background", "src": "pictures/bg.png"}
                ],
                "deviceImage": "other/dev.jpg",
            },
            ["photo", "deviceImage"],
        ),
        (
            {
                "ui": {
                    "viewPct": 120,
                    "gridSize": 8,
                    "printArea": {"x": 1},
                    "print": {"paper": "A4"},
                }
            },
            ["ui"],
        ),
        (
            {
                "device": "Stick",
                "boundGuidLocal": GUID,
                "flag": True,
                "count": 3,
                "ratio": 1.5,
                "obj": {"a": 1},
                "list": [1],
            },
            None,
        ),
        ({"claim": {"buttons": list(range(1, 60))}}, ["claim"]),
        ({}, None),
    ]
    module_text = []
    for doc, shown in docs:
        # Keyboard keys are named by the program's key table; "Key N" as an unknown id.
        module_text.append(
            {"doc": doc, "shown": shown, "out": device_pack.module_text(doc, shown)}
        )
    texts["moduleTextMore"] = module_text

    plugin_names = []
    for tag in [
        "map-to-vjoy",
        "macro",
        "tempo",
        "no-such-tag",
        "root",
        "response-curve",
    ]:
        try:
            name = str(PluginManager().tag_map[tag].name)
        except Exception:  # noqa: BLE001
            name = tag
        plugin_names.append({"tag": tag, "out": name})
    texts["pluginNameMore"] = plugin_names
    texts["libraryTextMore"] = [
        {"side": side, "out": device_library.history_text(side)}
        for side in [
            {
                "files": [
                    {"file": "x/y.json", "exists": True},
                    {"file": None, "exists": False},
                ]
            },
            {
                "text": '{"devices": [{"name": "A", "setups": [{"name": "s1"}, "junk"]}], "other": 1}',
                "files": [],
            },
            {"text": '{"devices": ["x", 3]}'},
        ]
    ]
    texts["entryTitleMore"] = [
        {"name": name, "key": key, "out": settings_layout.entry_title(name, key)}
        for name, key in [
            ("duration", "double-tap/general/duration"),
            ("duration", "tempo/general/duration"),
            ("keep-days", "global/history/keep-days"),
            ("debug", "global/general/debug"),
            ("my-option", ""),
            ("07-thing", "global/x/07-thing"),
        ]
    ]
    texts["settingsTitleMore"] = [
        {"keys": keys, "out": config.settings_history_title(keys)}
        for keys in [
            ["global/history/keep-days", "global/history/max-megabytes"],
            ["a/b/c", "a/z/c"],
            [],
        ]
    ]

    # ---- module files --------------------------------------------------------------------
    modules_dir = store.folder()
    scenarios = []

    def fresh() -> None:
        history.flush()
        shutil.rmtree(modules_dir, ignore_errors=True)
        history.clear_all()
        modules_dir.mkdir(parents=True, exist_ok=True)

    def module_case(
        name, devices, files, kept, entry, side, doc_text=None, break_module=False
    ):  # noqa: ANN001, ANN202
        fresh()
        for dev_name, guid in devices:
            store.ensure_device_dir(dev_name, guid)
        for rel, data in files.items():
            target = modules_dir / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data.encode("utf-8"))
        made = {}
        scratch = Path(tempfile.mkdtemp(prefix="kept_"))
        for key, data in kept.items():
            file = scratch / f"{key}.png"
            file.write_bytes(data.encode("utf-8"))
            made[key] = history.keep_file(file)
        side = json.loads(json.dumps(side))
        for picture in side.get("pictures") or []:
            if isinstance(picture, dict) and picture.get("kept") in made:
                picture["keptFile"] = made[picture["kept"]]
            elif isinstance(picture, dict):
                picture["keptFile"] = picture.get("kept") or ""
        if break_module:
            # The module file's place is a folder: the write is refused.
            (modules_dir / break_module).mkdir(parents=True, exist_ok=True)
        before = tree(modules_dir)
        result = couldnt(lambda: history_restore._restore_module(entry, side))  # noqa: SLF001
        if "Access is denied: " in result[1]:
            # The OS's words carry a temporary file's name: not the same twice.
            result[1] = (
                result[1].split("Access is denied: ")[0] + "Access is denied: {paths}"
            )
        history.flush()
        after = tree(modules_dir)
        scenarios.append(
            {
                "name": name,
                "devices": devices,
                "files": files,
                "kept": kept,
                "entry": entry,
                "side": side,
                "result": result,
                "before": before,
                "tree": after,
                "entries": [
                    [e.get("area"), e.get("title"), e.get("kind")]
                    for e in history.entries("modules")
                ],
            }
        )

    subject = {"deviceId": GUID, "device": "Test Stick", "fileName": "module.json"}
    module_case(
        "found by id; old refs swapped; pictures put back; one missing",
        [["Test Stick", GUID]],
        {"Test Stick/pictures/a.png": "old-a"},
        {"a": "new-a", "b": "new-b"},
        {"subject": subject},
        {
            "text": json.dumps(
                {
                    "device": "Test Stick",
                    "boundGuidLocal": GUID,
                    "nodes": [
                        {"shape": "image", "src": "test-stick/a.png"},
                        {"kind": "image", "image": "legacy/b.png"},
                    ],
                }
            ),
            "pictures": [
                {"ref": "test-stick/a.png", "kept": "a"},
                {"ref": "legacy/b.png", "kept": "b"},
                {"ref": "pictures/gone.png", "kept": "nope"},
                {"ref": "pictures/device-photo.png", "kept": "nope"},
                "junk",
            ],
        },
    )
    module_case(
        "folder renamed since: found by the entry's device id",
        [["Stick Renamed", GUID]],
        {},
        {},
        {"subject": {"deviceId": GUID, "device": "Old Name"}},
        {"text": json.dumps({"device": "Old Name"})},
    )
    module_case(
        "no folder: made from the device name",
        [],
        {},
        {},
        {"subject": {"deviceId": "name:new stick", "device": "New  Stick"}},
        {"text": json.dumps({"device": "New  Stick"})},
    )
    module_case(
        "no folder, the device id becomes its guid",
        [],
        {},
        {},
        {"subject": {"deviceId": GUID, "fileName": "Made Up.json"}},
        {"text": json.dumps({"boundGuidLocal": ""})},
    )
    module_case(
        "a damaged file is put back as it was",
        [["Test Stick", GUID]],
        {},
        {},
        {"subject": subject},
        {"text": "{ not json"},
    )
    module_case(
        "the module file can't be written: its pictures are put back",
        [["Test Stick", GUID]],
        {"Test Stick/pictures/a.png": "old-a"},
        {"a": "new-a"},
        {"subject": subject},
        {
            "text": json.dumps({"device": "Test Stick", "boundGuidLocal": GUID}),
            "pictures": [{"ref": "pictures/a.png", "kept": "a"}],
        },
        break_module="Test Stick/module.json",
    )

    # ---- settings --------------------------------------------------------------------
    cfg = config.Configuration()
    PT = config.PropertyType
    registered = [
        ["global", "ui", "ui-scale", "float", 1.0, {"min": 0.0, "max": 10.0}],
        ["global", "history", "keep-days", "int", 90, {"min": 1, "max": 1000}],
        ["global", "ui", "flag", "bool", False, {}],
        ["global", "x", "name", "string", "start", {}],
        ["global", "x", "list", "list", [], {}],
    ]
    kinds = {
        "float": PT.Float,
        "int": PT.Int,
        "bool": PT.Bool,
        "string": PT.String,
        "list": PT.List,
    }
    for section, group, name, kind, initial, props in registered:
        cfg.register(section, group, name, kinds[kind], initial, "test", props, True)
    settings = []

    def values() -> dict[str, str]:
        return {
            f"{s}/{g}/{n}": f"{type(cfg.value(s, g, n)).__name__}:{cfg.value(s, g, n)}"
            for s, g, n, *_ in registered
        }

    for name, side in [
        (
            "every kind put back, an unknown key skipped",
            {
                "global/ui/ui-scale": "1.5",
                "global/history/keep-days": "30",
                "global/ui/flag": "True",
                "global/x/name": "hello",
                "global/x/list": ["a", "b"],
                "global/no/such": "1",
            },
        ),
        (
            "numbers of an older entry",
            {
                "global/ui/ui-scale": 1.25,
                "global/history/keep-days": 45,
                "global/ui/flag": True,
            },
        ),
        (
            "a value that can't be read puts back nothing",
            {"global/ui/ui-scale": "2.5", "global/history/keep-days": "x"},
        ),
        ("a bad boolean", {"global/ui/flag": "maybe"}),
        ("a bad float", {"global/ui/ui-scale": "abc"}),
        ("a key with two parts", {"global/ui": "1"}),
        ("nothing", {}),
    ]:
        for section, group, key, kind, initial, _props in registered:
            cfg.set(section, group, key, initial)
        before = values()
        result = couldnt(lambda: history_restore._restore_settings(side))  # noqa: SLF001
        settings.append(
            {
                "name": name,
                "side": side,
                "result": result,
                "before": before,
                "values": values(),
            }
        )

    # ---- inputs --------------------------------------------------------------------------
    inputs = []
    work = Path(tempfile.mkdtemp(prefix="profile_"))
    profile_path = work / "p.xml"
    shutil.copy(OPS_IN, profile_path)
    profile = Profile()
    profile.from_xml(profile_path)
    profile.fpath = str(profile_path)
    shared_state.current_profile = profile
    uid = None
    for key in profile.inputs:
        uid = key
        break
    item = profile.inputs[uid][0]
    snapshot = profile.library.snapshot(item)
    base = {
        "profile": str(profile_path),
        "profileName": "p.xml",
        "deviceId": STICK,
        "inputType": "button",
        "inputId": "1",
        "mode": "Default",
    }

    def input_case(name, subject, side):  # noqa: ANN001, ANN202
        result = couldnt(
            lambda: history_restore._restore_input({"subject": subject}, side)
        )  # noqa: SLF001
        placed = "{PROFILE}" if subject["profile"] == str(profile_path) else "{OTHER}"
        inputs.append(
            {
                "name": name,
                "subject": {**subject, "profile": placed},
                "side": side,
                "result": result,
                "xml": profile._xml_text(False),
            }
        )  # noqa: SLF001

    input_case(
        "another profile is open",
        {**base, "profile": str(work / "other.xml"), "profileName": "other.xml"},
        None,
    )
    input_case(
        "no profile name",
        {**base, "profile": str(work / "other.xml"), "profileName": ""},
        None,
    )
    input_case("an unknown device", {**base, "deviceId": "nonsense"}, None)
    input_case("an unknown input type", {**base, "inputType": "knob"}, None)
    input_case("a bad input id", {**base, "inputId": "x"}, None)
    input_case("a mode the profile lacks", {**base, "mode": "Nope"}, snapshot)
    input_case("no actions: the input is taken out", base, None)
    input_case("the kept actions come back", base, snapshot)
    input_case("an empty snapshot is no actions", {**base, "inputId": "2"}, {})
    inputs_doc = {"snapshot": snapshot, "start": OPS_IN.read_text(encoding="utf-8")}
    shared_state.current_profile = None

    doc = {
        "about": "Made by test/golden_files/make_history_host_expected.py from the Python program",
        "texts": texts,
        "modules": scenarios,
        "settings": settings,
        "registered": registered,
        "inputs": inputs,
        "inputsSetup": inputs_doc,
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(
        json.dumps(doc, indent=1, ensure_ascii=True) + "\n", encoding="utf-8"
    )
    print(f"wrote {OUT}")


if __name__ == "__main__":
    main()
