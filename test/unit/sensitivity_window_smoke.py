# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, ANN201, ANN202, N802
# SPDX-License-Identifier: GPL-3.0-only

"""Opens qml/SensitivityWindow.qml off-screen with a fake
SensitivityWindowModel (the stage 2 contract's API, section B), checks its
controls by objectName, drives them and prints what happened as
"RESULT <json>", for test_sensitivity_window_ui.py. Arg: the window size as
"WxH" (default 1100x860); a second arg "scale" runs at UI scale 200 %.
Round 4 (A28 / A20 / A27): no tabs; the Normal/Precision row picks the
curve the settings change. Round 5 (A29 / A30): Undo / Redo keys, the
right-click menu and the Undo steps the window ends (commitStep). Round 6:
bars right of the chart, the Stick at table and key under it, Save's reason
as its tooltip, the Output bar's tooltip, Apply on two lines; "fit-open"
opens the window the page's way (Helpers.createComponent, the real
ToolWindowMemory) on a large screen and checks it opens at its content's
size every time. "scale150" runs at UI scale 150 %. Round 7: nothing shows
or hides on a toggle (unused parts grey), Gentle at None / Center / Start /
End (the model's gentle / setGentle), no running note line, and the window's
fitted size and the chart's parts stay put whatever is toggled."""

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
sys.path.insert(0, str(ROOT / "test"))

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402, F401

import gremlin.ui.device  # noqa: E402, F401  (Gremlin.Device, imported by the QML)
import gremlin.ui.model_factory  # noqa: E402, F401  (the singleton)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)

SIZE = sys.argv[1] if len(sys.argv) > 1 else "1100x860"
SCALE = {"scale": 200, "scale150": 150}.get(
    sys.argv[2] if len(sys.argv) > 2 else "", 100
)
FIT_OPEN = "fit-open" in sys.argv
if FIT_OPEN or SIZE == "fit":
    # A 2560x1440 screen, so the window's size isn't held to the offscreen
    # platform's 800x600 (the file is read from the working folder: a drive
    # letter's colon would end the platform's options).
    _screen_dir = (
        Path(os.environ.get("TEMP", ".")) / f"sensitivity_screen_{os.getpid()}"
    )
    _screen_dir.mkdir(parents=True, exist_ok=True)
    (_screen_dir / "screen.json").write_text(
        json.dumps(
            {
                "screens": [
                    {
                        "name": "big",
                        "x": 0,
                        "y": 0,
                        "width": 2560,
                        "height": 1440,
                        "logicalDpi": 96,
                        "logicalBaseDpi": 96,
                        "dpr": 1,
                    }
                ]
            }
        ),
        encoding="utf-8",
    )
    os.chdir(_screen_dir)
    os.environ["QT_QPA_PLATFORM"] = "offscreen:configfile=screen.json"

calls: list[list] = []
warnings: list[str] = []


def _handler(mode, context, message) -> None:
    if (
        mode != QtCore.QtMsgType.QtDebugMsg
        and "qml" in (context.file or "").lower() + message.lower()
    ):
        warnings.append(message)


QtCore.qInstallMessageHandler(_handler)

# As joystick_gremlin.py does: Qt then reports a Binding whose property is
# written from elsewhere (qt.qml.binding.removal) as a message, caught above.
QtCore.QLoggingCategory.setFilterRules("qt.qml.binding.removal.info=true")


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
            # Round 7: none | center | start | end (setGentle).
            "gentle": "center",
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
            "outputTip": "",
            "graphNormal": _curve(0, 1),
            "graphPrecision": _curve(0, 1),
            # Round 7: the Precision row is always there.
            "stickTable": [
                {"name": "Normal", "curve": "normal", "values": [25, 50, 75, 100]},
                {
                    "name": "Precision",
                    "curve": "precision",
                    "values": [25, 50, 75, 100],
                },
            ],
            "normalPick": "Linear",
            "precisionPick": "Linear",
            "normalKind": "basic",
            "precisionKind": "basic",
            "normalCurveEditor": None,
            "precisionCurveEditor": None,
            # Round 8: the grey editor shown for a Basic curve.
            "placeholderEditor": None,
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
            "canUndo": False,
            "canRedo": False,
        }

    def put(self, **kw: object) -> None:
        self.v.update(kw)
        self.changed.emit()

    title = _p("title", str, changed)
    running = _p("running", bool, changed)
    shape = _p("shape", str, changed, True)
    gentleEnd = _p("gentleEnd", str, changed, True)
    gentle = _p("gentle", str, changed)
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
    outputTip = _p("outputTip", str, changed)
    graphNormal = _p("graphNormal", list, changed)
    graphPrecision = _p("graphPrecision", list, changed)
    stickTable = _p("stickTable", list, changed)
    normalPick = _p("normalPick", str, changed)
    precisionPick = _p("precisionPick", str, changed)
    normalKind = _p("normalKind", str, changed)
    precisionKind = _p("precisionKind", str, changed)
    normalCurveEditor = _p("normalCurveEditor", QtCore.QObject, changed)
    precisionCurveEditor = _p("precisionCurveEditor", QtCore.QObject, changed)
    placeholderEditor = _p("placeholderEditor", QtCore.QObject, changed)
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
    canUndo = _p("canUndo", bool, changed)
    canRedo = _p("canRedo", bool, changed)

    # Round 7: Gentle at (one Undo step; the window ends it).
    @QtCore.Slot(str)
    def setGentle(self, value):
        calls.append(["setGentle", value])
        self.put(gentle=value)

    # Round 5: Undo steps and the menu's actions.
    @QtCore.Slot()
    def commitStep(self):
        calls.append(["commitStep"])

    @QtCore.Slot()
    def undo(self):
        calls.append(["undo"])

    @QtCore.Slot()
    def redo(self):
        calls.append(["redo"])

    @QtCore.Slot(str, str)
    def copyCurve(self, from_, to):
        calls.append(["copyCurve", from_, to])

    @QtCore.Slot(str)
    def resetToLinear(self, curve):
        calls.append(["resetToLinear", curve])

    @QtCore.Slot(str)
    def resetBasicToDefault(self, curve):
        calls.append(["resetBasicToDefault", curve])

    @QtCore.Slot()
    def revertToSaved(self):
        calls.append(["revertToSaved"])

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

    @QtCore.Slot()
    def traceCancel(self):
        pass

    @QtCore.Slot(str)
    def traceTab(self, curve):
        pass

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
    " property int fixedSize: 0; implicitHeight: 40;"
    " property bool pointBoxesLeft: false; property bool showGrid: true;"
    " property var extraActions: []; signal editFinished() }\n",
    encoding="utf-8",
)


