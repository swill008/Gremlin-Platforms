# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Hidden to the tray, the main window unloads its pages and gives memory
back; shown again, it loads them. Pages other than Home load only while
shown.

The clean-up runs on a timer: the test waits until it ran, not a fixed time
(GL-001, AU-119).
"""

from __future__ import annotations

import os
import pathlib
import re
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import qt_app  # pyright: ignore[reportMissingImports]  (test/)

from gremlin.ui import rust_install

_ROOT = pathlib.Path(__file__).resolve().parents[2]

# Runs off-screen in its own process: the tests' qapp fixture would start
# the whole program (test/conftest.py qapp_cls) and show its window.
_SCRIPT = r"""
import os, sys, time
sys.path.insert(0, sys.argv[1])
from PySide6 import QtCore, QtGui, QtQml, QtTest
from gremlin.ui import rust_install

app = QtGui.QGuiApplication([])
released = []
unused = []
class _Counted:
    # One collect() per release_unused (01 S199); the notes say each tray
    # clean-up ("tray: release done" / "tray: release skipped").
    def collect(self):
        unused.append(True)
    def note(self, text):
        if text.startswith("tray: release"):
            released.append(text)
rust_install.install_memory_release(_Counted())

engine = QtQml.QQmlApplicationEngine()
rust_install.memory_release_expose(engine)
engine.loadData(b'''
import QtQuick
import QtQuick.Window
Window {
    property bool trayed: false
    property int entered: 0
    function enterTray() { entered++; trayed = true }
    function leaveTray() { trayed = false }
}
''')
window = engine.rootObjects()[0]
window.hide()
hidden_result = rust_install.enter_tray(window, engine)
print("hidden-trayed", window.property("trayed") and hidden_result is True, flush=True)
end = time.monotonic() + 30  # generous: a busy PC is slow
while not released and time.monotonic() < end:
    QtTest.QTest.qWait(20)
print("cleaned-up", released == ["tray: release done"], flush=True)
# Through the one release helper (01 S199), which drops a waiting release.
print("one-helper", unused == [True], flush=True)
waiting = rust_install.memory_release_of(engine)
QtCore.QMetaObject.invokeMethod(waiting, "request")
rust_install.release_unused(engine)
pending = QtCore.QMetaObject.invokeMethod(waiting, "pending", QtCore.Q_RETURN_ARG(bool))
print("waiting-dropped", not pending, flush=True)
left_result = rust_install.leave_tray(window)
shown = window.property("trayed") is False and left_result is True
print("shown-again", shown, flush=True)
# Shown again before the clean-up: skipped, as the window is visible.
window.show()
released.clear()
rust_install.tray_release(window, engine)
print("skipped-when-shown", released == ["tray: release skipped"], flush=True)
os._exit(0)
"""


def test_hidden_window_unloads_and_reloads() -> None:
    result = proc_tree.run(
        [sys.executable, "-c", _SCRIPT, str(_ROOT)],
        text=True,
        timeout=60,
        env={**os.environ, "QT_QPA_PLATFORM": "offscreen"},
    )
    out = result.stdout.splitlines()
    lines = dict(line.split(" ", 1) for line in out if " " in line)
    assert lines == {
        "hidden-trayed": "True",
        "cleaned-up": "True",
        "one-helper": "True",
        "waiting-dropped": "True",
        "shown-again": "True",
        "skipped-when-shown": "True",
    }, result.stderr[-2000:]


# Race: the window (or the engine) goes away during the settle delay. The
# Python module raised RuntimeError there, which PySide handed to
# sys.excepthook (the program's "Unhandled exception" log); the port does
# the same with the same text. The frozen copy of the Python runs the same
# scenario in the same process.
_RACE = r"""
import importlib.util, json, os, pathlib, sys
sys.path.insert(0, sys.argv[1])
from PySide6 import QtGui, QtQml, QtTest
import shiboken6
app = QtGui.QGuiApplication([])
from gremlin.ui import rust_install

