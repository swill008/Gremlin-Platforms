# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, ANN201, ANN202, N802
# SPDX-License-Identifier: GPL-3.0-only

"""Opens qml/SensitivityWindow.qml off-screen with a fake
SensitivityWindowModel (the stage 2 contract's API, section B), checks its
controls by objectName, drives them and prints what happened as
"RESULT <json>", for test_sensitivity_window_ui.py. Arg: the window size as
"WxH" (default 1100x860); a second arg "scale" runs at UI scale 200 %.
Round 4 (A28 / A20 / A27): no tabs; the Normal/Precision row picks the
curve the settings change."""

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

SIZE = sys.argv[1] if len(sys.argv) > 1 else "1100x860"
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
            "precisionTip": "",
            "leftOut": [],
            "graphNormal": _curve(0, 1),
            "graphPrecision": _curve(0, 1),
            "stickTable": [
                {"name": "Normal", "curve": "normal", "values": [25, 50, 75, 100]}
            ],
            "normalPick": "Linear",
            "precisionPick": "Linear",
            "normalKind": "basic",
            "precisionKind": "basic",
            "normalCurveEditor": None,
            "precisionCurveEditor": None,
            "liveValue": math.nan,
            "outputNow": math.nan,
            "precisionLive": "",
            "previewing": False,
            "canSave": True,
            "saveProblem": "",
            "hasSensitivity": False,
            "layout": None,
            "dirty": False,
            "capturing": False,
        }
        # What advancedEdited answers, per curve.
        self.edited = {"normal": False, "precision": False}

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
    precisionTip = _p("precisionTip", str, changed)
    leftOut = _p("leftOut", list, changed)
    graphNormal = _p("graphNormal", list, changed)
    graphPrecision = _p("graphPrecision", list, changed)
    stickTable = _p("stickTable", list, changed)
    normalPick = _p("normalPick", str, changed)
    precisionPick = _p("precisionPick", str, changed)
    normalKind = _p("normalKind", str, changed)
    precisionKind = _p("precisionKind", str, changed)
    normalCurveEditor = _p("normalCurveEditor", QtCore.QObject, changed)
    precisionCurveEditor = _p("precisionCurveEditor", QtCore.QObject, changed)
    liveValue = _p("liveValue", float, changed)
    outputNow = _p("outputNow", float, changed)
    precisionLive = _p("precisionLive", str, changed)
    previewing = _p("previewing", bool, changed)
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

    @QtCore.Slot(str, str, result=bool)
    def setKind(self, curve, kind):
        calls.append(["setKind", curve, kind])
        self.put(**{curve + "Kind": kind})
        return True

    @QtCore.Slot(str, result=bool)
    def advancedEdited(self, curve):
        calls.append(["advancedEdited", curve])
        return self.edited.get(curve, False)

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


# The Advanced editor's stand-in: the window loads the editor's own qmlPath
# with its action set (the real one is ResponseCurveAction.qml).
_STUB = Path(os.environ.get("TEMP", ".")) / f"sensitivity_stub_{os.getpid()}.qml"
_STUB.write_text(
    "import QtQuick\nItem { objectName: 'stubCurveEditor'; property var action: null;"
    " property int fixedSize: 0; implicitHeight: 40 }\n",
    encoding="utf-8",
)


class FakeCurveEditor(QtCore.QObject):
    qmlPath = QtCore.Property(
        str,
        fget=lambda self: QtCore.QUrl.fromLocalFile(str(_STUB)).toString(),
        constant=True,
    )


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


def _rect(item) -> list[float]:
    """item's [x, y, w, h] in window pixels."""
    pos = item.mapToScene(QtCore.QPointF(0, 0))
    return [pos.x(), pos.y(), item.width(), item.height()]


def _named(root, test) -> list:
    found = []

    def walk(item):
        if test(item):
            found.append(item)
        for sub in item.childItems():
            walk(sub)

    walk(root)
    return found


