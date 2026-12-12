# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: E501, ANN202

"""Golden record of `gremlin.device_aliases` for stage J1-D1 (the device names move to
Rust, D-RUST-J-HANDOVER): fixed scenarios of public calls over a faked world (the
settings, the device list, the module store's folders, the device listener, the
system log), recording every call the module makes outside itself, the notices it
sends and the log lines, in order.

`device_aliases_expected.json` was made by the Python `gremlin/device_aliases.py` of
commit 0cb392b4 (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_device_aliases_expected.py --old

`--old` loads that commit's file with `git show`; `--out FILE` writes there instead. Without
`--old` the run uses the current
`gremlin.device_aliases`; test/unit/test_device_aliases_facade.py compares that run with
the golden file and the Rust test (core/src/device_aliases/tests.rs) replays the same
scenarios. Never run with the real data folder.

A scenario is {"name", "app", "ops"}: `app` true runs with a Qt application (the notice
is sent at the event loop's next turn), false without (sent at once). The ops build the
world ("world", "set_rows", "put_back", "input_names", "emit_config") or call the module
("watch", "load", "display_name", "set_alias", "forget", "scanned", "settings_changed",
"notify", "drop_cache"); the event loop is run after each call.
"""

from __future__ import annotations

import importlib.util
import json
import logging
import sys
import tempfile
import uuid
from pathlib import Path
from types import ModuleType, SimpleNamespace
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "device_aliases_expected.json"
OLD_COMMIT = "0cb392b4"

A = "11111111-1111-1111-1111-111111111111"
B = "22222222-2222-2222-2222-222222222222"
C = "33333333-3333-3333-3333-333333333333"
V = "44444444-4444-4444-4444-444444444444"
F = "55555555-5555-5555-5555-555555555555"

WORLD = {
    "devices": {
        A: {"name": "Stick A", "shown": "Stick A", "virtual": False},
        B: {"name": "Stick B", "shown": "Stick B (2)", "virtual": False},
        C: {"name": "", "shown": "Gone Stick", "virtual": None},
        V: {"name": "vJoy Device", "shown": "vJoy 1", "virtual": True},
        F: {"name": "Keyboard", "shown": "Keyboard", "virtual": False},
    },
    "fixed": [F],
    "plugged": [A, B],
    "rename": {},
    "sync": {},
    "listener": True,
}

