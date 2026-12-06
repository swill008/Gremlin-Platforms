# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, ANN201, ANN202, N802
# SPDX-License-Identifier: GPL-3.0-only

"""Opens qml/SensitivityWindow.qml off-screen with a fake
SensitivityWindowModel (the stage 2 contract's API, section B), checks its
controls by objectName, drives them and prints what happened as
"RESULT <json>", for test_sensitivity_window_ui.py. Arg: the window size as
"WxH" (default 980x780); a second arg "scale" runs at UI scale 200 %."""

from __future__ import annotations

import importlib.util
import json
import math
import os
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
# The program's own controls style (joystick_gremlin.py).
os.environ["QT_QUICK_CONTROLS_STYLE"] = "GremlinStyle"
sys.path.insert(0, str(ROOT))

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402, F401

import gremlin.ui.model_factory  # noqa: E402, F401  (the singleton)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)
from gremlin.ui import type_aliases as ta  # noqa: E402

SIZE = sys.argv[1] if len(sys.argv) > 1 else "980x780"
SCALE = 200 if len(sys.argv) > 2 and sys.argv[2] == "scale" else 100

calls: list[list] = []
warnings: list[str] = []


def _handler(mode, context, message) -> None:
    if (
        mode != QtCore.QtMsgType.QtDebugMsg
        and "qml" in (context.file or "").lower() + message.lower()
    ):
        warnings.append(message)


QtCore.qInstallMessageHandler(_handler)


def _curve(k: float, s: float) -> list[float]:
    out = []
    for i in range(101):
        x = -1 + i / 50
        out.append(s * ((1 - k) * x + k * x**3))
    return out


def _p(name, kind, sig, writable=False):
    def get(self):
        return self.v[name]

    def put(self, value):
        calls.append(["set", name, value])
        self.v[name] = value
        self.changed.emit()

    return QtCore.Property(kind, get, put if writable else None, notify=sig)


class FakeSensitivityModel(QtCore.QObject):
    changed = QtCore.Signal()

    def __init__(self, parent=None) -> None:
        super().__init__(parent)
        self.v = {
            "title": "",
            "running": False,
            "shape": "center",
            "gentleEnd": "start",
            "normalCurvature": 0,
            "normalOutput": 100,
            "precisionOn": False,
            "precisionCurvature": 0,
            "precisionOutput": 100,
            "buttonText": "",
            "buttonRead": False,
            "works": "held",
            "alsoAxes": [],
            "writesLines": [],
            "otherActions": [],
            "graphNormal": _curve(0, 1),
            "graphPrecision": _curve(0, 1),
            "halfwayText": "",
            "liveValue": math.nan,
            "precisionLive": "",
            "canSave": True,
            "saveProblem": "",
            "hasSensitivity": False,
            "layout": None,
            "dirty": False,
            "capturing": False,
        }

    def put(self, **kw: object) -> None:
        self.v.update(kw)
        self.changed.emit()

    title = _p("title", str, changed)
    running = _p("running", bool, changed)
    shape = _p("shape", str, changed, True)
    gentleEnd = _p("gentleEnd", str, changed, True)
    normalCurvature = _p("normalCurvature", int, changed, True)
    normalOutput = _p("normalOutput", int, changed, True)
    precisionOn = _p("precisionOn", bool, changed, True)
    precisionCurvature = _p("precisionCurvature", int, changed, True)
    precisionOutput = _p("precisionOutput", int, changed, True)
    buttonText = _p("buttonText", str, changed)
    buttonRead = _p("buttonRead", bool, changed)
    works = _p("works", str, changed, True)
    alsoAxes = _p("alsoAxes", list, changed)
    writesLines = _p("writesLines", list, changed)
    otherActions = _p("otherActions", list, changed)
    graphNormal = _p("graphNormal", list, changed)
    graphPrecision = _p("graphPrecision", list, changed)
    halfwayText = _p("halfwayText", str, changed)
    liveValue = _p("liveValue", float, changed)
    precisionLive = _p("precisionLive", str, changed)
    canSave = _p("canSave", bool, changed)
    saveProblem = _p("saveProblem", str, changed)
    hasSensitivity = _p("hasSensitivity", bool, changed)
    layout = _p("layout", QtCore.QObject, changed, True)
    dirty = _p("dirty", bool, changed)
    capturing = _p("capturing", bool, changed)

    @QtCore.Slot(str)
    def open(self, key):
        calls.append(["open", key])
        self.put(title="Sensitivity — Test Stick · X Axis")

    @QtCore.Slot(str, str)
    def quickPick(self, curve, name):
        calls.append(["quickPick", curve, name])

    @QtCore.Slot(list)
    def setButtonFromCapture(self, inputs):
        calls.append(["capture", len(inputs)])

    captureDone = QtCore.Signal(bool)

    @QtCore.Slot()
    def startCapture(self):
        calls.append(["startCapture"])
        self.put(capturing=True)

    @QtCore.Slot()
    def cancelCapture(self):
        calls.append(["cancelCapture"])
        self.put(capturing=False)

    def finish_capture(self, ok: bool) -> None:
        self.put(capturing=False)
        self.captureDone.emit(ok)

    @QtCore.Slot(str, bool)
    def setAlsoAxis(self, key, ticked):
        calls.append(["also", key, ticked])

    @QtCore.Slot(result=bool)
    def save(self):
        calls.append(["save"])
        return True

    @QtCore.Slot(result=bool)
    def remove(self):
        calls.append(["remove"])
        return True