class FakeCurveEditor(QtCore.QObject):
    qmlPath = QtCore.Property(
        str,
        fget=lambda self: QtCore.QUrl.fromLocalFile(str(_STUB)).toString(),
        constant=True,
    )


# The window makes the model itself (`SensitivityWindowModel {}`, import
# Gremlin.Backend): the fake stands in under that name. The real-editor run
# loads the Rust module too (the editor's types are in it), which owns the
# Backend name, so there the fake has its own module (Gremlin.SensitivityFake)
# and the window is loaded from a copy of its file that imports it instead.
REAL_EDITOR = "real-editor" in sys.argv
QtQml.qmlRegisterType(
    FakeSensitivityModel,
    "Gremlin.SensitivityFake" if REAL_EDITOR else "Gremlin.Backend",
    1,
    0,
    "SensitivityWindowModel",
)


def _window_url() -> QtCore.QUrl:
    import tempfile

    text = (ROOT / "qml" / "SensitivityWindow.qml").read_text(encoding="utf-8")
    base = (ROOT / "qml").as_uri()
    nl = chr(10)
    text = text.replace(
        "import Gremlin.Backend" + nl, "import Gremlin.SensitivityFake" + nl, 1
    )
    text = text.replace('import "helpers.js"', f'import "{base}/helpers.js"', 1)
    text = text.replace('import "confirm.js"', f'import "{base}/confirm.js"', 1)
    text = text.replace(
        "import Gremlin.UI" + nl, f'import Gremlin.UI{nl}import "{base}"{nl}', 1
    )
    folder = Path(tempfile.mkdtemp(prefix="sensitivity_fake_"))
    path = folder / "SensitivityWindow.qml"
    path.write_text(text, encoding="utf-8")
    return QtCore.QUrl.fromLocalFile(str(path))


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


def _page_function(name: str) -> str:
    """A function's whole text from DeviceBindingsPage.qml (brace matched)."""
    text = (ROOT / "qml" / "DeviceBindingsPage.qml").read_text(encoding="utf-8")
    start = text.index("    function " + name + "(")
    depth = 0
    for i in range(text.index("{", start), len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0:
            return text[start : i + 1]
    raise ValueError(name)


def _fit_open() -> None:
    """Round 6, item 8: the window opens at its content's size every time.
    The page's own openSensitivity (its text, run as is) opens it through
    Helpers.createComponent with the real ToolWindowMemory / WindowPlacement
    (saving to the temp profile): open, resize larger (the size is saved),
    close, open again; then larger again and Sensitivity… for another axis
    while it is open (the re-used window)."""
    from gremlin.ui import window_placement  # noqa: E402

    probe = QtQml.QQmlComponent(engine)
    probe.setData(
        (
            "import QtQuick\n"
            'import "helpers.js" as Helpers\n'
            "QtObject {\n"
            '    property string guid: "{guid}"\n'
            '    property string deviceName: "Test Stick"\n'
            '    property string mode: "Default"\n'
            "    property var _layout: null\n"
            + _page_function("openSensitivity")
            + "\n}\n"
        ).encode("utf-8"),
        QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "SensitivityFitProbe.qml")),
    )
    page = probe.create()
    result: dict = {"errors": [e.toString() for e in probe.errors()], "scale": SCALE}
    if page is None:
        print("RESULT " + json.dumps(result), flush=True)
        smoke_exit(1)

    def open_axis(key: str, title: str):
        got = QtQml.QQmlExpression(
            QtQml.QQmlEngine.contextForObject(page),
            page,
            "openSensitivity(%s, %s)" % (json.dumps(key), json.dumps(title)),
        ).evaluate()
        got = got[0] if isinstance(got, tuple) else got
        settle(500)
        return got

    def state(window) -> dict:
        ctx = QtQml.QQmlEngine.contextForObject(window)

        def wev(code: str):
            value = QtQml.QQmlExpression(ctx, window, code).evaluate()
            return value[0] if isinstance(value, tuple) else value

        def rect(name: str) -> list[float]:
            item = window.findChild(QtQuick.QQuickItem, name)
            pos = item.mapToScene(QtCore.QPointF(0, 0))
            return [pos.x(), pos.y(), item.width(), item.height()]

        scroll = window.findChild(QtQuick.QQuickItem, "sensitivityScroll")
        chart = rect("sensitivityChartBlock")
        bars = rect("sensitivityOutputBar")
        page_rect = rect("sensitivityPage")
        return {
            "size": [window.width(), window.height()],
            "fit": [
                round(wev("Math.max(minimumWidth, Style.fitWidth(_fitWidth, Screen))")),
                round(
                    wev("Math.max(minimumHeight, Style.fitHeight(_fitHeight, Screen))")
                ),
            ],
            "rawFit": [math.ceil(wev("_fitWidth")), math.ceil(wev("_fitHeight"))],
            "screen": [
                wev("Screen.desktopAvailableWidth"),
                wev("Screen.desktopAvailableHeight"),
            ],
            "scrollHeight": scroll.property("availableHeight"),
            "contentHeight": scroll.property("contentItem").property("contentHeight"),
            # The chart block's room left and right in the page.
            "blockLeft": chart[0] - page_rect[0],
            "blockRight": page_rect[0] + page_rect[2] - (bars[0] + bars[2]),
            "precisionOn": bool(wev("_model.precisionOn")),
            "parts": {
                "precisionRow": wev("_precisionRowWidth"),
                "basicBlock": wev("_chart.basicBlockWidth"),
                "advancedBlock": wev("_chart.advancedBlockWidth"),
                "readouts": wev("_chart.readoutsWidth"),
                "chart": wev("_chart.size"),
            },
        }

    first = open_axis("parent:axis:1", "X Axis")
    result["first"] = state(first)
    first.resize(first.width() + 700, first.height() + 300)
    settle(800)
    result["resized"] = [first.width(), first.height()]
    first.close()
    settle(500)
    result["saved"] = window_placement._tool_map(window_placement._ensure()).get(
        "sensitivity"
    )
    again = open_axis("parent:axis:1", "X Axis")
    result["newWindow"] = again is not first
    result["again"] = state(again)
    again.resize(again.width() + 500, again.height() + 200)
    settle(800)
    other = open_axis("parent:axis:2", "Y Axis")
    result["reused"] = other is again
    result["reopened"] = state(other)
    result["reopenedKey"] = other.property("inputKey")
    shots = [a[len("shots=") :] for a in sys.argv if a.startswith("shots=")]
    if shots:
        other.grabWindow().save(os.path.join(shots[0], f"r7-fit-{SCALE}.png"))
    result["warnings"] = warnings
    print("RESULT " + json.dumps(result), flush=True)
    smoke_exit(0)


