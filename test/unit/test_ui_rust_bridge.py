# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Rust UI module (native/crates/ui, gremlin/gremlin_ui.pyd) inside a
PySide6 process (Rust port stage H; the H0 smoke made a test).

In its own off-screen process, as the app loads it (gremlin.rust_ui.load):
the module binds to PySide6's Qt6Core.dll, the start-up guard passes on that
Qt and refuses another, QML imports Gremlin.Backend, and the real
WhatsNewBanner.qml (with the real Style) runs against the Rust WhatsNewModel
set as a context property through the C++ shim. Needs the built module
(python tools/build_ui.py).
"""

from __future__ import annotations

import json
import os
import pathlib
import sys

import proc_tree  # pyright: ignore[reportMissingImports]  (test/)
import pytest
import smoke_report  # pyright: ignore[reportMissingImports]  (test/)

_ROOT = pathlib.Path(__file__).resolve().parents[2]

_SCRIPT = r'''
import json, shutil, sys, tempfile, unittest.mock
from pathlib import Path

ROOT = Path(sys.argv[1])
sys.path.insert(0, str(ROOT))
import gremlin.util
gremlin.util.userprofile_path = unittest.mock.Mock(return_value=tempfile.mkdtemp())

from PySide6 import QtCore, QtGui, QtQml
import shiboken6

from gremlin import rust_ui

out = {}
ui = rust_ui.load()
built, running, path = ui.rust_qt()
out["qt"] = [built, running, QtCore.qVersion()]
out["same_dll"] = path.lower() == rust_ui.pyside_qtcore_path().lower()
refused = []
for bad in [("6.0.0", rust_ui.pyside_qtcore_path()),
            (QtCore.qVersion(), r"C:\Qt\6.11.2\msvc2022_64\bin\Qt6Core.dll")]:
    try:
        ui.check_qt(*bad)
    except RuntimeError as e:
        refused.append(str(e))
out["refused"] = refused
out["uri"] = ui.qml_uri()

app = QtGui.QGuiApplication(sys.argv[:1])
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style", 1, 0, "Style",
)
import joystick_gremlin
joystick_gremlin.register_config_options()


def pump(ms=200):
    from gremlin import clock
    end = clock.monotonic() + ms / 1000.0
    while clock.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


notes = Path(tempfile.mkdtemp())
for v in ("1.0.40", "1.0.41"):
    (notes / f"{v}.md").write_text(
        f"## What's new in {v}\n- point {v}\n", encoding="utf-8")
model = rust_ui.wrap(ui.new_whats_new_model("1.0.41", "1.0.39", str(notes)))

engine = QtQml.QQmlApplicationEngine()
engine.addImportPath(str(ROOT / "theme"))
warnings = []
engine.warnings.connect(lambda ws: warnings.extend(w.toString() for w in ws))
out["shim_context"] = ui.set_context_property(
    shiboken6.getCppPointer(engine)[0], "whatsNew", shiboken6.getCppPointer(model)[0])
out["shim_refuses"] = not ui.set_context_property(
    shiboken6.getCppPointer(model)[0], "x", 0)
work = Path(tempfile.mkdtemp())
shutil.copy(ROOT / "qml" / "WhatsNewBanner.qml", work / "WhatsNewBanner.qml")
holder = work / "holder.qml"
holder.write_text(
    "import QtQuick\nimport QtQuick.Controls\nimport QtQuick.Layouts\n"
    "import Gremlin.Backend\n"
    "ApplicationWindow { width: 600; height: 100; visible: true\n"
    "  property WhatsNewModel typed: whatsNew\n"
    "  property int opened: 0\n"
    "  ColumnLayout { anchors.fill: parent\n"
    "    WhatsNewBanner { onOpenNotes: opened++ } } }\n",
    encoding="utf-8")
engine.load(QtCore.QUrl.fromLocalFile(str(holder)))
roots = engine.rootObjects()
out["loaded"] = len(roots) == 1
if roots:
    win = roots[0]
    pump()
    child = lambda name: win.findChild(QtCore.QObject, name)
    # PySide6 has no converter for WhatsNewModel* (rule R3), so QML checks it.
    typed = "typed !== null && typed === whatsNew"
    out["typed"] = QtQml.QQmlExpression(
        QtQml.qmlContext(win), win, typed).evaluate()[0]
    out["title"] = child("whatsNewBannerTitle").property("text")
    out["message"] = child("whatsNewBannerMessage").property("text")
    out["visible"] = bool(child("whatsNewBanner").property("visible"))
    link = child("whatsNewBannerLink")
    QtQml.QQmlExpression(QtQml.qmlContext(link), link, "activate()").evaluate()
    pump(50)
    out["opened"] = win.property("opened")
    out["notes"] = model.property("notesHtml")
    QtCore.QMetaObject.invokeMethod(child("whatsNewBannerClose"), "click")
    pump(100)
    out["visible_after_close"] = bool(child("whatsNewBanner").property("visible"))
    out["model_after_close"] = bool(model.property("bannerVisible"))
out["warnings"] = warnings
print("RESULT " + json.dumps(out), flush=True)
'''


def _run(tmp_path: pathlib.Path) -> dict:
    script = tmp_path / "ui_rust_bridge.py"
    script.write_text(_SCRIPT, encoding="utf-8")
    env = dict(os.environ, USERPROFILE=str(tmp_path), QT_QPA_PLATFORM="offscreen",
               GREMLIN_OFFLINE="1")
    env.setdefault(
        "QT_QPA_FONTDIR", os.path.join(os.environ.get("WINDIR", "C:/Windows"), "Fonts"))
    result = proc_tree.run([sys.executable, str(script), str(_ROOT)],
                           cwd=_ROOT, env=env, text=True, timeout=120)
    lines = [ln for ln in result.stdout.splitlines() if ln.startswith("RESULT ")]
    assert lines, smoke_report.explain(result)
    return json.loads(lines[-1][len("RESULT "):])


def test_rust_ui_module_runs_the_banner_on_pysides_qt(tmp_path: pathlib.Path) -> None:
    out = _run(tmp_path)
    built, running, pyside = out["qt"]
    assert built == running == pyside
    assert out["same_dll"]
    assert len(out["refused"]) == 2
    assert "Qt version differs" in out["refused"][0]
    assert "two Qt6Core.dll files" in out["refused"][1]
    assert out["uri"] == "Gremlin.Backend"
    assert out["shim_context"] and out["shim_refuses"]
    assert out["loaded"], out["warnings"]
    assert out["typed"]
    assert out["title"] == "Updated to 1.0.41"
    assert out["message"] == "See what changed in this version."
    assert out["visible"]
    # The link asks the Rust model for the notes since 1.0.39; the bar stays.
    assert out["opened"] == 1
    assert out["notes"].index("point 1.0.41") < out["notes"].index("point 1.0.40")
    # The close button dismisses through the Rust slot; the bar goes.
    assert out["visible_after_close"] is False
    assert out["model_after_close"] is False
    # Style.qml reads the app's `backend`, which this test has not made.
    assert [w for w in out["warnings"] if "Style.qml" not in w] == []


def test_load_refuses_a_second_qt(monkeypatch: pytest.MonkeyPatch) -> None:
    """The start-up guard's refusal reaches the app as RustUiError (the app
    turns it into "could not start")."""
    from gremlin import rust_ui

    rust_ui.load()
    # Undone before the test ends: the suite's own teardown (the History
    # writer) loads the module again and must find the real Qt.
    with monkeypatch.context() as patch:
        patch.setattr(rust_ui, "_module", None)
        patch.setattr(
            rust_ui,
            "pyside_qtcore_path",
            lambda: r"C:\Qt\6.11.2\msvc2022_64\bin\Qt6Core.dll",
        )
        with pytest.raises(rust_ui.RustUiError, match="two Qt6Core.dll files"):
            rust_ui.load()