SCENARIOS = [
    {
        "name": "no application: readers, rename, forget",
        "app": False,
        "ops": [
            ["world", WORLD],
            ["load"],
            ["display_name", A, "Stick A"],
            ["set_alias", A, "My Stick"],
            ["display_name", A.upper(), "Stick A"],
            ["display_name", "{" + A + "}", "default"],
            ["load"],
            ["set_alias", A, "My Stick"],
            ["set_alias", B, "  Two  "],
            ["set_alias", "keyboard", "Typing"],
            ["set_alias", F, "Fixed Keys"],
            ["set_alias", V, "Left vJoy"],
            ["set_alias", A, ""],
            ["set_alias", "", "nothing"],
            ["forget", [B]],
            ["forget", [A, B, F]],
            ["forget", []],
            ["watch"],
            ["notify"],
        ],
    },
    {
        "name": "no application: a folder rename is refused or fails",
        "app": False,
        "ops": [
            [
                "world",
                dict(
                    WORLD,
                    rename={
                        A: ["no", "Folder is in use."],
                        B: ["no", ""],
                        C: ["raise", "disk full"],
                    },
                ),
            ],
            ["set_alias", A, "Blocked"],
            ["set_alias", B, "Blocked too"],
            ["set_alias", C, "Raises"],
            ["load"],
            ["world", dict(WORLD, rename={A: ["ok", ""]})],
            ["set_alias", A, "Allowed"],
            ["set_alias", A, "Allowed"],
            ["load"],
        ],
    },
    {
        "name": "no application: keys that differ in case, braces, junk rows",
        "app": False,
        "ops": [
            ["world", WORLD],
            [
                "set_rows",
                [
                    [A.upper(), "Upper"],
                    ["{" + B + "}", "Braced"],
                    ["x"],
                    "junk",
                    [" keyboard ", " K "],
                    ["", "empty key"],
                    [C, ""],
                    [1, 2],
                ],
            ],
            ["load"],
            ["display_name", A, "d"],
            ["display_name", B, "d"],
            ["display_name", "keyboard", "d"],
            ["display_name", "1", "d"],
            ["set_alias", A.lower(), "Lower"],
            ["load"],
            ["forget", [B, C]],
            ["load"],
        ],
    },
    {
        "name": "application: a burst sends once on the next turn",
        "app": True,
        "ops": [
            ["world", WORLD],
            ["watch"],
            ["set_alias", A, "One"],
            ["set_alias", B, "Two"],
            ["notify"],
            ["notify"],
            ["load"],
        ],
    },
    {
        "name": "application: a put-back and Options > Input names announce",
        "app": True,
        "ops": [
            ["world", dict(WORLD, rename={})],
            ["input_names", "Numerical"],
            ["watch"],
            # One device's name changes at a time: Python walks a set of the names that
            # changed, so with two the order of their folder checks is not fixed.
            ["put_back", [[A, "Back A"]]],
            ["put_back", [[A, "Back A"]]],
            ["put_back", [[A, "Back A"], [B, "Back B"]]],
            ["put_back", [[A, "Back A"]]],
            ["emit_config"],
            ["input_names", "Label"],
            ["emit_config"],
            ["emit_config"],
            ["world", dict(WORLD, sync={B: "boom"})],
            ["put_back", [[A, "Back A"], [B, "Raises on sync"]]],
            ["put_back", [[A, "Back A"]]],
            ["put_back", [[A, "Back A"], [F, "Fixed"]]],
            ["put_back", [[A, "Back A"]]],
            ["put_back", [[A, "Back A"], [V, "Virtual"]]],
            ["put_back", [[A, "Back A"]]],
            ["put_back", []],
        ],
    },
    {
        "name": "application: a device scan announces a changed shown name only",
        "app": True,
        "ops": [
            ["world", WORLD],
            ["watch"],
            ["scanned"],
            ["scanned"],
            [
                "world",
                dict(
                    WORLD,
                    plugged=[A, B],
                    devices=dict(
                        WORLD["devices"],
                        **{
                            B: {
                                "name": "Stick B",
                                "shown": "Stick B (3)",
                                "virtual": False,
                            }
                        },
                    ),
                ),
            ],
            ["scanned"],
            ["world", dict(WORLD, plugged=[B])],
            ["scanned"],
            ["world", dict(WORLD, plugged=[B, A])],
            ["scanned"],
            ["set_alias", A, "Renamed"],
            ["scanned"],
        ],
    },
    {
        "name": "application: no device listener, a scan that cannot be read",
        "app": True,
        "ops": [
            ["world", dict(WORLD, listener=False)],
            ["watch"],
            ["world", dict(WORLD, plugged=["not-a-device"], devices={})],
            ["scanned"],
            ["scanned"],
        ],
    },
    {
        "name": "application: forget announces once, reload after a stale cache",
        "app": True,
        "ops": [
            ["world", WORLD],
            ["set_rows", [[A, "Keep"], [B, "Drop"]]],
            ["watch"],
            ["forget", [B]],
            ["drop_cache"],
            ["load"],
            ["forget", []],
        ],
    },
]


