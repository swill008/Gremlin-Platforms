# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Starts the program off-screen with a made-up user, runs Help → Save
Diagnostics… from the command list and prints where its Save dialog starts,
as JSON. test_diagnostics_ui.py runs it in its own process and user folder.

    python test/unit/handson_D11_diagnostics_smoke.py
"""

from __future__ import annotations

import importlib.util
import json
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))
spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
fake_hardware = importlib.util.module_from_spec(spec)  # type: ignore[arg-type]
spec.loader.exec_module(fake_hardware)  # type: ignore[union-attr]
fake = fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402

# Diagnostics is a Rust QML type (Gremlin.Backend), installed by the app.
import joystick_gremlin  # noqa: E402

LIMIT_S = 20.0


def wait_until(check, limit: float = LIMIT_S) -> bool:  # noqa: ANN001
    """Runs Qt events until check() is true; False after limit seconds."""
    end = time.monotonic() + limit
    while time.monotonic() < end:
        QtCore.QCoreApplication.processEvents(
            QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 50
        )
        try:
            if check():
                return True
        except Exception:
            pass
    return False


def window(title: str) -> QtQuick.QQuickWindow | None:
    for w in QtGui.QGuiApplication.topLevelWindows():
        if isinstance(w, QtQuick.QQuickWindow) and w.isVisible() \
                and w.title().startswith(title):
            return w
    return None


def ev(win: QtQuick.QQuickWindow, code: str) -> object:
    expr = QtQml.QQmlExpression(QtQml.qmlContext(win), win, code)
    value = expr.evaluate()
    if expr.hasError():
        return "error: " + expr.error().toString()
    value = value[0] if isinstance(value, tuple) else value
    return value.toVariant() if hasattr(value, "toVariant") else value


def main() -> None:
    out: dict = {}
    app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
    main_win = app.main_window
    assert wait_until(lambda: main_win.isVisible() or True)

    # Help → Save Diagnostics… opens the window; its Save dialog's start folder.
    ev(main_win, (
        "(function() { var c = MainCommands.commandList().filter("
        "function(x) { return x.id === 'help.diagnostics' })[0];"
        " c.run() })()"
    ))
    out["fromMenu"] = wait_until(lambda: window("Save Diagnostics") is not None)
    win = window("Save Diagnostics")
    if win is not None:
        out["startFolder"] = ev(win, "String(_saveDialog.startFolder())")
        out["desktop"] = ev(win, "_diag.desktopUrl")
    print("RESULT " + json.dumps(out), flush=True)
    smoke_exit(0)


if __name__ == "__main__":
    main()