data = pathlib.Path(sys.argv[1]) / "native/crates/ui/src/window_plumbing/testdata"
def frozen(name, as_name):
    spec = importlib.util.spec_from_file_location(as_name, data / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    sys.modules[as_name] = module
    spec.loader.exec_module(module)
    return module
frozen("frozen_memory_release", "gremlin.ui.memory_release")
python_tray = frozen("frozen_tray_memory", "frozen_tray_memory")

hooked = []
sys.excepthook = lambda t, v, tb: hooked.append([t.__name__, str(v)])
notes = []
class _Quiet:
    def collect(self):
        pass
    def note(self, text):
        notes.append(text)
rust_install.install_memory_release(_Quiet())

QML = (b"import QtQuick\nimport QtQuick.Window\nWindow {\n"
       b" function enterTray() {}\n function leaveTray() {} }\n")

def run(enter, gone):
    hooked.clear()
    notes.clear()
    engine = QtQml.QQmlApplicationEngine()
    engine.loadData(QML)
    window = engine.rootObjects()[0]
    window.hide()
    if gone == "window":
        entered = enter(window, engine)
        shiboken6.delete(window)
    else:
        # An engine of its own (the window's engine owns the window).
        other = QtQml.QQmlEngine()
        entered = enter(window, other)
        shiboken6.delete(other)
    QtTest.QTest.qWait(800)
    return {"entered": entered, "hooked": list(hooked),
            "notes": [n for n in notes if n.startswith("tray:")]}

out = {}
for gone in ("window", "engine"):
    out[gone] = {"python": run(python_tray.enter_tray, gone),
                 "port": run(rust_install.enter_tray, gone)}
print("RESULT " + json.dumps(out), flush=True)
os._exit(0)
"""


def test_a_window_or_engine_gone_during_the_delay_raises_as_python_did() -> None:
    import json

    result = proc_tree.run(
        [sys.executable, "-c", _RACE, str(_ROOT)],
        text=True,
        timeout=60,
        env={**os.environ, "QT_QPA_PLATFORM": "offscreen"},
    )
    lines = [x for x in result.stdout.splitlines() if x.startswith("RESULT ")]
    assert lines, result.stderr[-2000:]
    out = json.loads(lines[-1][len("RESULT "):])
    for gone in ("window", "engine"):
        python, port = out[gone]["python"], out[gone]["port"]
        assert port == python, (gone, port, python)
    deleted = "libshiboken: Internal C++ object ({}) already deleted."
    window_error = ["RuntimeError", deleted.format("PySide6.QtGui.QWindow")]
    assert out["window"]["port"]["hooked"] == [window_error]
    engine_error = ["RuntimeError", deleted.format("PySide6.QtQml.QQmlEngine")]
    assert out["engine"]["port"]["hooked"] == [engine_error]


def test_working_set_trim_is_safe_to_call() -> None:
    qt_app.app()
    rust_install.trim_working_set()


def test_pages_load_only_while_needed() -> None:
    main = (_ROOT / "qml" / "Main.qml").read_text(encoding="utf-8")
    # Scripts and Profile Settings are a window of their own (04 S96), not
    # main-window pages; Home unloads in the tray.
    assert "sourceComponent: ScriptManager" not in main
    assert "sourceComponent: ProfileSettings" not in main
    home = r"active: !_root.trayed[\s\S]{0,200}sourceComponent: StatusPage"
    assert re.search(home, main)
    # The configuration room's pages, one loader per tab, and none in the tray unless
    # unsaved: the Device Bindings and Keyboard pages (05 S121, S128), the OSC
    # page (09 S129), Logical, the output view and Xbox.
    for loader, page in (
        ("_deviceBindingsPageLoader", 'source: "DeviceBindingsPage.qml"'),
        ("_keyboardPageLoader", 'source: "KeyboardPage.qml"'),
        ("_oscPageLoader", 'source: "OscPage.qml"'),
        ("_logicalLoader", 'source: "LogicalPage.qml"'),
        ("_outputLoader", "sourceComponent: OutputModuleView {"),
    ):
        part = main[main.index(f"id: {loader}"):]
        part = part[: part.index(page)]
        assert "&& _root._configLive" in part, loader
    assert "sourceComponent: XboxDevice {" in main
    assert main.count("&& _root._configLive") == 6
    tray = (_ROOT / "gremlin" / "ui" / "rust_install.py").read_text(encoding="utf-8")
    assert "return bool(enter_tray(self.window, self.backend.engine))" in tray
    assert "return bool(leave_tray(self.window))" in tray
    # One truth for the tray flag (01 S174): every change goes through it.
    flow_path = _ROOT / "native/crates/ui/src/system_tray_python.rs"
    flow = flow_path.read_text(encoding="utf-8")
    assert flow.count('"enter_tray"') == 1 and flow.count('"leave_tray"') == 1
    assert "fn sync_tray" in flow