if FIT_OPEN:
    _fit_open()

component = QtQml.QQmlComponent(
    engine,
    _window_url()
    if REAL_EDITOR
    else QtCore.QUrl.fromLocalFile(str(ROOT / "qml" / "SensitivityWindow.qml")),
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
# "fit": the size load() gives it (the content's own size).
w, h = (0, 0) if SIZE == "fit" else (int(n) for n in SIZE.split("x"))
win.setProperty("minimumWidth", 1)
win.setProperty("minimumHeight", 1)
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
# Round 8: the placeholder curve the grey editor shows for a Basic curve.
_placeholder = FakeCurveEditor()
model.put(placeholderEditor=_placeholder)
ev("load()")
settle(600)
# load() fits the window to its content (round 6, item 8; it refits while
# the rows settle, 300 ms); then the size this run is about.
if w and h:
    win.resize(w, h)
settle(300)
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
    which = win.property("editing")
    loader = find("sensitivity_" + which + "CurveEditor")
    item = loader.property("item") if loader is not None else None
    chosen = (
        _named(item, lambda i: i.objectName() == "responseCurveChosenPoint")
        if item is not None
        else []
    )
    return {
        "chart": _rect(find("sensitivityGraph")),
        "editor": _rect(item) if item is not None else None,
        "chosenPoint": _rect(chosen[0]) if chosen else None,
        "startFrom": _rect(find("sensitivity_" + which + "StartFrom")),
        "fineTune": _rect(find("sensitivity_" + which + "FineTune")),
        "editorEnabled": bool(loader.property("enabled")) if loader else None,
        "basicEnabled": bool(
            find("sensitivity_" + which + "Basic").property("enabled")
        ),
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
    from action_plugins.response_curve import ResponseCurveData  # noqa: E402
    from action_plugins.response_curve.model import (  # noqa: E402
        ResponseCurveModel,
    )
    from gremlin.types import InputType  # noqa: E402

    # As joystick_gremlin.py sets it: the editor's qmlPath uses it.
    QtCore.QDir.addSearchPath("core_plugins", str(ROOT / "action_plugins"))
    # The editor's QML types are the Rust module's (ResponseCurveModel, Deadzone).
    import rust_response_curve  # noqa: E402  # pyright: ignore[reportMissingImports]

    from gremlin import rust_ui  # noqa: E402

    rust_ui.load()
    # Round 8: the model's placeholder (a straight line, never saved) in
    # the real editor, grey, for a Basic curve.
    _placeholder = ResponseCurveModel.detached(
        ResponseCurveData(InputType.JoystickAxis), model
    )
    model.put(placeholderEditor=_placeholder.qobject)
    settle(400)
    shots = _shot_dir()
    if shots:
        # Round 7: the grey parts (Precision mode off, One end, Gentle at
        # None, no other axes, nothing saved).
        model.put(shape="one-end", gentle="none", liveValue=0.06, outputNow=0.06)
        settle(300)
        win.grabWindow().save(os.path.join(shots, "r7-grey.png"))
        model.put(shape="center", gentle="center")
        settle(200)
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
            win.grabWindow().save(os.path.join(shots, "r8-basic.png"))

    editors = {}
    for which in ("normal", "precision"):
        win.setProperty("editing", which)
        real = ResponseCurveModel.detached(
            ResponseCurveData(InputType.JoystickAxis), model
        )
        if hasattr(real, "setLive"):
            real.setLive(0.45)
        editors[which] = real
        model.put(**{which + "Kind": "advanced", which + "CurveEditor": real.qobject})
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
            win.grabWindow().save(os.path.join(shots, "r8-advanced.png"))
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
            "widgetSize": rust_response_curve.widget_size(real),
            "image": _rect(image),
            "line": _rect(line),
            "deadzoneLabel": _rect(dz_label),
            # Each point's centre in window pixels.
            "points": [[r[0] + r[2] / 2, r[1] + r[3] / 2] for r in map(_rect, points)],
            "spins": [_rect(s) for s in spins],
            "sliders": [_rect(s) for s in sliders],
            "readouts": _rect(find("sensitivityReadouts")),
            "stickBar": _rect(find("sensitivityStickBar")),
            "window": [win.property("width"), win.property("height")],
            "chartSize": ev("_chart.size"),
        }

    # Round 5 (A30): a right-click on the editor's grid opens the editor's
    # own menu (Add Point Here, Delete Point) with the window's rows after it,
    # and not the window's menu as well.
    if editor is not None:
        from PySide6 import QtTest  # noqa: E402

        model.put(hasSensitivity=True, dirty=True, canUndo=True, canRedo=False)
        settle()
        area = _named(editor, lambda i: i.objectName() == "responseCurveGridArea")
        if area:
            centre = (
                area[0]
                .mapToScene(
                    QtCore.QPointF(area[0].width() * 0.3, area[0].height() * 0.7)
                )
                .toPoint()
            )
            QtTest.QTest.mouseClick(
                win,
                QtCore.Qt.MouseButton.RightButton,
                QtCore.Qt.KeyboardModifier.NoModifier,
                centre,
            )
            settle(300)
        rc_menu = editor.findChild(QtCore.QObject, "responseCurveMenu")
        rows = None
        if rc_menu is not None and rc_menu.property("opened"):
            got = QtQml.QQmlExpression(
                QtQml.QQmlEngine.contextForObject(rc_menu), rc_menu, "describe()"
            ).evaluate()
            got = got[0] if isinstance(got, tuple) else got
            rows = got.toVariant() if hasattr(got, "toVariant") else list(got)
        out["editorMenu"] = {
            "rows": rows,
            "windowMenuOpen": bool(
                win.findChild(QtCore.QObject, "sensitivityMenu").property("opened")
            ),
        }
        if rc_menu is not None:
            QtCore.QMetaObject.invokeMethod(rc_menu, "close")
        settle(200)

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
        for n in ("sensitivityOutputBar", "sensitivityPrecisionSection")
    ]
    _page = _rect(find("sensitivityPage"))
    out["fit"] = {
        "size": [fit_w, fit_h],
        "window": [win.property("width"), win.property("height")],
        "scrollHeight": scroll.property("availableHeight"),
        "contentHeight": scroll.property("contentItem").property("contentHeight"),
        "chart": find("sensitivityGraph").property("width"),
        "wantChart": round(ev("Style.dp(420)")),
        "rightSpace": win.property("width") - max(rights),
        # The chart block's room left and right of it in the page (round
        # 8: Chosen Point, the square, the bars right next to it).
        "blockSpace": [
            _rect(find("sensitivityChartBlock"))[0] - _page[0],
            _page[0] + _page[2] - sum(_rect(find("sensitivityOutputBar"))[0::2]),
        ],
        "blockRightIsBars": abs(
            sum(_rect(find("sensitivityChartBlock"))[0::2])
            - sum(_rect(find("sensitivityOutputBar"))[0::2])
        ),
        "bottomSpace": _rect(find("sensitivitySave"))[1]
        - sum(_rect(find("sensitivityAlsoUseFor"))[1::2]),
    }
    if shots:
        win.grabWindow().save(os.path.join(shots, "r7-fit.png"))
    out["warnings"] = warnings
    _STUB.unlink(missing_ok=True)
    print("RESULT " + json.dumps(out), flush=True)
    smoke_exit(0)