def load_old() -> ModuleType:
    """The names module as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/device_aliases.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_aliases_"))
    path = folder / "old_gremlin_device_aliases.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_device_aliases", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_device_aliases"] = module
    spec.loader.exec_module(module)
    return module


class _Lines(logging.Handler):
    def __init__(self, sink: list) -> None:
        super().__init__(logging.DEBUG)
        self.sink = sink

    def emit(self, record: logging.LogRecord) -> None:
        self.sink.append(["log", record.levelname, record.getMessage()])


def _rows_of(value: object) -> object:
    return json.loads(json.dumps(value, default=str))


def reset(module: ModuleType) -> None:
    """The module as freshly imported (the facade: a new owner)."""
    if hasattr(module, "_owner"):
        module._owner = None  # type: ignore[attr-defined]
        return
    module._CACHE = None
    module._CACHE_RAW = None
    module._ANNOUNCED_RAW = None
    module._ANNOUNCED_INPUT_NAMES = None
    module._SCAN_NAMES = {}
    module._names = module.BurstNotice(module._send_names, module._listen_names)


def run_scenario(module: ModuleType, scenario: dict, app: Any) -> list:  # noqa: ANN401
    """One scenario's events, in order."""
    from PySide6 import QtCore

    from gremlin import device_initialization, event_handler
    from gremlin.modules import device_class, store
    from gremlin.signal import signal

    out: list = []
    world: dict[str, Any] = {}
    config: dict[tuple, Any] = {}
    listeners: list = []

    class FakeConfiguration:
        def exists(self, section: str, group: str, name: str) -> bool:
            out.append(["cfg", "exists"])
            return (section, group, name) in config

        def register(self, section, group, name, kind, default, text, props, expose):  # noqa: ANN001
            out.append(
                ["cfg", "register", section, group, name, kind.name, default, expose]
            )
            config[(section, group, name)] = default

        def value(self, section: str, group: str, name: str) -> object:
            out.append(["cfg", "value", name])
            if (section, group, name) not in config:
                raise KeyError(name)
            return json.loads(json.dumps(config[(section, group, name)]))

        def set(self, section: str, group: str, name: str, value: object) -> None:
            out.append(["cfg", "set", _rows_of(value)])
            config[(section, group, name)] = json.loads(json.dumps(value))
            signal.configChanged.emit()

    def uid_of(uid: object) -> str:
        return str(getattr(uid, "uuid", uid))

    def shown_name(uid: object) -> str:
        out.append(["dev", "shown_name", uid_of(uid)])
        return world["devices"][uid_of(uid)]["shown"]

    def device_name(uid: object) -> str:
        out.append(["dev", "device_name", uid_of(uid)])
        return world["devices"][uid_of(uid)]["name"]

    def device_for_uuid(uid: object) -> object:
        out.append(["dev", "device_for_uuid", uid_of(uid)])
        virtual = world["devices"][uid_of(uid)]["virtual"]
        if virtual is None:
            raise KeyError(uid_of(uid))
        return SimpleNamespace(is_virtual=virtual)

    def joystick_devices() -> list:
        out.append(["dev", "joystick_devices"])
        return [
            SimpleNamespace(device_guid=SimpleNamespace(uuid=uuid.UUID(u)))
            if u.count("-") == 4
            else SimpleNamespace(device_guid=SimpleNamespace(uuid=u))
            for u in world["plugged"]
        ]

    def is_fixed_id(uid: object) -> bool:
        out.append(["dev", "is_fixed_id", uid_of(uid)])
        return uid_of(uid) in world["fixed"]

    def rename_device_dir(name: str, uid: str, shown: str) -> tuple[bool, str]:
        out.append(["store", "rename", name, uid, shown])
        step = world["rename"].get(uid)
        if step is None:
            return True, ""
        if step[0] == "raise":
            raise OSError(step[1])
        return step[0] == "ok", step[1]

    def sync_dir_name(name: str, uid: str) -> None:
        out.append(["store", "sync", name, uid])
        if uid in world["sync"]:
            raise OSError(world["sync"][uid])

    class FakeListener:
        def __init__(self) -> None:
            if not world["listener"]:
                raise RuntimeError("no listener")
            self.device_change_event = SimpleNamespace(connect=self._connect)

        def _connect(self, callback: object) -> None:
            out.append(["listener", "connect"])
            listeners.append(callback)

    patches = [
        (module, "Configuration", FakeConfiguration),
        (device_initialization, "shown_name", shown_name),
        (device_initialization, "device_name", device_name),
        (device_initialization, "device_for_uuid", device_for_uuid),
        (device_initialization, "joystick_devices", joystick_devices),
        (device_class, "is_fixed_id", is_fixed_id),
        (store, "rename_device_dir", rename_device_dir),
        (store, "sync_dir_name", sync_dir_name),
        (event_handler, "EventListener", FakeListener),
    ]
    saved = [(obj, name, getattr(obj, name)) for obj, name, _ in patches]
    for obj, name, value in patches:
        setattr(obj, name, value)

    system = logging.getLogger("system")
    handler = _Lines(out)
    old_level, old_propagate = system.level, system.propagate
    system.setLevel(logging.DEBUG)
    system.propagate = False
    system.addHandler(handler)

    def on_names() -> None:
        out.append(["notice", "deviceNamesChanged"])

    signal.deviceNamesChanged.connect(on_names)
    reset(module)
    if not scenario["app"] and hasattr(module, "_app_instance"):
        # The facade asks the application through this seam; the old module asked Qt.
        saved.append((module, "_app_instance", module._app_instance))
        module._app_instance = lambda: None

    def settle() -> None:
        if scenario["app"]:
            for _ in range(3):
                QtCore.QCoreApplication.processEvents()

    def call(name: str, function: Any, *args: Any) -> None:  # noqa: ANN401
        out.append(["op", name, *[_rows_of(a) for a in args]])
        try:
            result = function(*args)
        except Exception as e:  # noqa: BLE001
            out.append(["raised", type(e).__name__, str(e)])
        else:
            out.append(["result", _rows_of(result)])
        settle()

    try:
        for op in scenario["ops"]:
            kind, args = op[0], op[1:]
            if kind == "world":
                world.update(json.loads(json.dumps(args[0])))
            elif kind == "set_rows":
                config[("devices", "display", "aliases")] = json.loads(
                    json.dumps(args[0])
                )
            elif kind == "put_back":
                config[("devices", "display", "aliases")] = json.loads(
                    json.dumps(args[0])
                )
                out.append(["op", "put_back", _rows_of(args[0])])
                signal.configChanged.emit()
                settle()
            elif kind == "input_names":
                config[("ui", "general", "display-mode")] = args[0]
            elif kind == "emit_config":
                out.append(["op", "emit_config"])
                signal.configChanged.emit()
                settle()
            elif kind == "watch":
                call("watch", lambda: module.watch_names() is not None)
            elif kind == "load":
                call("load", lambda: [list(i) for i in module._load().items()])
            elif kind == "display_name":
                call("display_name", module.display_name, *args)
            elif kind == "set_alias":
                call("set_alias", module.set_alias, *args)
            elif kind == "forget":
                gone = set(args[0])

                def is_gone(uid: str, gone: set = gone) -> bool:
                    return uid.lower() in gone

                call("forget", lambda is_gone=is_gone: module.forget(is_gone))
            elif kind == "scanned":
                call("scanned", module._scanned)
            elif kind == "settings_changed":
                call("settings_changed", module._settings_changed)
            elif kind == "notify":
                call("notify", module.notify_names)
            elif kind == "drop_cache":
                if hasattr(module, "_drop_cache"):
                    module._drop_cache()
                else:
                    module._CACHE = None
                out.append(["op", "drop_cache"])
    finally:
        try:
            signal.deviceNamesChanged.disconnect(on_names)
        except (TypeError, RuntimeError):
            pass
        try:
            signal.configChanged.disconnect(module._settings_changed)
        except (TypeError, RuntimeError, AttributeError):
            pass
        system.removeHandler(handler)
        system.setLevel(old_level)
        system.propagate = old_propagate
        for obj, name, value in saved:
            setattr(obj, name, value)
    return out


def run(module: ModuleType) -> list:
    """Every scenario: {"name", "app", "ops", "events"}."""
    from PySide6 import QtCore

    # The scenarios without an application come first: the old module asks Qt itself, so it
    # must run them before one exists (a fresh process); the facade has a seam instead.
    app = None
    record = []
    for scenario in SCENARIOS:
        if scenario["app"] and app is None:
            app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])
        events = run_scenario(module, scenario, app)
        record.append({**scenario, "events": events})
    return record


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    old = "--old" in sys.argv
    if old:
        module = load_old()
    else:
        from gremlin import device_aliases as module
    record = run(module)
    target = (
        Path(sys.argv[sys.argv.index("--out") + 1]) if "--out" in sys.argv else EXPECTED
    )
    target.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} scenarios to {target}")


if __name__ == "__main__":
    main()