def _shot_dir() -> str:
    """A "shots=<folder>" argument: pictures of the window for a person."""
    for arg in sys.argv:
        if arg.startswith("shots="):
            return arg[len("shots=") :]
    return ""


def _chart_place() -> dict:
    """Where the chart square, the bars and the readouts are now, and
    whether the whole window shows without scrolling."""
    scroll = find("sensitivityScroll")
    content = scroll.property("contentItem")
    fine = find("sensitivity_normalFineTune")
    return {
        "chart": _rect(find("sensitivityGraph")),
        "stickBar": _rect(find("sensitivityStickBar")),
        "outputBar": _rect(find("sensitivityOutputBar")),
        "readouts": _rect(find("sensitivityReadouts"))[:2],
        "scrollHeight": scroll.property("availableHeight"),
        "contentHeight": content.property("contentHeight"),
        "applyBottom": sum(_rect(find("sensitivityAlsoUseFor"))[1::2]),
        "saveBottom": sum(_rect(find("sensitivitySave"))[1::2]),
        "windowHeight": win.property("height"),
        "fineTuneHeight": fine.property("implicitHeight") if fine else None,
    }


if "real-editor" in sys.argv:
    # The REAL Response Curve editor (ResponseCurveAction.qml) on a detached
    # ResponseCurveModel, as the window's model makes it.
    from action_plugins.response_curve import (  # noqa: E402
        ResponseCurveData,
        ResponseCurveModel,
    )
    from gremlin.types import InputType  # noqa: E402

    # As joystick_gremlin.py sets it: the editor's qmlPath uses it.
    QtCore.QDir.addSearchPath("core_plugins", str(ROOT / "action_plugins"))
    # As the plugin manager registers each action's model.
    QtQml.qmlRegisterType(
        ResponseCurveModel, "Gremlin.ActionPlugins", 1, 0, "ResponseCurveModel"
    )
    shots = _shot_dir()
    # A live stick, both curves and the readouts, as in the mock-ups.
    model.put(
        precisionOn=True,
        buttonText="Test Stick · Button 5",
        graphNormal=_curve(0.4, 1),
        graphPrecision=_curve(0, 0.5),
        stickTable=[
            {"name": "Normal", "curve": "normal", "values": [16, 35, 62, 100]},
            {"name": "Precision", "curve": "precision", "values": [12, 25, 38, 50]},
        ],
        liveValue=0.45,
        outputNow=0.31,
        precisionLive="off",
        previewing=True,
        normalPick="Gentle",
        precisionPick="Half speed",
        alsoAxes=[
            {"key": "parent:axis:2", "name": "Y Axis", "ticked": False},
            {"key": "parent:axis:3", "name": "Z Axis", "ticked": False},
        ],
        precisionTip="Precision button: Test Stick · Button 5 (toggle)",
        works="switched",
        hasSensitivity=True,
    )
    places: dict = {}
    for which in ("normal", "precision"):
        win.setProperty("editing", which)
        settle(300)
        places["basic_" + which] = _chart_place()
        if shots and which == "normal":
            win.grabWindow().save(os.path.join(shots, "r4-basic.png"))

    editors = {}
    for which in ("normal", "precision"):
        win.setProperty("editing", which)
        real = ResponseCurveModel.detached(
            ResponseCurveData(InputType.JoystickAxis), model
        )
        if hasattr(real, "setLive"):
            real.setLive(0.45)
        editors[which] = real
        model.put(**{which + "Kind": "advanced", which + "CurveEditor": real})
        settle(400)
        editor = find("sensitivity_" + which + "CurveEditor").property("item")
        grid = (
            _named(editor, lambda i: i.objectName() == "responseCurveGrid")
            if editor is not None
            else []
        )
        places["advanced_" + which] = dict(
            _chart_place(),
            grid=_rect(grid[0]) if grid else None,
            fixedSize=editor.property("fixedSize") if editor is not None else None,
        )
        if shots and which == "normal":
            win.grabWindow().save(os.path.join(shots, "r4-advanced.png"))
    out["places"] = places

    # The Normal curve's editor in detail.
    win.setProperty("editing", "normal")
    settle(300)
    real = editors["normal"]
    loader = find("sensitivity_normalCurveEditor")
    editor = loader.property("item")
    out["realLoaded"] = editor is not None
    if editor is not None:
        area = find("sensitivityChartArea")
        vis = _named(editor, lambda i: i.objectName() == "responseCurveVis")[0]
        image = _named(vis, lambda i: i.objectName() == "responseCurveGrid")[0]
        line = _named(vis, lambda i: i.objectName() == "responseCurveLine")[0]
        dz_label = _named(
            editor, lambda i: i.objectName() == "responseCurveDeadzoneLabel"
        )[0]
        # The control points: the Repeater's loaded PointControls.
        points = [
            i
            for i in _named(vis, lambda i: "Loader" in i.metaObject().className())
            if i.property("item") is not None
        ]
        points = [p.property("item") for p in points]
        spins = _named(editor, lambda i: "FloatSpinBox" in i.metaObject().className())
        sliders = _named(
            editor, lambda i: "NumericalRangeSlider" in i.metaObject().className()
        )
        out["realEditor"] = {
            "tab": _rect(area),
            "editor": _rect(editor),
            "vis": _rect(vis),
            "visSize": vis.property("size"),
            "widgetSize": real.widget_size,
            "image": _rect(image),
            "line": _rect(line),
            "deadzoneLabel": _rect(dz_label),
            # Each point's centre in window pixels.
            "points": [[r[0] + r[2] / 2, r[1] + r[3] / 2] for r in map(_rect, points)],
            "spins": [_rect(s) for s in spins],
            "sliders": [_rect(s) for s in sliders],
            "readouts": _rect(find("sensitivityReadouts")),
        }

    # The default size: the content's own size with Precision mode on
    # (round 4, item 12): no scrolling, no empty space right or below.
    model.put(normalKind="basic", precisionKind="basic")
    win.setProperty("editing", "normal")
    settle(200)
    fit_w = math.ceil(win.property("_fitWidth"))
    fit_h = math.ceil(win.property("_fitHeight"))
    win.resize(fit_w, fit_h)
    settle(400)
    scroll = find("sensitivityScroll")
    rights = [
        sum(_rect(find(n))[0::2])
        for n in ("sensitivityStickTable", "sensitivityPrecisionSection")
    ]
    out["fit"] = {
        "size": [fit_w, fit_h],
        "window": [win.property("width"), win.property("height")],
        "scrollHeight": scroll.property("availableHeight"),
        "contentHeight": scroll.property("contentItem").property("contentHeight"),
        "chart": find("sensitivityGraph").property("width"),
        "wantChart": round(ev("Style.dp(420)")),
        "rightSpace": win.property("width") - max(rights),
        "bottomSpace": _rect(find("sensitivitySave"))[1]
        - sum(_rect(find("sensitivityAlsoUseFor"))[1::2]),
    }
    if shots:
        win.grabWindow().save(os.path.join(shots, "r4-fit.png"))
    out["warnings"] = warnings
    _STUB.unlink(missing_ok=True)
    print("RESULT " + json.dumps(out), flush=True)
    smoke_exit(0)

