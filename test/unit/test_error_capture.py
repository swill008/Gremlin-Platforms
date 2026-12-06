# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Errors in the windows reach the logs in the installed program.

The installed program has no console: no sys.stderr, and the C library's
stderr (what Qt writes to) has no file. Run the same way (pythonw, no
standard handles) with the program's hooks, an error in a Python slot run
by a signal (a), in a Slot or Property getter QML calls (b), and a QML
TypeError (c) must each reach qt.log with the time, and (a) and (b) also
system.log as ERROR with the traceback. Before the fix only Python's own
writes reached qt.log: every line Qt wrote (QML errors, PySide's notes)
was lost.

The run also loads libraries the way the frozen program does: PyInstaller's
ctypes looks for a named library in the program folder first and fails
there (it copied ucrtbase.dll in as "ucrtbase", which can't be loaded). The
capture failed that way in the installed program while it passed here
(2026-12-06). Every start writes qt_log.MARKER through Qt.
"""

from __future__ import annotations

import os
import pathlib
import re
import subprocess
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest

_ROOT = pathlib.Path(__file__).parents[2]

_SCRIPT = r'''
import logging, os, sys, traceback
from pathlib import Path
sys.path.insert(0, sys.argv[1])
folder = Path(sys.argv[2])
notes = open(folder / "notes.txt", "w", encoding="utf-8")
notes.write(f"STDERR {sys.stderr!r}\n")
handler = logging.FileHandler(folder / "system.log", encoding="utf-8")
handler.setFormatter(logging.Formatter("%(asctime)s %(levelname)s %(message)s"))
logging.getLogger("system").addHandler(handler)
logging.getLogger("system").setLevel(logging.DEBUG)
import ctypes
_cdll_init = ctypes.CDLL.__init__
def _frozen_cdll_init(self, name, *args, handle=None, **kwargs):
    # As PyInstaller's ctypes in the installed program: a named load of the
    # C library goes to the program folder's copy, which can't be loaded.
    if handle is None and name and "ucrtbase" in str(name).lower():
        raise OSError(f"Failed to load dynlib/dll {name!r} (as frozen)")
    _cdll_init(self, name, *args, handle=handle, **kwargs)
ctypes.CDLL.__init__ = _frozen_cdll_init
from gremlin import error_report, qt_log, threads
notes.write(f"INSTALLED {qt_log.install(folder)}\n")

def exception_hook(kind, value, trace):  # joystick_gremlin's, without the dialog
    msg = " ".join(traceback.format_exception(kind, value, trace))
    logging.getLogger("system").error(f"Unhandled exception: {msg}")
    error_report.pass_on(kind, value, trace)

sys.excepthook = exception_hook
error_report.install(folder)
from PySide6 import QtCore, QtGui, QtQml

class Probe(QtCore.QObject):
    fire = QtCore.Signal()
    changed = QtCore.Signal()

    def __init__(self):
        super().__init__()
        self.fire.connect(self.on_fire)

    def on_fire(self):
        raise ValueError("CASE_A slot run by a signal")

    @QtCore.Slot()
    def call(self):
        raise ValueError("CASE_B1 slot called from QML")

    def _read(self):
        raise ValueError("CASE_B2 property read by QML")

    bad = QtCore.Property(int, _read, notify=changed)

app = QtGui.QGuiApplication([])
engine = QtQml.QQmlApplicationEngine()
probe = Probe()
engine.rootContext().setContextProperty("probe", probe)
engine.loadData(b"""
import QtQuick
Item {
    property int v: probe.bad
    property var nothing: null
    Component.onCompleted: probe.call()
    Timer { interval: 50; running: true; onTriggered: { var q = nothing.CASE_C } }
}
""", QtCore.QUrl("file:///capture.qml"))
QtCore.QTimer.singleShot(20, probe.fire.emit)
QtCore.QTimer.singleShot(400, app.quit)
app.exec()
del engine
notes.write(f"LEFT {threads.shutdown(timeout=3.0)}\n")
notes.close()
'''

_STAMP = r"^\d{4}-\d\d-\d\d \d\d:\d\d:\d\d "


@pytest.fixture(scope="module")
def windowed_run(tmp_path_factory: pytest.TempPathFactory) -> pathlib.Path:
    """Runs the script like the installed program: no console, no standard
    handles."""
    if sys.platform != "win32":
        pytest.skip("Windows only")
    pythonw = pathlib.Path(sys.executable).with_name("pythonw.exe")
    if not pythonw.exists():
        pytest.skip("no pythonw.exe")
    folder = tmp_path_factory.mktemp("capture")
    script = folder / "capture.py"
    script.write_text(_SCRIPT, encoding="utf-8")
    env = {**os.environ, "QT_QPA_PLATFORM": "offscreen"}
    env.pop("QT_FORCE_STDERR_LOGGING", None)
    # The tests' hang tracing and PYTHONFAULTHANDLER need an error stream,
    # which this run hasn't got (Python won't start with the latter). It
    # loads no vJoy or program modules, and the wait below ends it.
    env.pop("GREMLIN_TEST_HANG_LIMIT", None)
    env.pop("PYTHONFAULTHANDLER", None)
    tree = proc_tree.popen(
        [str(pythonw), str(script), str(_ROOT), str(folder)],
        cwd=_ROOT, env=env, creationflags=subprocess.DETACHED_PROCESS,
    )
    try:
        tree.process.wait(timeout=60)
    finally:
        tree.close()
    assert (folder / "notes.txt").exists(), f"exit code {tree.process.returncode}"
    notes = (folder / "notes.txt").read_text(encoding="utf-8")
    # Same conditions as the installed program, or the test proves nothing.
    assert "STDERR None" in notes, notes
    assert "INSTALLED True" in notes and "LEFT []" in notes, notes
    return folder


def _qt_log(folder: pathlib.Path) -> str:
    return (folder / "qt.log").read_text(encoding="utf-8")


def test_each_start_writes_the_marker_through_qt(windowed_run: pathlib.Path) -> None:
    from gremlin import qt_log

    marker = _STAMP + re.escape(qt_log.MARKER) + "$"
    assert re.search(marker, _qt_log(windowed_run), re.M)


def test_no_named_c_library_load_for_pyinstaller_to_copy() -> None:
    # A CDLL("name") call makes PyInstaller copy that library into the
    # program folder, where the frozen ctypes then loads it first.
    source = (_ROOT / "gremlin" / "qt_log.py").read_text(encoding="utf-8")
    assert not re.search(r"CDLL\(\s*[\"']", source)


def test_a_qml_type_error_reaches_qt_log(windowed_run: pathlib.Path) -> None:
    text = _qt_log(windowed_run)
    assert re.search(
        _STAMP + r"file:///capture\.qml:\d+: TypeError: .*CASE_C", text, re.M
    ), text


def test_qml_reports_errors_from_python_it_called_in_qt_log(
    windowed_run: pathlib.Path,
) -> None:
    text = _qt_log(windowed_run)
    assert re.search(_STAMP + r"file:///capture\.qml:\d+: Error: CASE_B1", text, re.M)
    assert re.search(_STAMP + r"file:///capture\.qml:\d+: Error: CASE_B2", text, re.M)
    assert re.search(_STAMP + r"libpyside: .*ReadProperty.*\"bad\"", text, re.M), text


@pytest.mark.parametrize(
    "case",
    ["CASE_A slot run by a signal", "CASE_B1 slot called from QML",
     "CASE_B2 property read by QML"],
)
def test_python_errors_reach_both_logs(windowed_run: pathlib.Path, case: str) -> None:
    assert re.search(_STAMP + rf"ValueError: {case}$", _qt_log(windowed_run), re.M)
    system = (windowed_run / "system.log").read_text(encoding="utf-8")
    assert re.search(
        r"^\d{4}-\d\d-\d\d [\d:,]+ ERROR Unhandled exception: Traceback"
        rf"[^\n]*\n(?:.*\n)*? ValueError: {case}$",
        system, re.M,
    ), system
