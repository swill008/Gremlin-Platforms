# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of `gremlin.config.Configuration` for stage J1-F (the settings
file owner moves to Rust, D-RUST-J-HANDOVER): one fixed run of the public API,
recording what a caller can see: results and errors, the file's bytes after
each save, the activity-trace calls, the History records, the system log lines
and the notices, in order.

`config_facade_expected.json` was made by the Python `gremlin/config.py` of
commit e7e82cd4 (before the facade):

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_config_facade_expected.py --old

`--old` loads that commit's file with `git show`. Without it the run uses the
current `gremlin.config`; test/unit/test_config_facade.py compares that run
with the golden file. Never run with the real data folder.
"""

from __future__ import annotations

import importlib.util
import json
import logging
import re
import sys
import tempfile
from pathlib import Path
from types import ModuleType
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "config_facade_expected.json"
OLD_COMMIT = "e7e82cd4"

_STAMP = re.compile(r"\.bad-\d{8}-\d{6}")


def load_old() -> ModuleType:
    """The settings module as it was before the facade."""
    sys.path.insert(0, str(ROOT / "test"))
    import proc_tree  # type: ignore[import-not-found]

    text = proc_tree.run(
        ["git", "show", f"{OLD_COMMIT}:gremlin/config.py"],
        cwd=ROOT,
        timeout=60,
        text=True,
        encoding="utf-8",
    ).stdout
    folder = Path(tempfile.mkdtemp(prefix="old_config_"))
    path = folder / "old_gremlin_config.py"
    path.write_text(text, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("old_gremlin_config", path)
    assert spec and spec.loader
    module = importlib.util.module_from_spec(spec)
    sys.modules["old_gremlin_config"] = module
    spec.loader.exec_module(module)
    return module


class _Lines(logging.Handler):
    def __init__(self, sink: list) -> None:
        super().__init__(logging.DEBUG)
        self.sink = sink

    def emit(self, record: logging.LogRecord) -> None:
        text = _STAMP.sub(".bad-STAMP", record.getMessage())
        self.sink.append(["log", record.levelname, text.replace(self.folder, "<dir>")])

    folder = ""


def run(config: ModuleType, folder: Path) -> list:
    """The fixed run; every observable thing as one list, in order."""
    from gremlin import deferred_write, history
    from gremlin.common import SingletonMetaclass
    from gremlin.signal import signal
    from gremlin.types import HatDirection, PropertyType

    out: list[Any] = []
    here = str(folder)

    def clean(text: str) -> str:
        return _STAMP.sub(".bad-STAMP", text).replace(here, "<dir>")

    path = folder / "configuration.json"
    config._config_file_path = str(path)
    config._damaged_copy = ""
    config._write_failure_told = False

    handler = _Lines(out)
    handler.folder = here
    system = logging.getLogger("system")
    old_level, old_propagate = system.level, system.propagate
    system.setLevel(logging.DEBUG)
    system.addHandler(handler)

    def trace(
        action: str, window: str, function: str, where: object, result: str
    ) -> None:
        out.append(["trace", action, window, function, clean(str(where)), result])

    def title(name: str, key: str) -> str:
        out.append(["title", name, key])
        return name.upper()

    real_record = history.record
    # No Qt scheduler: a save asked for is written at once, whatever ran before.
    real_scheduler = deferred_write._scheduler
    deferred_write._scheduler = lambda: None  # type: ignore[assignment]

    def record(*args: object) -> None:
        out.append(["history", clean(json.dumps(args, sort_keys=True))])

    history.record = record  # type: ignore[assignment]
    config.use(trace=trace, title=title)
    def on_notice(head: str, text: str) -> None:
        out.append(["notice", head, clean(text)])

    signal.showNotification.connect(on_notice)

    def call(name: str, function: Any, *args: Any) -> Any:  # noqa: ANN401
        try:
            result = function(*args)
        except Exception as e:  # noqa: BLE001
            out.append(["raised", name, type(e).__name__, clean(str(e))])
            return None
        out.append(["result", name, clean(repr(result))])
        return result

    def file_text(label: str) -> None:
        out.append(
            ["file", label, path.read_text(encoding="utf-8") if path.exists() else None]
        )

    try:
        SingletonMetaclass._instances.pop(config.Configuration, None)
        cfg = config.Configuration()
        file_text("first run")
        r = cfg.register
        T = PropertyType
        r("global", "general", "dark-mode", T.Bool, True, "Dark", {}, True)
        r(
            "global",
            "general",
            "log-level",
            T.Selection,
            "info",
            "",
            {"valid_options": ["info", "debug"]},
            True,
        )
        r(
            "global",
            "general",
            "ui-scale",
            T.Int,
            100,
            "",
            {"min": 50, "max": 200},
            True,
        )
        r(
            "global",
            "general",
            "tempo",
            T.Float,
            0.25,
            "",
            {"min": 0.0, "max": 1e-05},
            True,
        )
        r("global", "general", "name", T.String, "caf\u00e9 \u65e5\u672c", "", {}, True)
        r("profile", "automation", "folder", T.Path, "", "", {"is_folder": True}, True)
        r(
            "profile",
            "automation",
            "hat",
            T.HatDirection,
            HatDirection.NorthEast,
            "",
            {},
            False,
        )
        r(
            "profile",
            "automation",
            "entries-auto-loading",
            T.List,
            [["a.xml", "x.exe", True]],
            "",
            {},
            True,
        )
        r(
            "profile",
            "automation",
            "table",
            T.Dict,
            {"b": 1, "a": [1.5, None]},
            "",
            {},
            False,
        )
        r("display", "hidhide", "managed", T.Bool, False, "", {}, False)
        r(
            "display",
            "hidhide",
            "window-width",
            T.Int,
            800,
            "",
            {"min": 1, "max": 9999},
            False,
        )
        r("display", "hidhide", "keep", T.Bool, True, "", {}, False)
        r("global", "screen-saver-mode", "enabled", T.Bool, False, "", {}, True)
        r("global", "internal", "seen", T.Bool, False, "", {}, True)
        file_text("registered")
        # errors, in the order the old code checked them
        call("bad section", r, "Bad", "g", "n", T.Bool, True, "", {})
        call("bad group", r, "s", "G_", "n", T.Bool, True, "", {})
        call("bad name", r, "s", "g", "N N", T.Bool, True, "", {})
        call("unsupported type", r, "s", "g", "n", T.UUID, "x", "", {})
        call("missing min", r, "s", "g", "n", T.Int, 1, "", {"max": 3})
        call("wrong min", r, "s", "g", "n", T.Int, 1, "", {"min": "a", "max": 3})
        call("wrong float", r, "s", "g", "n", T.Float, 1.0, "", {"min": 1, "max": 3.0})
        call("no options", r, "s", "g", "n", T.Selection, "a", "", {})
        call("no folder flag", r, "s", "g", "n", T.Path, "", "", {})
        call("missing key", cfg.set, "s", "g", "nope", 1)
        call("wrong type", cfg.set, "global", "general", "ui-scale", "wide")
        call("wrong type 2", cfg.set, "global", "general", "dark-mode", [1])
        call("wrong type 3", cfg.set, "global", "general", "dark-mode", None)
        call("get missing", cfg.value, "s", "g", "nope")
        call("get bad field", cfg.get, "global", "general", "name", "nothing")
        # reads
        for key in [
            ("global", "general", "dark-mode"),
            ("global", "general", "ui-scale"),
            ("global", "general", "tempo"),
            ("global", "general", "name"),
            ("profile", "automation", "folder"),
            ("profile", "automation", "hat"),
            ("profile", "automation", "entries-auto-loading"),
            ("profile", "automation", "table"),
        ]:
            call(f"value {key[2]}", cfg.value, *key)
            call(f"type {key[2]}", cfg.data_type, *key)
            call(f"props {key[2]}", cfg.properties, *key)
            call(f"expose {key[2]}", cfg.expose, *key)
            call(f"description {key[2]}", cfg.description, *key)
        call("exists", cfg.exists, "global", "general", "name")
        call("not exists", cfg.exists, "global", "general", "other")
        call("count", cfg.count)
        call("sections", cfg.sections)
        call("sections all", cfg.sections, False)
        call("groups", cfg.groups, "global")
        call("groups all", cfg.groups, "global", False)
        call("entries", cfg.entries, "global", "general")
        call("entries all", cfg.entries, "display", "hidhide", False)
        call(
            "title of changes",
            config.settings_history_title,
            ["a/b/ui-scale", "c/d/ui-scale", "x/y/name"],
        )
        # changes
        for step, (key, value) in enumerate(
            [
                (("global", "general", "dark-mode"), False),
                (("global", "general", "ui-scale"), 125),
                (("global", "general", "ui-scale"), 125),
                (("global", "general", "tempo"), 1e-05),
                (("global", "general", "name"), "two \u00e9"),
                (("profile", "automation", "folder"), Path("C:/x/../y")),
                (("profile", "automation", "hat"), HatDirection.South),
                (
                    ("profile", "automation", "entries-auto-loading"),
                    [["b.xml", "y.exe", False]],
                ),
                (("profile", "automation", "table"), {"z": {"q": 2}}),
                (("display", "hidhide", "window-width"), 640),
                (("display", "hidhide", "keep"), False),
                (("global", "general", "log-level"), "debug"),
                (("global", "screen-saver-mode", "enabled"), True),
                (("global", "internal", "seen"), True),
            ]
        ):
            call(f"set {step}", cfg.set, *key, value)
            cfg.save_now()
            file_text(f"after set {step}")
        # calibration
        import uuid as uuid_module

        device = uuid_module.UUID("6c3d1e20-1111-2222-3333-444455556666")
        call("calibration default", cfg.get_calibration, device, 3)
        call("init calibration", cfg.init_calibration, device, 3)
        call(
            "set calibration", cfg.set_calibration, device, 3, (-100, -1, 1, 100, False)
        )
        call("get calibration", cfg.get_calibration, device, 3)
        cfg.save_now()
        file_text("calibrated")
        # a new object reads the file back, as the next start does
        SingletonMetaclass._instances.pop(config.Configuration, None)
        config._write_failure_told = False
        again = config.Configuration()
        call("count again", again.count)
        for key in [
            ("global", "general", "ui-scale"),
            ("profile", "automation", "folder"),
            ("profile", "automation", "hat"),
            ("profile", "automation", "table"),
            ("global", "general", "tempo"),
            ("global", "general", "dark-mode"),
        ]:
            call(f"read {key[2]}", again.value, *key)
            call(f"read type {key[2]}", again.data_type, *key)
        call("read calibration", again.get_calibration, device, 3)
        # purge: nothing registered yet, so every setting but calibration goes
        call("purge", again.purge_unused)
        file_text("purged")
        call("count purged", again.count)
        # unreadable files are kept aside
        for label, text in [
            ("garbage", "{not json"),
            ("list", "[1, 2]"),
            ("empty", "  \n"),
        ]:
            path.write_text(text, encoding="utf-8")
            SingletonMetaclass._instances.pop(config.Configuration, None)
            config._damaged_copy = ""
            broken = config.Configuration()
            call(f"damaged {label} count", broken.count)
            out.append(["damaged", label, bool(config._damaged_copy)])
            call(f"announce {label}", config.announce_damaged_settings)
            out.append(["damaged after", label, config._damaged_copy])
            for kept in sorted(folder.glob("configuration.json.bad-*")):
                out.append(["kept", label, kept.read_text(encoding="utf-8")])
                kept.unlink()
        # entries that can't be read use their default
        path.write_text(
            json.dumps(
                {
                    "s": {
                        "g": {
                            "ok": {
                                "value": "5",
                                "data_type": "int",
                                "properties": {"min": 1, "max": 9},
                                "expose": True,
                            },
                            "bad": {
                                "value": "x",
                                "data_type": "int",
                                "properties": {},
                                "expose": True,
                            },
                            "flag": {
                                "value": "maybe",
                                "data_type": "bool",
                                "properties": {},
                                "expose": True,
                            },
                        },
                        "notdict": 3,
                    },
                    "other": 4,
                }
            ),
            encoding="utf-8",
        )
        SingletonMetaclass._instances.pop(config.Configuration, None)
        partial = config.Configuration()
        call("partial count", partial.count)
        call("partial entries", partial.entries, "s", "g", False)

        # a settings file that cannot be written is told once
        def locked(*_a: object, **_k: object) -> None:
            raise PermissionError(13, "Permission denied")

        config.use(write_text=locked)
        partial.save_now()
        partial.save_now()
        config.use(write_text=config._write_file)
        partial.save_now()
        file_text("rewritten")
    finally:
        history.record = real_record  # type: ignore[assignment]
        deferred_write._scheduler = real_scheduler
        signal.showNotification.disconnect(on_notice)
        system.removeHandler(handler)
        system.setLevel(old_level)
        system.propagate = old_propagate
        SingletonMetaclass._instances.pop(config.Configuration, None)
    return out


def main() -> None:
    sys.path.insert(0, str(ROOT))

    import gremlin.windows_event_hook as _hooks  # noqa: E402

    # No keyboard or mouse hook on this PC, whatever the modules start on import.
    _hooks.enabled = False
    old = "--old" in sys.argv
    if old:
        module = load_old()
    else:
        from gremlin import config as module
    with tempfile.TemporaryDirectory() as folder:
        record = run(module, Path(folder))
    EXPECTED.write_text(
        json.dumps(record, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"wrote {len(record)} records to {EXPECTED}")


if __name__ == "__main__":
    main()