NAMES = [
    "sensitivityControlStyle",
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
    "sensitivityGraphKey",
    "sensitivityGraphChart",
    "sensitivityGraphTap",
    "sensitivityLiveDotOther",
    "sensitivityChartArea",
    "sensitivityReadouts",
    "sensitivity_normalStartFrom",
    "sensitivity_normalFineTune",
    "sensitivityBars",
    "sensitivityStickBar",
    "sensitivityOutputBar",
    "sensitivityNowLine",
    "sensitivityOutputNow",
    "sensitivityOutputNowValue",
    "sensitivityOutputNowAfter",
    "sensitivityPrecisionNow",
    "sensitivityStickTable",
    "sensitivityTop",
    "sensitivityRule",
    "sensitivityCurveChoice",
    "sensitivityEditNormal",
    "sensitivityEditPrecision",
    "sensitivityCurveKind",
    "sensitivityKindBasic",
    "sensitivityKindAdvanced",
    "sensitivity_normalBasic",
    "sensitivity_normalAdvanced",
    "sensitivity_normalCurveEditor",
    "sensitivityPrecisionRow",
    "sensitivityPrecisionSwitch",
    "sensitivityPrecisionLabel",
    "sensitivityPrecisionSection",
    "sensitivity_precisionCurvatureSlider",
    "sensitivity_precisionOutputBox",
    "sensitivity_precisionPick_Half_speed",
    "sensitivityButtonText",
    "sensitivityPressButton",
    "sensitivityWorksHeld",
    "sensitivityWorksSwitched",
    "sensitivityAlsoUseFor",
    "sensitivityRemove",
    "sensitivityCancel",
    "sensitivitySave",
    "sensitivitySaveProblem",
    "sensitivityPrecisionLive",
    "sensitivityRunningNote",
    "sensitivityPressPopup",
]
out["missing"] = [n for n in NAMES if find(n) is None]