NAMES = [
    "sensitivityControlStyle",
    "sensitivityShapeCenter",
    "sensitivityShapeOneEnd",
    "sensitivityGentleAt",
    "sensitivityGentleNone",
    "sensitivityGentleCenter",
    "sensitivityGentleStart",
    "sensitivityGentleEnd",
    "sensitivity_normalCurvatureLabel",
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
    "sensitivitySaveFrame",
    "sensitivityApplyLabel",
    "sensitivityAlsoAxes",
    "sensitivityNoOtherAxes",
    "sensitivityKeyPrecision",
    "sensitivityStickRow_precision",
    "sensitivityPressPopup",
    "sensitivityChartBlock",
    "sensitivity_precisionCurveEditor",
]
out["missing"] = [n for n in NAMES if find(n) is None]
# Round 7: no "Profile running" line.
out["runningNoteGone"] = find("sensitivityRunningNote") is None


def usable(name: str) -> bool:
    item = find(name)
    return bool(item is not None and item.property("enabled"))


def look(*names: str) -> dict:
    """Each part: [shown, usable]."""
    return {n: [shown(n), usable(n)] for n in names}


# Round 7: at open (Center, Precision mode off, no other axes, no saved
# sensitivity) every part shows; the unused ones are grey.
out["greyAtOpen"] = look(
    "sensitivityGentleAt",
    "sensitivityGentleNone",
    "sensitivityGentleCenter",
    "sensitivityGentleStart",
    "sensitivityGentleEnd",
    "sensitivityPrecisionSwitch",
    "sensitivityPrecisionSection",
    "sensitivityPressButton",
    "sensitivityWorksHeld",
    "sensitivityWorksSwitched",
    "sensitivityCurveChoice",
    "sensitivityEditNormal",
    "sensitivityEditPrecision",
    "sensitivityStickRow_precision",
    "sensitivityStick_precision_3",
    "sensitivityKeyPrecision",
    "sensitivityAlsoUseFor",
    "sensitivityNoOtherAxes",
    "sensitivityRemove",
    "sensitivity_normalCurvatureLabel",
    "sensitivity_normalCurvatureSlider",
    "sensitivity_normalCurvatureBox",
    # Round 8: the editor shows for a Basic curve, grey, on the placeholder.
    "sensitivity_normalCurveEditor",
    "sensitivity_normalStartFrom",
    "sensitivity_normalFineTune",
)
_ph = find("sensitivity_normalCurveEditor").property("item")
out["placeholderAtOpen"] = {
    "loaded": _ph is not None,
    "action": _ph is not None
    and _ph.property("action") is getattr(_placeholder, "qobject", _placeholder),
    "pointBoxesLeft": _ph.property("pointBoxesLeft") if _ph is not None else None,
    "showGrid": _ph.property("showGrid") if _ph is not None else None,
    "enabled": _ph.property("enabled") if _ph is not None else None,
}
out["normalCheckedOff"] = bool(find("sensitivityEditNormal").property("checked"))
out["noOtherAxesText"] = find("sensitivityNoOtherAxes").property("text")


