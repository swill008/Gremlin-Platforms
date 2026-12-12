# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Every Rust page has its Python backend wherever it loads (not only under
joystick_gremlin.py): a fresh process that only makes a Rust model gets the
default backends, and the Home module list has the modules Python's registry
gave. Before the port the Python models worked wherever their QML loaded."""

from __future__ import annotations

import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]

SCRIPT = """
import os, sys
sys.path[:0] = [{root!r}, {test!r}]
import qt_app
qt_app.app()
import shiboken6
from PySide6 import QtCore
import rust_models
from gremlin.ui import rust_install

m = rust_models.Made("ModuleListModel").m
rows = shiboken6.wrapInstance(shiboken6.getCppPointer(m)[0], QtCore.QAbstractItemModel)
rust_models.settle(500)
print("ROWS", rows.rowCount())
print("INSTALLED", ",".join(sorted(rust_install.installed())))
sys.stdout.flush()
os._exit(0)
"""

EXPECTED = {
    "install_xbox_setup", "install_calibration", "install_reset_devices",
    "install_drivers", "install_hidhide", "install_history", "install_device_map",
    "install_modules",
    "install_edit_lock", "install_hardware_layout", "install_logical_layout",
    "install_screen_saver", "install_search", "install_health",
    "install_auto_mapping_tool", "install_scripts", "install_live_log",
    "install_xbox", "install_device_pack", "install_osc_monitor",
    "install_osc_card", "install_osc_info", "install_osc_server",
    "install_osc_companion", "install_osc_feedback", "install_viewer",
    "install_keyboard", "install_osc_layout", "install_sensitivity_window",
    "install_tools",
    "install_window_placement",
    "install_memory_release", "install_window_trace",
    "install_input_listener",
}

# The app's one explicit install: it passes device_events=True (follows the
# input listener's device changes, which tests must not start); the defaults
# skip it once it has run.
APP_EXPLICIT = {"install_hardware_layout"}


def _run() -> dict[str, str]:
    import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, USERPROFILE=home, QT_QPA_PLATFORM="offscreen",
                   PYTHONUNBUFFERED="1")
        done = proc_tree.run(
            [sys.executable, "-c",
             SCRIPT.format(root=str(ROOT), test=str(ROOT / "test"))],
            env=env, cwd=ROOT, text=True, timeout=120,
        )
    lines = dict(
        line.split(" ", 1) for line in done.stdout.splitlines() if " " in line
    )
    assert "ROWS" in lines, done.stdout + done.stderr
    return lines


def test_a_page_loaded_alone_has_every_default_backend() -> None:
    out = _run()
    assert int(out["ROWS"]) > 0  # Home's module list, from the registry
    assert set(out["INSTALLED"].split(",")) >= EXPECTED


def test_app_start_up_installs_every_default_backend_once() -> None:
    """joystick_gremlin.py makes the one install_defaults() call after
    Configuration and before the Update model, and no default backend is
    installed by a separate call (a missing one would show an empty page)."""
    import ast

    from gremlin.ui import rust_install

    text = (ROOT / "joystick_gremlin.py").read_text(encoding="utf8")
    calls = [
        n.func.attr
        for n in ast.walk(ast.parse(text))
        if isinstance(n, ast.Call)
        and isinstance(n.func, ast.Attribute)
        and isinstance(n.func.value, ast.Name)
        and n.func.value.id == "rust_install"
    ]
    assert calls.count("install_defaults") == 1
    assert not [c for c in calls if c in EXPECTED - APP_EXPLICIT]
    assert calls.count("install_hardware_layout") == 1
    assert text.index("self.cfg = Configuration()") < text.index(
        "rust_install.install_defaults()"
    ) < text.index("rust_install.new_update_model")
    explicit = "rust_install.install_hardware_layout(device_events=True)"
    assert text.index(explicit) < text.index("rust_install.install_defaults()")
    # The list install_defaults() walks is the whole set, in the app's order.
    assert set(rust_install._DEFAULT_ORDER) == EXPECTED
    assert len(rust_install._DEFAULT_ORDER) == len(EXPECTED)
