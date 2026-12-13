# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Golden record of every setting Python registers (`Configuration().register`),
for the Rust twin `native/crates/core/src/settings_registry.rs` (gaps
WIRE5-SETTINGS-REGISTRY and WIRE4-OPTIONS-REGISTER).

The run swaps `gremlin.config.Configuration` for a recorder, imports every module
that registers at import, calls what the program calls at start
(`register_config_options`, taken from joystick_gremlin.py with `ast` so that file
is never imported) and writes the settings in the order they were first registered:

    set USERPROFILE=%TEMP%\\gs
    python test/golden_files/make_settings_registry_expected.py

The recorder's `exists` answers no, so each option shows the default it is
registered with, not a saved value. Folder defaults are written as `<DATA>` (the
data folder) and `<PROFILE>` (the Gremlin Platforms folder in the user profile) so
the file holds on every PC; the Rust test fills them in.

`test/golden_files/settings_registry_expected.json` is checked by
`core::settings_registry` (Rust test `table_equals_python_golden`). Never run with
the real data folder: it exits on a USERPROFILE that is not temporary.
"""
# NOTE (J3 gate): this generator needs the removed joystick_gremlin.py (its register_config_options is read with ast) and gremlin/ui/shell_option.py, which is gone with the Python
# program (reference/python/ has no shell). It cannot run any more; the golden it
# wrote stays a fixed file.

from __future__ import annotations

import ast
import json
import os
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
EXPECTED = HERE / "settings_registry_expected.json"

# Modules that register when imported (or whose module-level code calls a
# register function), in the order joystick_gremlin imports them.
IMPORT_TIME = [
    "gremlin.audio_player",
    "gremlin.macro",
    "gremlin.mode_manager",
    "gremlin.modules.output",
    "gremlin.tts",
    "gremlin.ui.device",
    "gremlin.ui.shell_option",
    "gremlin.ui.option",
    "gremlin.ui.ui_scale_option",
    "gremlin.ui.windows_scale_option",
    "gremlin.ui.device_map_options",
    "gremlin.ui.screen_saver_mode_model",
    "gremlin.ui.hardware_profile",
    "gremlin.ui.live_debug",
    "gremlin.ui.module_model",
    "gremlin.ui.update_model",
    "gremlin.ui.window_placement",
    "gremlin.ui.highlight_option",
    "gremlin.ui.folder_memory",
    "gremlin.control_api",
    "gremlin.trace",
    "gremlin.hidhide_setup",
    "gremlin.history",
    "gremlin.util",
    "action_plugins.axis_delta",
    "action_plugins.double_tap",
    "action_plugins.macro",
    "action_plugins.smart_toggle",
    "action_plugins.tempo",
]


class Recorder:
    """What `Configuration()` is while the registry is read."""

    _single: Recorder | None = None
    calls: list[dict[str, Any]] = []

    def __new__(cls) -> Recorder:
        if cls._single is None:
            cls._single = super().__new__(cls)
        return cls._single

    def register(
        self,
        section: str,
        group: str,
        name: str,
        data_type: Any,  # noqa: ANN401
        initial_value: Any,  # noqa: ANN401
        description: str,
        properties: dict[str, Any],
        expose: bool = False,
    ) -> None:
        from gremlin.types import PropertyType

        self.calls.append(
            {
                "section": section,
                "group": group,
                "name": name,
                "type": PropertyType.to_string(data_type),
                "default": initial_value,
                "description": description,
                "properties": dict(properties),
                "expose": bool(expose),
            }
        )

    def _find(self, section: str, group: str, name: str) -> dict[str, Any] | None:
        for call in reversed(self.calls):
            if (call["section"], call["group"], call["name"]) == (section, group, name):
                return call
        return None

    def exists(self, section: str, group: str, name: str) -> bool:
        return False

    def value(self, section: str, group: str, name: str) -> Any:  # noqa: ANN401
        call = self._find(section, group, name)
        if call is None:
            raise KeyError((section, group, name))
        return call["default"]

    def get(self, section: str, group: str, name: str, entry: str) -> Any:  # noqa: ANN401
        raise KeyError((section, group, name))

    def __getattr__(self, name: str) -> Any:  # noqa: ANN401
        if name.startswith("__"):
            raise AttributeError(name)
        return lambda *a, **k: None


def start_function() -> Callable[[], None]:
    """`register_config_options` from joystick_gremlin.py, compiled alone."""
    from gremlin.types import PropertyType

    tree = ast.parse((ROOT / "joystick_gremlin.py").read_text(encoding="utf-8"))
    node = next(
        n
        for n in tree.body
        if isinstance(n, ast.FunctionDef) and n.name == "register_config_options"
    )
    module = ast.Module(body=[node], type_ignores=[])
    namespace: dict[str, Any] = {
        "gremlin": sys.modules["gremlin"],
        "PropertyType": PropertyType,
        "Path": Path,
    }
    exec(compile(module, "joystick_gremlin.py", "exec"), namespace)  # noqa: S102
    return namespace["register_config_options"]  # type: ignore[no-any-return]


def tokens(value: Any, data: str, profile: str) -> Any:  # noqa: ANN401
    """Folder paths as `<DATA>` / `<PROFILE>` so the file holds on every PC."""
    if isinstance(value, str):
        for real, token in ((data, "<DATA>"), (profile, "<PROFILE>")):
            if value == real:
                return token
            if value.startswith(real + os.sep):
                return token + value[len(real) :].replace(os.sep, "/")
        return value
    if isinstance(value, dict):
        return {k: tokens(v, data, profile) for k, v in value.items()}
    if isinstance(value, list):
        return [tokens(v, data, profile) for v in value]
    return value


def run() -> list[dict[str, Any]]:
    import importlib

    import gremlin.config

    gremlin.config.Configuration = Recorder  # type: ignore[misc,assignment]
    # The hybrid's installers (gremlin.ui.rust_install) need the built Rust UI
    # module; the registry does not, so they get a stand-in.
    from unittest.mock import MagicMock

    import gremlin.rust_ui

    gremlin.rust_ui.load = lambda *a, **k: MagicMock()  # type: ignore[assignment]
    for name in IMPORT_TIME:
        importlib.import_module(name)
    import gremlin.util

    profile = gremlin.util.userprofile_path()
    # The data folder is a different folder from the profile one, so each
    # path in the file says which it comes from.
    data = str(Path(profile) / "data-root")
    gremlin.util.data_folder = lambda: data  # type: ignore[assignment]
    start_function()()
    # Registered lazily, on first use (the same keys the start registers, or
    # keys only these modules know): called here so none is missed.
    import gremlin.device_aliases
    import gremlin.device_library
    import gremlin.ui.folder_memory as folder_memory
    import gremlin.ui.highlight_option

    gremlin.device_aliases._Hooks().register()  # noqa: SLF001
    gremlin.device_library._register_setting()  # noqa: SLF001
    folder_memory.ensure()
    gremlin.ui.highlight_option.ensure_registered()
    order: list[tuple[str, str, str]] = []
    last: dict[tuple[str, str, str], dict[str, Any]] = {}
    for call in Recorder.calls:
        key = (call["section"], call["group"], call["name"])
        if key not in last:
            order.append(key)
        elif last[key] != call:
            # Registered twice with different content: the later one is what
            # the program holds from then on; the Rust table follows it.
            print(f"note: {key} registered again with a change")  # noqa: T201
        last[key] = call
    out = []
    for key in order:
        entry = dict(last[key])
        entry["default"] = tokens(entry["default"], data, profile)
        entry["properties"] = tokens(entry["properties"], data, profile)
        out.append(entry)
    return out


def main() -> None:
    profile = os.environ.get("USERPROFILE", "")
    if "gs" not in Path(profile).name and not profile.lower().startswith(
        tempfile.gettempdir().lower()
    ):
        sys.exit("Run with USERPROFILE set to a temporary folder.")
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["GREMLIN_OFFLINE"] = "1"
    os.environ["GREMLIN_TESTS"] = "1"
    sys.path.insert(0, str(ROOT))
    import gremlin.windows_event_hook

    gremlin.windows_event_hook.enabled = False
    entries = run()
    target = EXPECTED
    if "--out" in sys.argv:
        target = Path(sys.argv[sys.argv.index("--out") + 1])
    target.write_text(
        json.dumps(entries, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(f"{len(entries)} settings -> {target}")  # noqa: T201
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