QtQml.qmlRegisterType(
    FakeSensitivityModel, "Gremlin.Device", 1, 0, "SensitivityWindowModel"
)
ta.QML_TYPES["SensitivityWindowModel"] = FakeSensitivityModel


class FakeBackend(QtCore.QObject):
    changed = QtCore.Signal()
    uiScale = QtCore.Property(int, fget=lambda self: SCALE, notify=changed)


app = QtGui.QGuiApplication([sys.argv[0]])
engine = QtQml.QQmlEngine()
_backend = FakeBackend()
engine.rootContext().setContextProperty("backend", _backend)
engine.addImportPath(str(ROOT / "theme"))
engine.addImportPath(str(ROOT / "qml"))
QtQml.qmlRegisterSingletonType(
    QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "Style.qml")),
    "Gremlin.Style",
    1,
    0,
    "Style",
)


def settle(ms: int = 150) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


component = QtQml.QQmlComponent(
    engine, QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "SensitivityWindow.qml"))
)
win = component.createWithInitialProperties(
    {
        "deviceGuid": "{guid}",
        "deviceName": "Test Stick",
        "inputTitle": "X Axis",
        "mode": "Default",
        "inputKey": "parent:axis:1",
    }
)
if win is None:
    print(
        "RESULT " + json.dumps({"errors": [e.toString() for e in component.errors()]}),
        flush=True,
    )
    smoke_exit(1)
w, h = (int(n) for n in SIZE.split("x"))
win.setProperty("minimumWidth", 1)
win.setProperty("minimumHeight", 1)
win.resize(w, h)
win.show()
settle(300)
context = QtQml.QQmlEngine.contextForObject(win)


def ev(code: str):
    value = QtQml.QQmlExpression(context, win, code).evaluate()
    return value[0] if isinstance(value, tuple) else value


def find(name: str):
    def walk(item):
        if item.objectName() == name:
            return item
        for sub in item.childItems():
            got = walk(sub)
            if got is not None:
                return got
        return None

    got = walk(win.contentItem())
    if got is None:
        got = win.findChild(QtCore.QObject, name)
    return got


def shown(name: str) -> bool:
    item = find(name)
    return bool(item is not None and item.property("visible"))


model = ev("_model")
out: dict = {"errors": [], "size": SIZE, "scale": SCALE}
ev("load()")
settle()
out["title"] = win.property("title")
out["opened"] = [c for c in calls if c[0] == "open"]

NAMES = [
    "sensitivityShapeCenter",
    "sensitivityShapeOneEnd",
    "sensitivityGentleStart",
    "sensitivityGentleEnd",
    "sensitivity_normalCurvatureSlider",
    "sensitivity_normalCurvatureBox",
    "sensitivity_normalOutputSlider",
    "sensitivity_normalOutputBox",
    "sensitivity_normalPick_Linear",
    "sensitivity_normalPick_Gentle",
    "sensitivity_normalPick_Very_gentle",
    "sensitivity_normalPick_Half_speed",
    "sensitivityGraph",
    "sensitivityLiveDot",
    "sensitivityHalfway",
    "sensitivityPrecisionSwitch",
    "sensitivityPrecisionSection",
    "sensitivity_precisionCurvatureSlider",
    "sensitivity_precisionOutputBox",
    "sensitivity_precisionPick_Half_speed",
    "sensitivityButtonText",
    "sensitivityPressButton",
    "sensitivityWorksHeld",
    "sensitivityWorksSwitched",
    "sensitivityAlsoUseFor",
    "sensitivityOtherActions",
    "sensitivityWrites",
    "sensitivityRemove",
    "sensitivityCancel",
    "sensitivitySave",
    "sensitivitySaveProblem",
    "sensitivityPrecisionLive",
    "sensitivityRunningNote",
    "sensitivityPressPopup",
]
out["missing"] = [n for n in NAMES if find(n) is None]