def _layout_now() -> dict:
    """The fitted size and where the chart's parts are."""
    return {
        "fit": [round(ev("_fitWidth")), round(ev("_fitHeight"))],
        "window": [win.property("width"), win.property("height")],
        "top": round(ev("_top.implicitHeight")),
        "chart": _rect(find("sensitivityGraph")),
        "stickBar": _rect(find("sensitivityStickBar")),
        "outputBar": _rect(find("sensitivityOutputBar")),
        "table": _rect(find("sensitivityStickTable")),
        "key": _rect(find("sensitivityGraphKey")),
        "apply": _rect(find("sensitivityAlsoUseFor")),
        "save": _rect(find("sensitivitySave")),
        # Round 8: Start from, the editor (Chosen Point, its curve-type row,
        # Deadzone), Fine-tune, the readouts and every button.
        "startFrom": _rect(find("sensitivity_normalStartFrom")),
        "editor": _rect(find("sensitivity_normalCurveEditor")),
        "fineTune": _rect(find("sensitivity_normalFineTune")),
        "readouts": _rect(find("sensitivityReadouts")),
        "block": _rect(find("sensitivityChartBlock")),
        "cancel": _rect(find("sensitivityCancel")),
        "remove": _rect(find("sensitivityRemove")),
    }


# Round 7: toggles never move anything (Precision mode, Control style,
# Gentle at, Basic / Advanced, the curve edited).
_still = {"start": _layout_now()}
# Advanced loads the curve's own editor (a stand-in like the placeholder's).
_advanced_stub = FakeCurveEditor()
for label, change in (
    ("precisionOn", {"precisionOn": True}),
    ("oneEnd", {"shape": "one-end", "gentle": "start"}),
    ("gentleNone", {"gentle": "none"}),
    ("gentleEnd", {"gentle": "end"}),
    ("advanced", {"normalKind": "advanced", "normalCurveEditor": _advanced_stub}),
    ("basic", {"normalKind": "basic", "normalCurveEditor": None}),
    ("center", {"shape": "center", "gentle": "center"}),
    ("precisionOff", {"precisionOn": False}),
):
    model.put(**change)
    settle(200)
    _still[label] = _layout_now()
    if label == "precisionOn":
        win.setProperty("editing", "precision")
        settle(200)
        _still["editPrecision"] = _layout_now()
        win.setProperty("editing", "normal")
        settle(200)
out["stillLayout"] = _still


def tip(name: str) -> str:
    item = find(name)
    return item.property("tip") if item is not None else None


# Precision mode off: the Precision parts and the Normal/Precision row show,
# grey (round 7); Normal is edited. On: they can be used.
out["precisionOff"] = look("sensitivityPrecisionSection", "sensitivityCurveChoice")
switch = find("sensitivityPrecisionSwitch")
switch.toggle()
QtCore.QMetaObject.invokeMethod(switch, "toggled")
settle()
out["precisionOn"] = look(
    "sensitivityPrecisionSection",
    "sensitivityCurveChoice",
    "sensitivityStickRow_precision",
    "sensitivityKeyPrecision",
)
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
    "stickBar": tip("sensitivityStickBar"),
    "outputBar": tip("sensitivityOutputBar"),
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

# Gentle at: always shown; Center only for Center style, Start / End only for
# One end, None for both (round 7). A click calls setGentle and ends a step;
# None leaves Curvature lit (round 6, 2026-12-06).
_GENTLE = ("None", "Center", "Start", "End")


def gentle_row() -> dict:
    return {
        "shown": shown("sensitivityGentleAt"),
        "usable": [n for n in _GENTLE if usable("sensitivityGentle" + n)],
        "checked": [
            n for n in _GENTLE if find("sensitivityGentle" + n).property("checked")
        ],
    }


out["gentleCenter"] = gentle_row()
model.put(shape="one-end", gentle="start")
settle()
out["gentleOneEnd"] = gentle_row()
# Evenly spaced from the first choice column.
_gl = [_rect(find("sensitivityGentle" + n)) for n in _GENTLE]
# (Each choice's width holds the gap after it: measure from its own text.)
_gw = [find("sensitivityGentle" + n).property("implicitWidth") for n in _GENTLE]
out["gentleGaps"] = [round(_gl[i + 1][0] - (_gl[i][0] + _gw[i]), 1) for i in range(3)]
out["gentleFirstColumn"] = _gl[0][0] - left("sensitivityShapeCenter")
_mark = len(calls)
QtCore.QMetaObject.invokeMethod(find("sensitivityGentleNone"), "clicked")
settle()
out["gentleNoneCalls"] = [c for c in calls[_mark:] if c[0] != "set"]
out["curvatureNone"] = [
    usable(n)
    for n in (
        "sensitivity_normalCurvatureLabel",
        "sensitivity_normalCurvatureSlider",
        "sensitivity_normalCurvatureBox",
        "sensitivity_normalOutputSlider",
    )
]
# Round 6 (2026-12-06): Gentle at None leaves Curvature lit (Basic).
model.put(shape="center", gentle="none")
settle()
out["curvatureNoneCenter"] = [
    usable(n)
    for n in (
        "sensitivity_normalCurvatureLabel",
        "sensitivity_normalCurvatureSlider",
        "sensitivity_normalCurvatureBox",
    )
]
# Typing Curvature 30 with Gentle at None: the box sets it (the model turns
# Gentle at on).
_mark = len(calls)
_box = find("sensitivity_normalCurvatureBox")
_box.setProperty("value", 30)
QtCore.QMetaObject.invokeMethod(_box, "valueModified")
settle()
out["curvatureTyped"] = [c for c in calls[_mark:] if c[0] in ("set", "commitStep")]
model.put(shape="one-end", gentle="start")
settle()
out["curvatureStart"] = [
    usable(n)
    for n in (
        "sensitivity_normalCurvatureLabel",
        "sensitivity_normalCurvatureSlider",
        "sensitivity_normalCurvatureBox",
    )
]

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


