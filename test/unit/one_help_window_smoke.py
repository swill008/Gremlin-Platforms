# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Starts the program off-screen (stand-in hardware), reads the Help menu of the
main window, the Device Library and the Device Mapping Editor with the shortcut
hints beside their items, and activates a link inside a topic's text (01 S128,
10 S42), printing it as JSON. test_one_help_window.py runs it in its own
process with a fresh user folder. The rest of the one-Help-window checks run
through the control API in test/parity_ui/test_one_help_window.py.
"""

from __future__ import annotations

import importlib.util
import json
import sys
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT))

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake = fake_hardware.install()

import gremlin.ui.update_model as um  # noqa: E402

um.startup = lambda *a, **k: None

from PySide6 import QtCore, QtGui, QtQml, QtTest  # noqa: E402

import joystick_gremlin  # noqa: E402
from gremlin import clock  # noqa: E402

messages: list[str] = []


def _capture(mode, context, text: str) -> None:  # noqa: ANN001
    messages.append(text)


QtCore.qInstallMessageHandler(_capture)


def wait_until(cond, limit_ms: int = 10000) -> bool:  # noqa: ANN001
    end = clock.monotonic() + limit_ms / 1000.0
    qapp = QtCore.QCoreApplication.instance()
    while True:
        if cond():
            return True
        if clock.monotonic() > end:
            return False
        qapp.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)
        clock.sleep(0.005)


def ev(obj: QtCore.QObject, code: str) -> object:
    expr = QtQml.QQmlExpression(QtQml.qmlContext(obj), obj, code)
    value = expr.evaluate()
    if expr.hasError():
        raise RuntimeError(expr.error().toString() + " :: " + code[:200])
    value = value[0] if isinstance(value, tuple) else value
    return value.toVariant() if hasattr(value, "toVariant") else value


def visible(pred) -> list:  # noqa: ANN001
    return [
        w for w in QtGui.QGuiApplication.topLevelWindows()
        if w.isVisible() and pred(w.title())
    ]


def help_windows() -> list:
    return visible(lambda t: t == "Help" or t.startswith("Help — "))


def help_items(win: QtCore.QObject, bar: str) -> list | None:
    return ev(win, (
        "(function(){var ms=" + bar + ".menus;var o=[];"
        "for(var i=0;i<ms.length;++i){if(ms[i].title!=='Help')continue;"
        "for(var j=0;j<ms[i].count;++j){var it=ms[i].itemAt(j);"
        "if(!it||it.text===undefined||it.text==='')continue;"
        "o.push({text:String(it.text),hint:String(it.hint||'')})}}"
        "return o})()"
    ))


def press_f1(window: QtGui.QWindow) -> None:
    window.requestActivate()
    wait_until(lambda: window.isActive(), 3000)
    QtTest.QTest.keyClick(window, QtCore.Qt.Key.Key_F1)
    wait_until(lambda: bool(help_windows()), 4000)
    wait_until(lambda: False, 300)


out: dict = {"errors": []}
app = joystick_gremlin.JoystickGremlinApp([sys.argv[0]])
win = app.main_window
win.setProperty("visible", True)
wait_until(lambda: win.isVisible())
wait_until(lambda: bool(ev(win, "_statusLoader.item !== null")))

try:
    out["main_items"] = help_items(win, "menuBar")
    # Main window F1: the whole book.
    press_f1(win)
    help_win = help_windows()[0]

    # A link in a topic's text opens that topic.
    target = ev(help_win, "_topics[_topics.length - 1].id")
    body = help_win.findChild(QtCore.QObject, "topicBody")
    body.linkActivated.emit("topic:" + str(target))
    wait_until(lambda: False, 200)
    out["link_opened"] = ev(help_win, "_currentId") == target
    help_win.close()
    wait_until(lambda: not help_windows(), 3000)

    # The Help menus of the Device Library and the Device Mapping Editor.
    ev(win, "Commands.trigger('tools.deviceLibrary')")
    wait_until(lambda: bool(visible(lambda t: t == "Device Library")), 8000)
    lib = visible(lambda t: t == "Device Library")[0]
    out["library_items"] = help_items(lib, "_menuBar")
    ev(win, "Commands.trigger('tools.deviceMappingEditor')")
    wait_until(
        lambda: bool(visible(lambda t: t.startswith("Device Mapping Editor"))), 8000
    )
    bm = visible(lambda t: t.startswith("Device Mapping Editor"))[0]
    out["editor_items"] = help_items(bm, "_menuBar")
except Exception as exc:  # noqa: BLE001
    out["errors"].append(repr(exc))

out["qml_errors"] = [
    m for m in messages
    if any(k in m for k in ("Error", "is not a function", "is not defined"))
    and "Help" in m
][:5]
print("RESULT " + json.dumps(out), flush=True)
sys.stdout.flush()
smoke_exit(0)