def tip(name: str) -> str:
    item = find(name)
    return item.property("tip") if item is not None else None


# Precision mode off: no Normal/Precision row, Normal is edited.
out["precisionShownOff"] = shown("sensitivityPrecisionSection")
out["choiceShownOff"] = shown("sensitivityCurveChoice")
switch = find("sensitivityPrecisionSwitch")
switch.toggle()
QtCore.QMetaObject.invokeMethod(switch, "toggled")
settle()
out["precisionShownOn"] = shown("sensitivityPrecisionSection")
out["choiceShownOn"] = shown("sensitivityCurveChoice")
out["precisionSet"] = ["set", "precisionOn", True] in calls

# The Normal/Precision row picks the curve the settings below change.
out["editAtOpen"] = {
    "editing": win.property("editing"),
    "normalChecked": find("sensitivityEditNormal").property("checked"),
    "normalShown": shown("sensitivity_normalBasic"),
    "precisionShown": shown("sensitivity_precisionBasic"),
}
QtCore.QMetaObject.invokeMethod(find("sensitivityEditPrecision"), "clicked")
settle()
out["editPrecision"] = {
    "editing": win.property("editing"),
    "precisionChecked": find("sensitivityEditPrecision").property("checked"),
    "normalShown": shown("sensitivity_normalBasic"),
    "precisionShown": shown("sensitivity_precisionBasic"),
    "graphEditing": find("sensitivityGraphPart").property("editing"),
}
QtCore.QMetaObject.invokeMethod(find("sensitivityEditNormal"), "clicked")
settle()
out["editBack"] = win.property("editing")


def left(name: str) -> float:
    return _rect(find(name))[0]


# Shared columns: the first and second choices line up row to row.
out["columns"] = {
    "first": [
        left(n)
        for n in (
            "sensitivityShapeCenter",
            "sensitivityEditNormal",
            "sensitivityKindBasic",
        )
    ],
    "second": [
        left(n)
        for n in (
            "sensitivityShapeOneEnd",
            "sensitivityEditPrecision",
            "sensitivityKindAdvanced",
        )
    ],
    "secondGap": left("sensitivityShapeOneEnd")
    - (
        left("sensitivityShapeCenter")
        + find("sensitivityShapeCenter").property("implicitWidth")
    ),
}