# Precision section follows the switch.
out["precisionShownOff"] = shown("sensitivityPrecisionSection")
switch = find("sensitivityPrecisionSwitch")
switch.toggle()
QtCore.QMetaObject.invokeMethod(switch, "toggled")
settle()
out["precisionShownOn"] = shown("sensitivityPrecisionSection")
out["precisionSet"] = ["set", "precisionOn", True] in calls

# Gentle at only for One end.
out["gentleShownCenter"] = shown("sensitivityGentleAt")
model.put(shape="one-end")
settle()
out["gentleShownOneEnd"] = shown("sensitivityGentleAt")

# Quick picks call the model with the curve and the name.
QtCore.QMetaObject.invokeMethod(find("sensitivity_precisionPick_Half_speed"), "clicked")
QtCore.QMetaObject.invokeMethod(find("sensitivity_normalPick_Very_gentle"), "clicked")
settle()
out["picks"] = [c for c in calls if c[0] == "quickPick"]

# Save off with its reason (S156: Precision on needs a button).
model.put(
    buttonText="", canSave=False, saveProblem="Press… to set the precision button."
)
settle()
out["noNotReadMessage"] = find("sensitivityNotReadMessage") is None
out["saveEnabledNoButton"] = find("sensitivitySave").property("enabled")
out["saveProblemShown"] = shown("sensitivitySaveProblem")
model.put(buttonText="Test Stick · Button 5", canSave=True, saveProblem="")
settle()
out["saveEnabledButton"] = find("sensitivitySave").property("enabled")

# Lists: Also use for, other actions, writes.
model.put(
    alsoAxes=[{"key": "parent:axis:2", "name": "Y Axis", "ticked": False}],
    otherActions=["Map to vJoy"],
    writesLines=["Condition · Button 5 held", "  TRUE  Axis Sensitivity · Precision"],
    halfwayText="Half-way gives 40 % output (Normal) · 20 % (Precision)",
    hasSensitivity=True,
    liveValue=0.5,
)
settle()
out["alsoShown"] = shown("sensitivityAlsoUseFor")
tick = find("sensitivityAlso_parent:axis:2")
out["alsoTick"] = tick is not None
if tick is not None:
    tick.toggle()
    QtCore.QMetaObject.invokeMethod(tick, "toggled")
    settle()
out["alsoCalls"] = [c for c in calls if c[0] == "also"]
out["otherText"] = find("sensitivityOtherActions").property("text")
out["halfway"] = find("sensitivityHalfway").property("text")
out["dotShown"] = shown("sensitivityLiveDot")
out["removeShown"] = shown("sensitivityRemove")

# Running: looked at, not saved; Precision live.
model.put(running=True, precisionLive="on")
settle()
out["runningNote"] = shown("sensitivityRunningNote")
out["saveEnabledRunning"] = find("sensitivitySave").property("enabled")
out["removeEnabledRunning"] = find("sensitivityRemove").property("enabled")
out["liveText"] = find("sensitivityPrecisionLive").property("text")
out["liveShown"] = shown("sensitivityPrecisionLive")
model.put(running=False, precisionLive="")
settle()

# Press… (S158): the model listens to the claimed inputs; its captureDone
# closes the prompt. Closing the window while listening stops it.
QtCore.QMetaObject.invokeMethod(find("sensitivityPressButton"), "clicked")
settle()
out["captureStarted"] = [c for c in calls if c[0] == "startCapture"]
out["capturing"] = bool(model.property("capturing"))
out["popupOpen"] = bool(find("sensitivityPressPopup").property("opened"))
prompt = win.findChild(QtCore.QObject, "sensitivityPressPrompt")
out["prompt"] = [prompt.property("text")] if prompt is not None else []
model.finish_capture(True)
settle()
out["popupOpenAfter"] = bool(find("sensitivityPressPopup").property("opened"))
out["cancelledAfterDone"] = [c for c in calls if c[0] == "cancelCapture"]
QtCore.QMetaObject.invokeMethod(find("sensitivityPressButton"), "clicked")
settle()
win.close()
settle()
out["cancelledOnClose"] = [c for c in calls if c[0] == "cancelCapture"]
win.show()
settle()
ev("_pressPopup.close()")
settle()