def _texts_now() -> list[str]:
    return [
        i.property("text")
        for i in _named(
            win.contentItem(),
            lambda i: isinstance(i.property("text"), str) and i.property("visible"),
        )
    ]


# Save off with its reason (S156: Precision on needs a button).
model.put(
    buttonText="", canSave=False, saveProblem="Press… to set the precision button."
)
settle()
out["noNotReadMessage"] = find("sensitivityNotReadMessage") is None
out["saveEnabledNoButton"] = find("sensitivitySave").property("enabled")
# Round 6, item 2: no amber text; the reason is the greyed Save's tooltip.
out["noAmberProblem"] = find("sensitivitySaveProblem") is None
out["saveTipNoButton"] = tip("sensitivitySaveFrame")
_frame = _rect(find("sensitivitySaveFrame"))
out["saveFrameOnSave"] = _rect(find("sensitivitySave")) == _frame
out["pressLitNoButton"] = bool(find("sensitivityPressButton").property("highlighted"))
model.put(buttonText="Test Stick · Button 5", canSave=True, saveProblem="")
settle()
out["saveEnabledButton"] = find("sensitivitySave").property("enabled")
out["saveTipButton"] = tip("sensitivitySaveFrame")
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
    outputTip="Output 30 %  ·  before Response Curve",
)
settle()
out["alsoShown"] = shown("sensitivityAlsoUseFor")
# Round 6, item 7: the words on one line, the axes on the next.
out["applyText"] = find("sensitivityApplyLabel").property("text")
_apply = _rect(find("sensitivityApplyLabel"))
_axes = _rect(find("sensitivityAlsoAxes"))
out["applyTwoLines"] = _axes[1] >= _apply[1] + _apply[3]
out["applyLeft"] = [_apply[0], _axes[0], _rect(find("sensitivity_normalFineTune"))[0]]
tick = find("sensitivityAlso_parent:axis:2")
out["alsoTick"] = tick is not None
if tick is not None:
    tick.toggle()
    QtCore.QMetaObject.invokeMethod(tick, "toggled")
    settle()
out["alsoCalls"] = [c for c in calls if c[0] == "also"]
# Round 6, item 3: no Output now line; the Output bar's tooltip says it.
out["outputBarTip"] = tip("sensitivityOutputBar")
out["noOutputNowLine"] = [
    t for t in ("Output now",) if any(t in x for x in _texts_now())
] == []
out["barsShown"] = shown("sensitivityBars")
out["barTexts"] = [
    find("sensitivityStickBarText").property("text"),
    find("sensitivityOutputBarText").property("text"),
]
out["previewTipOff"] = tip("sensitivityStickBar")
# The key sits below the Stick at table (round 4, item 11).
_table = _rect(find("sensitivityStickTable"))
_key = _rect(find("sensitivityGraphKey"))
out["keyBelowTable"] = _key[1] >= _table[1] + _table[3]
# Round 6: bars right of the chart, as tall; table and key under the chart
# block, centred on it; Fine-tune under them.
_sq = _rect(find("sensitivityGraph"))
_sb = _rect(find("sensitivityStickBar"))
_ob = _rect(find("sensitivityOutputBar"))
_sbt = _rect(find("sensitivityStickBarTrack"))
# Round 8: centred on the square (not the block or the window).
_block_mid = _sq[0] + _sq[2] / 2
out["round6Layout"] = {
    "barsRight": _sb[0] >= _sq[0] + _sq[2] and _ob[0] >= _sb[0] + _sb[2],
    "barsTop": [_sb[1] - _sq[1], _ob[1] - _sq[1]],
    "trackHeight": _sbt[3] - _sq[3],
    "tableBelowChart": _table[1] >= max(_sq[1] + _sq[3], _sb[1] + _sb[3]),
    "tableCentre": (_table[0] + _table[2] / 2) - _block_mid,
    "keyCentre": (_key[0] + _key[2] / 2) - _block_mid,
    "fineTuneBelow": _rect(find("sensitivity_normalFineTune"))[1] >= _key[1] + _key[3],
}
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

# Running: looked at, not saved; Precision live. The controls are grey and
# Save's tooltip says why (round 7: no note line).
model.put(
    running=True,
    precisionLive="on",
    canSave=False,
    saveProblem="Profile running: stop it to edit",
)
settle()
out["runningGrey"] = {
    n: usable(n)
    for n in (
        "sensitivityShapeCenter",
        "sensitivityGentleNone",
        "sensitivityPrecisionSwitch",
        "sensitivityPressButton",
        "sensitivityKindBasic",
        "sensitivity_normalPick_Linear",
        "sensitivity_normalCurvatureSlider",
        "sensitivity_normalOutputBox",
        "sensitivityAlso_parent:axis:2",
        "sensitivityEditPrecision",
    )
}
out["saveTipRunning"] = tip("sensitivitySaveFrame")
out["saveEnabledRunning"] = find("sensitivitySave").property("enabled")
out["removeEnabledRunning"] = find("sensitivityRemove").property("enabled")
out["outputBarColorRunning"] = QtGui.QColor(
    find("sensitivityOutputBarFill").property("color")
).name()
out["precisionColor"] = QtGui.QColor(ev("Style.series[3]")).name()
out["previewTipRunning"] = tip("sensitivityStickBar")
model.put(running=False, precisionLive="", canSave=True, saveProblem="")
settle()