# Tooltips in place of the grey notes (round 4, item 6).
out["tips"] = {
    "switch": tip("sensitivityPrecisionSwitch"),
    "label": tip("sensitivityPrecisionLabel"),
    "hold": tip("sensitivityWorksHeld"),
    "toggle": tip("sensitivityWorksSwitched"),
    "normalPrecision": tip("sensitivityEditNormal"),
    "basic": tip("sensitivityKindBasic"),
    "advanced": tip("sensitivityKindAdvanced"),
    "key": tip("sensitivityGraphKey"),
    "dot": tip("sensitivityLiveDot"),
    "hollow": tip("sensitivityLiveDotOther"),
    "bars": tip("sensitivityBars"),
    "outputNow": tip("sensitivityOutputNow"),
}
out["worksTexts"] = [
    find("sensitivityWorksHeld").property("text"),
    find("sensitivityWorksSwitched").property("text"),
]
out["rowLabels"] = [
    t
    for t in (
        "Control style",
        "Normal/Precision",
        "Curve",
        "Precision mode",
        "Precision button",
    )
    if any(
        i.property("text") == t
        for i in _named(win.contentItem(), lambda i: i.property("text") == t)
    )
]

# Curvature runs -100..+100 (round 4, item 9).
out["curvatureRange"] = [
    [find(n).property("from"), find(n).property("to")]
    for n in ("sensitivity_normalCurvatureSlider", "sensitivity_normalCurvatureBox")
]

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

# The pick the values match is lit; none for values of your own.
model.put(normalPick="Gentle", precisionPick="")
settle()
out["pickLit"] = {
    name: bool(find("sensitivity_normalPick_" + name).property("highlighted"))
    for name in ("Linear", "Gentle", "Very_gentle", "Half_speed")
}
out["precisionPickLit"] = [
    name
    for name in ("Linear", "Gentle", "Very_gentle", "Half_speed")
    if find("sensitivity_precisionPick_" + name).property("highlighted")
]

# The Curvature and Output range tooltips follow Control style.
out["helpOneEnd"] = [
    tip("sensitivity_normalCurvatureSlider"),
    tip("sensitivity_normalOutputSlider"),
]
model.put(shape="center")
settle()
out["helpCenter"] = [
    tip("sensitivity_normalCurvatureSlider"),
    tip("sensitivity_normalOutputSlider"),
]
out["helpBoxes"] = [
    tip("sensitivity_normalCurvatureBox"),
    tip("sensitivity_normalOutputBox"),
]

# Save off with its reason (S156: Precision on needs a button).
model.put(
    buttonText="", canSave=False, saveProblem="Press… to set the precision button."
)
settle()
out["noNotReadMessage"] = find("sensitivityNotReadMessage") is None
out["saveEnabledNoButton"] = find("sensitivitySave").property("enabled")
out["saveProblemShown"] = shown("sensitivitySaveProblem")
out["saveProblemColor"] = find("sensitivitySaveProblem").property("color").name()
out["warnColor"] = ev("Style.warn").name()
out["pressLitNoButton"] = bool(find("sensitivityPressButton").property("highlighted"))
_save_item = find("sensitivitySave")
_problem_item = find("sensitivitySaveProblem")
_pp = _problem_item.mapToItem(win.contentItem(), QtCore.QPointF(0, 0))
_sp = _save_item.mapToItem(win.contentItem(), QtCore.QPointF(0, 0))
# Right beside Save: on its line, just left of it (or wrapped at narrow sizes).
out["problemBeside"] = {
    "sameLine": abs(_pp.y() - _sp.y()) < 1,
    "gap": _sp.x() - (_pp.x() + _problem_item.property("width")),
}
model.put(buttonText="Test Stick · Button 5", canSave=True, saveProblem="")
settle()
out["saveEnabledButton"] = find("sensitivitySave").property("enabled")
out["pressLitButton"] = bool(find("sensitivityPressButton").property("highlighted"))

