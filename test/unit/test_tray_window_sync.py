# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The tray follows what Windows shows (01 S85, S87, S174, S175, D-01-TRAY-TRUTH).

Each test runs a real window and the real tray in its own process with the
Windows platform plugin (the window is far off the screen, fully transparent
and never activated). The tray is made without `native`, so no tray window or
icon is made; the main window's native state is read with IsWindowVisible.
"""

from __future__ import annotations

import json
import os
import pathlib
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]

_SCRIPT = r"""
import ctypes, json, os, sys, time
sys.path.insert(0, sys.argv[1])
scenario = sys.argv[2]
from types import SimpleNamespace
from PySide6 import QtCore, QtGui, QtQml, QtTest

app = QtGui.QGuiApplication([])
from gremlin.ui import rust_install
window_trace = getattr(rust_install, "window_trace_install", None)
from gremlin import trace

user32 = ctypes.windll.user32
user32.IsWindowVisible.argtypes = [ctypes.c_void_p]
user32.ShowWindow.argtypes = [ctypes.c_void_p, ctypes.c_int]

class Backend(QtCore.QObject):
    activityChanged = QtCore.Signal()
    quitRequested = QtCore.Signal()
    gremlinActive = False
    engine = None
backend = Backend()
values = {("global", "general", "minimize-to-tray"): True,
          ("global", "internal", "tray-notice-shown"): True}
settings = SimpleNamespace(
    exists=lambda *k: tuple(k) in values, value=lambda *k: values[tuple(k)],
    set=lambda *kv: values.__setitem__(tuple(kv[:-1]), kv[-1]))

warns = []
from gremlin import window_state
window_state.warn = lambda text: warns.append(text)

engine = QtQml.QQmlApplicationEngine()
engine.loadData(b'''
import QtQuick
import QtQuick.Window
Window {
    x: -30000; y: -30000; width: 300; height: 200; opacity: 0
    flags: Qt.Window | Qt.WindowDoesNotAcceptFocus
    property bool trayed: false
    function enterTray() { trayed = true }
    function leaveTray() { trayed = false }
}
''')
window = engine.rootObjects()[0]
window.create()
hwnd = int(window.winId())
icon = rust_install.new_system_tray(
    window, native=False,
    backend=rust_install._SystemTrayBackend(
        window, backend=backend, configuration=lambda: settings))
rust_install.system_tray_poke(icon, "icon_present", 1)

def py_trayed():
    return rust_install.system_tray_state(icon, "trayed") == 1

def wait(ms):
    QtTest.QTest.qWait(ms)

def until(fn, ms=3000):
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        if fn():
            return True
        wait(20)
    return fn()

def native():
    return bool(user32.IsWindowVisible(hwnd))

def trayed():
    return bool(window.property("trayed"))

def tray_it():
    window.show()
    wait(200)
    window.hide()
    until(trayed)
    wait(300)

out = {}
if scenario == "start_minimized":
    window.showMinimized()
    until(lambda: not native(), 3000)
    wait(500)
    out = {"native": native(), "qt": window.isVisible(), "trayed": trayed(),
           "py_trayed": py_trayed()}
elif scenario == "behind_back":
    tray_it()
    out["before"] = {"native": native(), "trayed": trayed()}
    user32.ShowWindow(hwnd, 4)  # SW_SHOWNOACTIVATE
    until(lambda: not trayed() and window.isVisible(), 2000)
    out["after"] = {"trayed": trayed(), "qt": window.isVisible(),
                    "py_trayed": py_trayed()}
elif scenario == "steps":
    window.show()
    wait(200)
    window.showMinimized()
    until(trayed)
    wait(300)
    wm_tray = rust_install.system_tray_constants()["WM_TRAY"]
    rust_install.system_tray_message(icon, wm_tray, 0, 0x0202)  # WM_LBUTTONUP
    wait(300)
    out["lines"] = trace.recent_lines() if hasattr(trace, "recent_lines") else None
    window.hide()
    until(trayed)
    wait(300)
    user32.ShowWindow(hwnd, 4)
    until(lambda: bool(warns), 2000)
    out["warns"] = list(warns)
    out["has_window_trace"] = window_trace is not None
elif scenario == "flags_agree":
    window.show()
    wait(300)
    # a hidden notice that arrives while the window is in fact visible
    QtCore.QMetaObject.invokeMethod(
        icon, "_visibility", QtCore.Qt.ConnectionType.DirectConnection,
        QtCore.Q_ARG(int, int(QtGui.QWindow.Visibility.Hidden.value)))
    wait(500)
    out["py"] = py_trayed()
    out["qml"] = trayed()
    out["qt_visible"] = window.isVisible()
print("RESULT " + json.dumps(out), flush=True)
os._exit(0)
"""


def _run(scenario: str, tmp_path: pathlib.Path) -> dict:
    result = proc_tree.run(
        [sys.executable, "-c", _SCRIPT, str(_ROOT), scenario],
        text=True,
        timeout=90,
        env={
            **os.environ,
            "QT_QPA_PLATFORM": "windows",
            "QT_LOGGING_RULES": "*=false",
            "USERPROFILE": str(tmp_path),  # never the real Gremlin folder
        },
    )
    lines = [x for x in result.stdout.splitlines() if x.startswith("RESULT ")]
    assert lines, (result.stdout[-1500:], result.stderr[-2500:])
    return json.loads(lines[-1][7:])


@pytest.mark.skipif(sys.platform != "win32", reason="Windows windows")
def test_start_minimized_to_tray_leaves_no_native_window(
    tmp_path: pathlib.Path,
) -> None:
    out = _run("start_minimized", tmp_path)
    assert out == {"native": False, "qt": False, "trayed": True, "py_trayed": True}


@pytest.mark.skipif(sys.platform != "win32", reason="Windows windows")
def test_window_shown_behind_qts_back_reloads_pages(tmp_path: pathlib.Path) -> None:
    out = _run("behind_back", tmp_path)
    assert out["before"] == {"native": False, "trayed": True}
    assert out["after"] == {"trayed": False, "qt": True, "py_trayed": False}


@pytest.mark.skipif(sys.platform != "win32", reason="Windows windows")
def test_tray_steps_are_recorded(tmp_path: pathlib.Path) -> None:
    out = _run("steps", tmp_path)
    assert out["has_window_trace"], "the window trace is missing"
    text = "\n".join(out["lines"] or [])
    assert "tray: entered (minimize)" in text
    assert "tray: left (tray click)" in text
    # S175: the out-of-step case raises the Warning
    assert len(out["warns"]) >= 1 and "shown by Windows" in out["warns"][0]


@pytest.mark.skipif(sys.platform != "win32", reason="Windows windows")
def test_python_and_qml_tray_flags_agree(tmp_path: pathlib.Path) -> None:
    out = _run("flags_agree", tmp_path)
    assert out["qt_visible"] and not out["py"]  # a visible window is not trayed
    assert out["py"] == out["qml"]
