# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Opens qml/DialogXboxSetup.qml off-screen with the Rust XboxSetupModel
(native/crates/ui, installed through gremlin.ui.rust_install.install_xbox_setup) and a
stand-in pad count in gremlin.modules.output, presses its buttons and prints
what happened as JSON, for test_xbox_setup.py. Arg: the scenario ("raise",
"lower", "cancel", or "model" for the bare model without the window)."""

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
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml  # noqa: E402

import gremlin.ui.device_names  # noqa: E402, F401  (Gremlin.Device)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)
from gremlin.modules import output  # noqa: E402
from gremlin.signal import signal  # noqa: E402

scenario = sys.argv[1]
state = {"count": 3 if scenario == "lower" else 1}
applied: list[int] = []
asked: list[list[int]] = []
BOUND = "VKBsim Gladiator EVO R · Button 1 → Xbox 360 3 · A (Default)"


def _set(n: int, who: str = "Xbox Setup") -> None:
    applied.append(int(n))
    state["count"] = int(n)
    signal.xboxPadsChanged.emit()


def _on(pads: list[int]) -> list[str]:
    asked.append(list(pads))
    return [BOUND] if 3 in pads else []


# ViGEm is never touched: the driver reads as missing.
output.xbox_driver_installed = lambda: False
output.xbox_driver_version = lambda: ""
output.xbox_driver_problem = lambda: ("ViGEmBus driver not found.", "")
output.xbox_pad_count = lambda: state["count"]
output.set_xbox_pad_count = _set
output.xbox_bindings_on_pads = _on

from gremlin.ui import rust_install  # noqa: E402

rust_install.install_xbox_setup()  # also registers Gremlin.Backend

app = QtGui.QGuiApplication([sys.argv[0]])
engine = QtQml.QQmlEngine()
engine.addImportPath(str(ROOT / "theme"))
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style", 1, 0, "Style",
)


def settle(ms: int = 200) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


if scenario == "model":
    state["count"] = 2
    holder = QtQml.QQmlComponent(engine)
    holder.setData(
        b"import QtQml\nimport Gremlin.Backend\n"
        b"QtObject {\n"
        b"  property QtObject m: XboxSetupModel {}\n"
        b"  function outside(n) { return m.bindingsOutside(n) }\n"
        b"  function apply(n) { m.apply(n) }\n"
        b"}",
        QtCore.QUrl(),
    )
    root = holder.create()
    if root is None:
        print(json.dumps({"errors": [e.toString() for e in holder.errors()]}))
        smoke_exit(1)
    model = root.property("m")
    # PySide6 cannot call a Rust slot taking an int (std::int32_t is not a
    # name it knows), so the slots are reached through QML, as the window does.
    def qml(code: str) -> object:
        value, _ = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(root), root, code
        ).evaluate()
        return value

    seen: list[int] = []
    model.padCountChanged.connect(lambda: seen.append(int(model.property("padCount"))))
    out: dict[str, object] = {
        "class": model.metaObject().className(),
        "padCount": model.property("padCount"),
        "maxPads": model.property("maxPads"),
        "outside1": list(qml("outside(1)")),
        "outside4": list(qml("outside(4)")),
    }
    qml("apply(2)")  # unchanged: nothing to do
    out["appliedUnchanged"] = list(applied)
    qml("apply(9)")  # clamped to 4; the hub signal reaches the Rust model
    settle()
    out["applied"] = list(applied)
    out["padCountAfter"] = model.property("padCount")
    out["seen"] = list(seen)
    out["asked"] = asked
    # A raising callable reads as no change.
    def _boom() -> int:
        raise RuntimeError("boom")

    output.xbox_pad_count = _boom
    signal.xboxPadsChanged.emit()
    settle()
    out["afterBoom"] = model.property("padCount")
    print(json.dumps(out), flush=True)
    smoke_exit(0)

url = QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "DialogXboxSetup.qml"))
component = QtQml.QQmlComponent(engine, url)
win = component.create()
if win is None:
    print(json.dumps({"errors": [e.toString() for e in component.errors()]}))
    smoke_exit(1)
win.show()
context = QtQml.QQmlEngine.contextForObject(win)


def ev(code: str) -> object:
    value, _ = QtQml.QQmlExpression(context, win, code).evaluate()
    return value


def child(name: str) -> QtCore.QObject | None:
    return win.findChild(QtCore.QObject, name)


def click(name: str) -> None:
    button = child(name)
    assert button is not None, name
    QtCore.QMetaObject.invokeMethod(button, "clicked")


settle()
out: dict[str, object] = {
    "title": win.property("title"),
    "visible": bool(win.property("visible")),
    "start": int(ev("_count.value")),
    "driverRow": child("xboxDriverRow") is not None,
    "ok": child("xboxSetupOk").property("text"),
    "cancel": child("xboxSetupCancel").property("text"),
}

if scenario == "raise":
    ev("_count.value = 3")
    click("xboxSetupOk")
    settle()
    out["question"] = bool(ev("_question !== null"))
elif scenario == "cancel":
    ev("_count.value = 4")
    click("xboxSetupCancel")
    settle()
else:
    ev("_count.value = 1")
    click("xboxSetupOk")
    settle()
    dialog = child("confirmDialog")
    out["question"] = dialog is not None
    out["questionTitle"] = child("confirmTitle").property("text") if dialog else ""
    out["questionText"] = child("confirmText").property("text") if dialog else ""
    out["yes"] = child("confirmAction").property("text") if dialog else ""
    out["appliedBeforeYes"] = list(applied)
    # No goes back: nothing applied, the window stays open.
    click("confirmCancel")
    settle()
    out["afterNo"] = {
        "applied": list(applied),
        "visible": bool(win.property("visible")),
        "question": bool(ev("_question !== null")),
    }
    click("xboxSetupOk")
    settle()
    # The answered question is deleted later: press the open one's Yes.
    question = ev("_question")
    assert isinstance(question, QtCore.QObject)
    yes = question.findChild(QtCore.QObject, "confirmAction")
    assert yes is not None
    QtCore.QMetaObject.invokeMethod(yes, "clicked")
    settle()

out["applied"] = applied
out["asked"] = asked
out["count"] = int(ev("_setup.padCount"))
out["closed"] = not bool(win.property("visible"))
print(json.dumps(out), flush=True)
smoke_exit(0)