# Lists: Apply to other axes on this device; the readouts.
model.put(
    alsoAxes=[{"key": "parent:axis:2", "name": "Y Axis", "ticked": False}],
    stickTable=[
        {"name": "Normal", "curve": "normal", "values": [16, 35, 62, 100]},
        {"name": "Precision", "curve": "precision", "values": [12, 25, 38, 50]},
    ],
    hasSensitivity=True,
    liveValue=0.5,
    outputNow=0.3,
    leftOut=["Response Curve"],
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
out["mutedColor"] = ev("Style.fgMuted").name()
out["outputNow"] = {
    "value": find("sensitivityOutputNowValue").property("text"),
    "valueBold": find("sensitivityOutputNowValue").property("font").bold(),
    "after": find("sensitivityOutputNowAfter").property("text"),
    "headings": [
        i.property("text")
        for i in _named(
            find("sensitivityNowLine"),
            lambda i: i.property("text") in ("Output now", "Precision"),
        )
    ],
    "headingColors": sorted(
        {
            i.property("color").name()
            for i in _named(
                find("sensitivityNowLine"),
                lambda i: i.property("text") in ("Output now", "Precision"),
            )
        }
    ),
}
out["barsShown"] = shown("sensitivityBars")
out["barTexts"] = [
    find("sensitivityStickBarText").property("text"),
    find("sensitivityOutputBarText").property("text"),
]
out["previewTipOff"] = tip("sensitivityOutputNow")
out["previewBarsTipOff"] = tip("sensitivityBars")
# The key sits below the Stick at table (round 4, item 11).
_table = _rect(find("sensitivityStickTable"))
out["keyBelowTable"] = _rect(find("sensitivityGraphKey"))[1] >= _table[1] + _table[3]
_now = _rect(find("sensitivityNowLine"))
out["nowAboveTable"] = _now[1] + _now[3] <= _table[1]
out["stickCells"] = [
    find(n).property("text") if find(n) is not None else None
    for n in (
        "sensitivityStickRow_normal",
        "sensitivityStick_normal_0",
        "sensitivityStick_normal_3",
        "sensitivityStickRow_precision",
        "sensitivityStick_precision_3",
    )
]


def all_texts() -> list[str]:
    texts = []

    def walk(item):
        text = item.property("text")
        if isinstance(text, str):
            texts.append(text)
        for sub in item.childItems():
            walk(sub)

    walk(win.contentItem())
    return texts


_OLD = (
    "Half-way",
    "Quick picks",
    "Saving writes these actions",
    "Save writes",
    "Also on this axis",
    "Also use for",
    "Shape around",
    "Works",
    "While held",
    "Press on, press off",
    "Use a Precision curve",
    "Remove sensitivity",
    "Preview only",
    "Filled dot",
)
out["oldWords"] = [t for t in all_texts() if any(w in t for w in _OLD)]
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
out["liveColor"] = find("sensitivityPrecisionLive").property("color").name()
out["precisionColor"] = QtGui.QColor(ev("Style.series[3]")).name()
out["previewTipRunning"] = tip("sensitivityOutputNow")
model.put(running=False, precisionLive="")
settle()

# Run off: the preview names Precision on/off; the button is the tooltip.
model.put(
    precisionLive="on",
    previewing=True,
    precisionTip="Precision button: Test Stick · Button 5 (hold)",
)
settle()
out["previewLiveText"] = find("sensitivityPrecisionLive").property("text")
out["previewTipPreviewing"] = tip("sensitivityOutputNow")
out["precisionNowTip"] = tip("sensitivityPrecisionNow")
model.put(precisionLive="off", previewing=True)
settle()
out["previewLiveOff"] = find("sensitivityPrecisionLive").property("text")
model.put(precisionLive="", previewing=False)
settle()


def lerp(values: list, x: float) -> float:
    t = max(0.0, min(1.0, (x + 1) / 2)) * (len(values) - 1)
    i = min(len(values) - 2, int(math.floor(t)))
    f = t - i
    return values[i] * (1 - f) + values[i + 1] * f


def dot_value(name: str = "sensitivityLiveDot") -> float:
    dot = find(name)
    size = find("sensitivityGraph").property("width")
    cy = dot.property("y") + dot.property("height") / 2
    return 1 - 2 * cy / size


# The dot sits on the curve in use (S160): Normal while precision is off,
# Precision while on; Basic and Advanced (Response Curve), Run off and on.
_advanced_normal = [
    (-1 + i / 50) * (0.4 if abs(-1 + i / 50) < 0.5 else 1.0) for i in range(101)
]
dots = []
for kind in ("basic", "advanced"):
    graph_n = _curve(0.4, 1) if kind == "basic" else _advanced_normal
    graph_p = _curve(0, 0.5) if kind == "basic" else _curve(0.2, 0.6)
    for running in (False, True):
        for live in ("off", "on"):
            model.put(
                precisionOn=True,
                normalKind=kind,
                precisionKind=kind,
                graphNormal=graph_n,
                graphPrecision=graph_p,
                liveValue=0.37,
                running=running,
                previewing=not running,
                precisionLive=live,
            )
            settle()
            want = lerp(graph_p if live == "on" else graph_n, 0.37)
            other = lerp(graph_n if live == "on" else graph_p, 0.37)
            got = dot_value()
            hollow = dot_value("sensitivityLiveDotOther")
            dots.append(
                {
                    "kind": kind,
                    "running": running,
                    "live": live,
                    # Advanced: the editor draws the chart (and its dot).
                    "chartShown": shown("sensitivityGraphChart"),
                    "shown": shown("sensitivityLiveDot"),
                    "hollowShown": shown("sensitivityLiveDotOther"),
                    "error": abs(got - want),
                    "otherError": abs(got - other),
                    "hollowError": abs(hollow - other),
                }
            )
out["dots"] = dots

# A click on the faint curve edits it; a click away from both does nothing
# (round 4, item 3).
model.put(
    precisionOn=True,
    normalKind="basic",
    precisionKind="basic",
    graphNormal=_curve(0.4, 1),
    graphPrecision=_curve(0, 0.5),
)
win.setProperty("editing", "normal")
settle()
graph = find("sensitivityGraphPart")
size = find("sensitivityGraph").property("width")


def _px(x: float, y: float) -> tuple[float, float]:
    return (x + 1) / 2 * size, (1 - y) / 2 * size


def click_at(x: float, y: float) -> None:
    px, py = _px(x, y)
    pos = find("sensitivityGraph").mapToScene(QtCore.QPointF(px, py))
    for kind in (
        QtCore.QEvent.Type.MouseButtonPress,
        QtCore.QEvent.Type.MouseButtonRelease,
    ):
        event = QtGui.QMouseEvent(
            kind,
            pos,
            pos,
            QtCore.Qt.MouseButton.LeftButton,
            QtCore.Qt.MouseButton.LeftButton
            if kind == QtCore.QEvent.Type.MouseButtonPress
            else QtCore.Qt.MouseButton.NoButton,
            QtCore.Qt.KeyboardModifier.NoModifier,
        )
        QtGui.QGuiApplication.sendEvent(win, event)
        settle(60)
    settle(200)


click_at(0.8, 0.4)  # on the Precision curve (0.5 * 0.8)
out["clickFaint"] = win.property("editing")
click_at(-0.6, 0.9)  # on neither
out["clickNowhere"] = win.property("editing")
click_at(0.8, lerp(_curve(0.4, 1), 0.8))  # on the Normal curve
out["clickNormal"] = win.property("editing")
win.setProperty("editing", "normal")
model.put(
    running=False,
    previewing=False,
    precisionLive="",
    normalKind="basic",
    precisionKind="basic",
    graphNormal=_curve(0, 1),
    graphPrecision=_curve(0, 1),
    liveValue=0.5,
)
settle()

# Curve: Basic → Advanced at once (the model's setKind); the Response
# Curve editor loads with the window's private copy as its action.
win.setProperty("editing", "normal")
settle()
QtCore.QMetaObject.invokeMethod(find("sensitivityKindAdvanced"), "clicked")
settle()
out["kindCalls"] = [c for c in calls if c[0] == "setKind"]
editor = FakeCurveEditor()
model.put(normalCurveEditor=editor)
settle()
loaded = find("stubCurveEditor")
out["advanced"] = {
    "basicShown": shown("sensitivity_normalBasic"),
    "advancedShown": shown("sensitivity_normalAdvanced"),
    "loaded": loaded is not None,
    "actionIsEditor": loaded is not None and loaded.property("action") is editor,
    # The window gives the editor its chart's size.
    "fixedSize": loaded.property("fixedSize") if loaded is not None else None,
    "chartSize": find("sensitivityGraph").property("width"),
}


def confirm():
    # The open one: a finished question is destroyed a moment later.
    shown = [
        d
        for d in win.findChildren(QtCore.QObject, "confirmDialog")
        if d.property("opened")
    ]
    return shown[-1] if shown else None


# Advanced → Basic: not changed, no question (round 4, item 2).
model.edited["normal"] = False
QtCore.QMetaObject.invokeMethod(find("sensitivityKindBasic"), "clicked")
settle()
out["toBasicUnchanged"] = {
    "asked": confirm() is not None,
    "calls": [c for c in calls if c[0] in ("setKind", "advancedEdited")],
}
# Changed: it asks first; Cancel keeps the custom curve.
model.put(normalKind="advanced")
settle()
calls[:] = [c for c in calls if c[0] not in ("setKind", "advancedEdited")]
model.edited["normal"] = True
QtCore.QMetaObject.invokeMethod(find("sensitivityKindBasic"), "clicked")
settle()
dialog = confirm()
out["toBasic"] = {"asked": dialog is not None}
if dialog is not None:
    out["toBasic"].update(
        title=dialog.property("titleText"),
        text=dialog.property("bodyText"),
        action=dialog.property("actionText"),
    )
    QtCore.QMetaObject.invokeMethod(dialog, "cancel")
    settle()
out["toBasic"]["afterCancel"] = [c for c in calls if c[0] == "setKind"]
QtCore.QMetaObject.invokeMethod(find("sensitivityKindBasic"), "clicked")
settle()
dialog = confirm()
if dialog is not None:
    QtCore.QMetaObject.invokeMethod(dialog, "accept")
    settle()
out["toBasic"]["afterReplace"] = [c for c in calls if c[0] == "setKind"]
model.put(normalCurveEditor=None)
settle()
out["editorGone"] = find("sensitivity_normalCurveEditor").property("item") is None

# No live value (the axis never seen): empty bar frames, no Output now.
model.put(liveValue=math.nan, outputNow=math.nan)
settle()
out["barsShownNoLive"] = shown("sensitivityBars")
out["barTracksShownNoLive"] = shown("sensitivityStickBarTrack") and shown(
    "sensitivityOutputBarTrack"
)
out["barFillsShownNoLive"] = shown("sensitivityStickBarFill") or shown(
    "sensitivityOutputBarFill"
)
out["outputNowShownNoLive"] = shown("sensitivityOutputNow")

# Remove (S159, A27): red, asks a short question; Cancel keeps it.
model.put(hasSensitivity=True)
settle()
out["removeText"] = find("sensitivityRemove").property("text")
out["removeIsDanger"] = (
    "DangerButton" in find("sensitivityRemove").metaObject().className()
)
QtCore.QMetaObject.invokeMethod(find("sensitivityRemove"), "clicked")
settle()
dialog = confirm()
out["removeAsk"] = {"asked": dialog is not None}
if dialog is not None:
    out["removeAsk"].update(
        title=dialog.property("titleText"),
        text=dialog.property("bodyText"),
        action=dialog.property("actionText"),
    )
    QtCore.QMetaObject.invokeMethod(dialog, "cancel")
    settle()
out["removeAsk"]["removed"] = ["remove"] in calls
model.put(liveValue=0.5, outputNow=0.3)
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
    "sensitivityStickTable",
    "sensitivityStickList",
    "sensitivityNowLine",
    "sensitivityPrecisionRow",
    "sensitivityPrecisionSection",
    "sensitivityControlStyle",
    "sensitivityCurveKind",
    "sensitivityAlsoUseFor",
    "sensitivityBars",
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
_STUB.unlink(missing_ok=True)
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