# Run off: the preview; the Output bar's tooltip is the model's outputTip,
# the preview note when there is none.
model.put(
    precisionLive="on",
    previewing=True,
    outputTip="Output 30 %  ·  Precision on  ·  before Response Curve",
)
settle()
out["previewTipPreviewing"] = tip("sensitivityStickBar")
out["outputTipPrecision"] = tip("sensitivityOutputBar")
model.put(precisionLive="", previewing=False, outputTip="")
settle()
out["outputTipNone"] = tip("sensitivityOutputBar")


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
loaded = find("sensitivity_normalCurveEditor").property("item")
# The editor gets the window's menu rows (A30); its finished edit ends a step.
if loaded is not None:
    extra = loaded.property("extraActions")
    extra = extra.toVariant() if hasattr(extra, "toVariant") else extra
    out["editorExtra"] = [
        a if isinstance(a, str) else [a.get("text"), a.get("hint"), a.get("enabled")]
        for a in (extra or [])
    ]
    before = len([c for c in calls if c[0] == "commitStep"])
    QtCore.QMetaObject.invokeMethod(loaded, "editFinished")
    settle()
    out["editorCommits"] = len([c for c in calls if c[0] == "commitStep"]) - before
out["advanced"] = {
    # Round 8: both show; Start from / Fine-tune grey, the editor usable.
    "basicShown": shown("sensitivity_normalBasic"),
    "basicUsable": usable("sensitivity_normalBasic"),
    "advancedShown": shown("sensitivity_normalAdvanced"),
    "editorUsable": usable("sensitivity_normalCurveEditor"),
    # Round 6 (2026-12-06): Curvature is greyed only in Advanced.
    "curvatureUsable": [
        usable(n)
        for n in (
            "sensitivity_normalCurvatureLabel",
            "sensitivity_normalCurvatureSlider",
            "sensitivity_normalCurvatureBox",
        )
    ],
    "pointBoxesLeft": loaded.property("pointBoxesLeft") if loaded is not None else None,
    "showGrid": loaded.property("showGrid") if loaded is not None else None,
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


# Advanced → Basic → Advanced → Basic: never a question, each click one
# setKind (round 5, item 2: both sides are kept, Save writes the selected).
asked = []
for kind in ("basic", "advanced", "basic"):
    name = "sensitivityKindBasic" if kind == "basic" else "sensitivityKindAdvanced"
    QtCore.QMetaObject.invokeMethod(find(name), "clicked")
    settle()
    asked.append(confirm() is not None)
out["toBasic"] = {
    "asked": asked,
    "calls": [c for c in calls if c[0] == "setKind"],
    "kind": model.v["normalKind"],
}
model.put(normalCurveEditor=None)
settle()
# Basic again: the placeholder is back in the editor, grey.
_back = find("sensitivity_normalCurveEditor").property("item")
_placeholder_object = getattr(_placeholder, "qobject", _placeholder)
out["editorGone"] = (
    _back is not None and _back.property("action") is _placeholder_object
)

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
    "sensitivityApplyLabel",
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
out["paneProblemTip"] = tip("sensitivitySaveFrame")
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

# +-------------------------------------------------------------------------
# | Round 5: Undo / Redo and the right-click menu (A29)

from PySide6 import QtTest  # noqa: E402

model.put(
    precisionOn=True,
    normalKind="basic",
    precisionKind="basic",
    running=False,
    dirty=False,
    hasSensitivity=True,
    canUndo=True,
    canRedo=False,
)
win.setProperty("editing", "normal")
win.requestActivate()
win.contentItem().forceActiveFocus()
settle()


def since(mark: int) -> list:
    return [c for c in calls[mark:] if c[0] != "set"]


def key(code, mods=QtCore.Qt.KeyboardModifier.ControlModifier) -> None:
    QtTest.QTest.keyClick(win, code, mods)
    settle(100)


undo_keys: dict = {}
mark = len(calls)
key(QtCore.Qt.Key.Key_Z)
undo_keys["ctrlZ"] = since(mark)
mark = len(calls)
key(QtCore.Qt.Key.Key_Y)
undo_keys["ctrlYOff"] = since(mark)
model.put(canRedo=True)
settle()
mark = len(calls)
key(QtCore.Qt.Key.Key_Y)
undo_keys["ctrlY"] = since(mark)
mark = len(calls)
key(
    QtCore.Qt.Key.Key_Z,
    QtCore.Qt.KeyboardModifier.ControlModifier
    | QtCore.Qt.KeyboardModifier.ShiftModifier,
)
undo_keys["ctrlShiftZ"] = since(mark)
model.put(running=True)
settle()
mark = len(calls)
key(QtCore.Qt.Key.Key_Z)
undo_keys["running"] = since(mark)
model.put(running=False, canRedo=False)
settle()
out["undoKeys"] = undo_keys

menu = win.findChild(QtCore.QObject, "sensitivityMenu")


def right_click(item_name: str, fx: float = 0.5, fy: float = 0.5) -> list:
    """Right-click item_name at a fraction of its size; the menu's rows."""
    item = find(item_name)
    pos = item.mapToScene(
        QtCore.QPointF(item.property("width") * fx, item.property("height") * fy)
    ).toPoint()
    QtTest.QTest.mouseClick(
        win,
        QtCore.Qt.MouseButton.RightButton,
        QtCore.Qt.KeyboardModifier.NoModifier,
        pos,
    )
    settle(200)
    if not menu.property("opened"):
        return []
    rows = QtQml.QQmlExpression(context, win, "_menu.describe()").evaluate()
    rows = rows[0] if isinstance(rows, tuple) else rows
    return rows.toVariant() if hasattr(rows, "toVariant") else list(rows)


def row_enabled(name: str) -> bool:
    return bool(win.findChild(QtCore.QObject, name).property("enabled"))


def close_menu() -> None:
    QtQml.QQmlExpression(context, win, "_menu.close()").evaluate()
    settle(150)


# Tall enough to show every row without scrolling (Sensitivity… again
# fitted it to the small off-screen screen), so each click lands on its part.
win.resize(1100, 1300)
settle(300)
menu_out: dict = {}
menu_out["onChart"] = right_click("sensitivityGraph", 0.6, 0.4)
menu_out["enabledOnChart"] = {
    n: row_enabled("sensitivityMenu" + n)
    for n in ("Undo", "Redo", "Copy", "Reset", "Revert")
}
close_menu()
menu_out["onLabel"] = right_click("sensitivityRule")
close_menu()
menu_out["onReadouts"] = right_click("sensitivityStickTable")
close_menu()
# A text box keeps its own menu (Cut, Copy, Paste …), not the window's.
# (Text selected, so its menu has rows to show: Copy.)
_box_text = find("sensitivity_normalCurvatureBox").property("contentItem")
QtCore.QMetaObject.invokeMethod(_box_text, "selectAll")
settle()
menu_out["onTextBox"] = right_click("sensitivity_normalCurvatureBox", 0.5)
# The open popups: the text box's own menu only.
menu_out["textBoxPopups"] = len(
    [c for c in ev("Overlay.overlay").childItems() if c.property("visible")]
)
QtTest.QTest.keyClick(win, QtCore.Qt.Key.Key_Escape)
settle(150)
for m in win.findChildren(QtCore.QObject):
    if "TextEditMenu" in m.metaObject().className() and m.property("opened"):
        QtCore.QMetaObject.invokeMethod(m, "close")
settle(150)
win.contentItem().forceActiveFocus()
# Editing Precision: the copy goes the other way.
win.setProperty("editing", "precision")
settle()
menu_out["editingPrecision"] = right_click("sensitivityGraph", 0.6, 0.4)
close_menu()
# Precision mode off: no copy row.
model.put(precisionOn=False)
settle()
menu_out["precisionOff"] = right_click("sensitivityGraph", 0.6, 0.4)
close_menu()
# No changes: Revert to Saved is grey.
model.put(dirty=False)
settle()
right_click("sensitivityGraph", 0.6, 0.4)
menu_out["revertCleanEnabled"] = row_enabled("sensitivityMenuRevert")
close_menu()
out["menu"] = menu_out

# Each row calls the model, for the curve being edited.
model.put(precisionOn=True, dirty=True, canUndo=True, canRedo=True)
win.setProperty("editing", "precision")
settle()
mark = len(calls)
for name in ("Undo", "Redo", "Copy", "Reset", "ResetDefault", "Revert"):
    right_click("sensitivityGraph", 0.6, 0.4)
    QtCore.QMetaObject.invokeMethod(
        win.findChild(QtCore.QObject, "sensitivityMenu" + name), "triggered"
    )
    settle(150)
    close_menu()
out["menuCalls"] = since(mark)
# Running: every row is grey.
model.put(running=True)
settle()
right_click("sensitivityGraph", 0.6, 0.4)
out["menuRunningEnabled"] = [
    n
    for n in ("Undo", "Redo", "Copy", "Reset", "ResetDefault", "Revert")
    if row_enabled("sensitivityMenu" + n)
]
close_menu()
model.put(running=False, dirty=False, canUndo=False, canRedo=False)
win.setProperty("editing", "normal")
settle()


# Each change ends one Undo step: a slider drag is one, however many moves.
def commits() -> int:
    return len([c for c in calls if c[0] == "commitStep"])


steps: dict = {}
# Round 7: every row always shows, so the content is taller than this run's
# window: the window's own fitted height puts the slider in view.
win.resize(
    win.property("width"), max(win.property("height"), math.ceil(ev("_fitHeight")))
)
settle(300)
slider = find("sensitivity_normalCurvatureSlider")
handle = slider.property("handle")
steps["sliderInView"] = sum(_rect(slider)[1::2]) <= sum(
    _rect(find("sensitivityScroll"))[1::2]
)
start = handle.mapToScene(
    QtCore.QPointF(handle.property("width") / 2, handle.property("height") / 2)
).toPoint()
before = commits()
sets_before = len([c for c in calls if c[:2] == ["set", "normalCurvature"]])
QtTest.QTest.mousePress(
    win, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier.NoModifier, start
)
settle(50)
for dx in range(10, 90, 10):
    QtTest.QTest.mouseMove(win, start + QtCore.QPoint(dx, 0))
    settle(30)
steps["dragMidway"] = commits() - before
QtTest.QTest.mouseRelease(
    win,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier.NoModifier,
    start + QtCore.QPoint(80, 0),
)
settle(100)
steps["drag"] = commits() - before
steps["dragSets"] = (
    len([c for c in calls if c[:2] == ["set", "normalCurvature"]]) - sets_before
)


def one_step(name: str, signal: str = "clicked") -> int:
    before = commits()
    item = find(name)
    if signal == "toggled":
        item.toggle()
    QtCore.QMetaObject.invokeMethod(item, signal)
    settle()
    return commits() - before


steps["shape"] = one_step("sensitivityShapeOneEnd")
steps["quickPick"] = one_step("sensitivity_normalPick_Gentle")
steps["works"] = one_step("sensitivityWorksSwitched")
steps["precisionSwitch"] = one_step("sensitivityPrecisionSwitch", "toggled")
steps["alsoAxis"] = one_step("sensitivityAlso_parent:axis:2", "toggled")
box = find("sensitivity_normalOutputBox")
before = commits()
box.setProperty("value", 80)
QtCore.QMetaObject.invokeMethod(box, "valueModified")
settle()
steps["box"] = commits() - before
before = commits()
model.finish_capture(True)
settle()
steps["captureDone"] = commits() - before
before = commits()
model.finish_capture(False)
settle()
steps["captureCancelled"] = commits() - before
# Only the window's curve choice: no model change, no step.
steps["editingChoice"] = one_step("sensitivityEditPrecision")
model.put(shape="center")
win.setProperty("editing", "normal")
settle()
out["steps"] = steps

# Save goes through closeActionPanes (no main window here: it runs at once).
QtCore.QMetaObject.invokeMethod(find("sensitivitySave"), "clicked")
settle()
out["saved"] = ["save"] in calls
out["warnings"] = warnings
_STUB.unlink(missing_ok=True)
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