def esc(press: bool, repeat: bool = False) -> None:
    kind = QtCore.QEvent.Type.KeyPress if press else QtCore.QEvent.Type.KeyRelease
    event = QtGui.QKeyEvent(
        kind,
        QtCore.Qt.Key.Key_Escape,
        QtCore.Qt.KeyboardModifier.NoModifier,
        "",
        repeat,
    )
    QtGui.QGuiApplication.sendEvent(win, event)


def cancels() -> int:
    return len([c for c in calls if c[0] == "cancelCapture"])


# Esc through the window's focus (answer 1a): a tap does nothing ...
win.requestActivate()
QtCore.QMetaObject.invokeMethod(find("sensitivityPressButton"), "clicked")
settle(300)
focus = win.activeFocusItem()
out["escFocus"] = focus.objectName() if focus is not None else ""
before = cancels()
esc(True)
settle(150)
esc(False)
settle(1300)
out["escTap"] = {
    "cancelled": cancels() - before,
    "popupOpen": bool(find("sensitivityPressPopup").property("opened")),
}
# ... held 1 s (with auto-repeat presses) cancels and closes the prompt.
before = cancels()
esc(True)
for _ in range(5):
    settle(100)
    esc(True, repeat=True)
settle(800)
out["escHeld"] = {
    "cancelled": cancels() - before,
    "popupOpen": bool(find("sensitivityPressPopup").property("opened")),
}
esc(False)
settle()

# Fits: nothing wider than the window (text wraps).
content = find("sensitivityScroll")
out["scrollWidth"] = content.property("width") if content is not None else -1
out["windowWidth"] = win.property("width")
out["tooWide"] = []
for name in (
    "sensitivityHalfway",
    "sensitivityOtherActions",
    "sensitivitySave",
    "sensitivityRemove",
    "sensitivityGraph",
):
    item = find(name)
    if item is None or not item.property("visible"):
        continue
    pos = item.mapToItem(win.contentItem(), QtCore.QPointF(0, 0))
    if pos.x() + item.property("width") > win.property("width") + 1:
        out["tooWide"].append(name)
        out.setdefault("wideInfo", []).append([name, pos.x(), item.property("width")])


# Answer 6a: a refused Save names why (an action editor with changes).
model.put(canSave=True, saveProblem="Close the action editor on this axis first.")
settle()
out["paneProblemShown"] = shown("sensitivitySaveProblem")
out["paneProblemText"] = find("sensitivitySaveProblem").property("text")
model.put(saveProblem="")
settle()


def confirm():
    # The open one: a finished question is destroyed a moment later.
    shown = [
        d
        for d in win.findChildren(QtCore.QObject, "confirmDialog")
        if d.property("opened")
    ]
    return shown[-1] if shown else None


def reopen(key: str, title: str) -> None:
    QtQml.QQmlExpression(
        context,
        win,
        "reopen({inputKey: %s, inputTitle: %s})" % (json.dumps(key), json.dumps(title)),
    ).evaluate()
    settle()


# Answer 9a: Sensitivity… again. No changes: it reads the new axis at once.
reopen("parent:axis:2", "Y Axis")
out["reopenClean"] = {
    "asked": confirm() is not None,
    "key": win.property("inputKey"),
    "opened": [c for c in calls if c[0] == "open"][-1],
}
# Changes: it asks first; Cancel keeps the window as it is.
model.put(dirty=True)
reopen("parent:axis:3", "Z Axis")
dialog = confirm()
out["reopenDirty"] = {"asked": dialog is not None}
if dialog is not None:
    out["reopenDirty"].update(
        title=dialog.property("titleText"),
        text=dialog.property("bodyText"),
        action=dialog.property("actionText"),
        undoable=dialog.property("undoable"),
    )
    QtCore.QMetaObject.invokeMethod(dialog, "cancel")
    settle()
out["reopenDirty"]["keyAfterCancel"] = win.property("inputKey")
reopen("parent:axis:3", "Z Axis")
dialog = confirm()
if dialog is not None:
    QtCore.QMetaObject.invokeMethod(dialog, "accept")
    settle()
out["reopenDirty"]["keyAfterDiscard"] = win.property("inputKey")
out["reopenDirty"]["openedAfterDiscard"] = [c for c in calls if c[0] == "open"][-1]

# Save goes through closeActionPanes (no main window here: it runs at once).
QtCore.QMetaObject.invokeMethod(find("sensitivitySave"), "clicked")
settle()
out["saved"] = ["save"] in calls
out["warnings"] = warnings
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
