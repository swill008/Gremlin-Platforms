# -*- coding: utf-8; -*-
# ruff: noqa: ANN001, ANN201, ANN202, N802
# SPDX-License-Identifier: GPL-3.0-only

"""Opens the REAL Response Curve editor (ResponseCurveAction.qml) off-screen
on a detached ResponseCurveModel, sets the owner options (live value, in use,
curve colour, extra curves, Unchanged line, fixed size), reads what is drawn
and prints "RESULT <json>" for test_response_curve_editor_ui.py. A last
argument ending .png saves a picture of the editor with its live dot."""

from __future__ import annotations

import importlib.util
import json
import os
import sys
import time
from pathlib import Path

from smoke_exit import smoke_exit

ROOT = Path(__file__).resolve().parents[2]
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

import rust_response_curve  # noqa: E402  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402

import gremlin.ui.model_factory  # noqa: E402, F401  (the singleton)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)
from action_plugins.response_curve import ResponseCurveData  # noqa: E402
from action_plugins.response_curve.model import ResponseCurveModel  # noqa: E402
from gremlin import rust_ui  # noqa: E402
from gremlin.types import InputType  # noqa: E402

warnings: list[str] = []


def _handler(mode, context, message) -> None:
    if (
        mode != QtCore.QtMsgType.QtDebugMsg
        and "qml" in (context.file or "").lower() + message.lower()
    ):
        warnings.append(message)


QtCore.qInstallMessageHandler(_handler)


class FakeBackend(QtCore.QObject):
    changed = QtCore.Signal()
    uiScale = QtCore.Property(int, fget=lambda self: 100, notify=changed)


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
QtCore.QDir.addSearchPath("core_plugins", str(ROOT / "action_plugins"))
# The editor's QML types (ResponseCurveModel, Deadzone) are the Rust module's.
rust_ui.load()


def settle(ms: int = 150) -> None:
    end = time.monotonic() + ms / 1000
    while time.monotonic() < end:
        app.processEvents(QtCore.QEventLoop.ProcessEventsFlag.AllEvents, 20)


holder = QtCore.QObject()
model = ResponseCurveModel.detached(ResponseCurveData(InputType.JoystickAxis), holder)
has_live = hasattr(model, "setLive")


def put(name: str, value) -> None:
    """The owner's setter slot (set<Name>, setLive for the value), else the
    property itself."""
    slot = "setLive" if name == "liveValue" else "set" + name[0].upper() + name[1:]
    if hasattr(model, slot):
        getattr(model, slot)(value)
    else:
        model.setProperty(name, value)
    settle(150)


window = QtQuick.QQuickWindow()
window.setColor(QtGui.QColor("black"))
window.resize(700, 760)
component = QtQml.QQmlComponent(
    engine,
    QtCore.QUrl.fromLocalFile(
        str(ROOT / "action_plugins" / "response_curve" / "ResponseCurveAction.qml")
    ),
)
editor = component.createWithInitialProperties({"action": model.qobject})
if editor is None:
    print(
        "RESULT " + json.dumps({"errors": [e.toString() for e in component.errors()]}),
        flush=True,
    )
    smoke_exit(1)
editor.setParentItem(window.contentItem())
editor.setProperty("x", 10)
editor.setProperty("y", 10)
editor.setProperty("width", 660)
window.show()
settle(400)
context = QtQml.QQmlEngine.contextForObject(editor)


def _named(root, test) -> list:
    found = []

    def walk(item):
        if test(item):
            found.append(item)
        for child in item.childItems():
            walk(child)

    walk(root)
    return found


def one(name: str):
    items = _named(editor, lambda i: i.objectName() == name)
    return items[0] if items else None


def rect(item) -> list[float]:
    p = item.mapToScene(QtCore.QPointF(0, 0))
    return [p.x(), p.y(), item.width(), item.height()]


def dot() -> dict:
    item = one("responseCurveLiveDot")
    grid = one("responseCurveGrid")
    r, g = rect(item), rect(grid)
    colour = item.property("color")
    return {
        "visible": bool(item.isVisible()),
        # The centre as a [-1, 1] point on the grid.
        "at": [
            (r[0] + r[2] / 2 - g[0]) / g[2] * 2 - 1,
            1 - (r[1] + r[3] / 2 - g[1]) / g[3] * 2,
        ],
        "fillAlpha": colour.alphaF(),
        "border": QtQml.QQmlExpression(
            context, item, "String(border.color)"
        ).evaluate()[0],
    }


def line_colour() -> str:
    line = one("responseCurveLine")
    paths = [o for o in line.children() if "ShapePath" in o.metaObject().className()]
    return paths[0].property("strokeColor").name() if paths else ""


out: dict = {"hasLive": has_live}


def boxes_of(root) -> dict:
    """Where the X / Y boxes, the heading and the grid are (scene pixels)."""

    def first(name):
        items = _named(root, lambda i: i.objectName() == name)
        return items[0] if items else None

    head = first("responseCurveChosenPoint")
    xbox, ybox = first("responseCurveXBox"), first("responseCurveYBox")
    xdash = first("responseCurveXDash")
    gr = root.property("gridRect")
    origin = root.mapToScene(QtCore.QPointF(0, 0))
    return {
        "grid": rect(first("responseCurveGrid")),
        "gridShown": bool(first("responseCurveGrid").isVisible()),
        "gridRect": [gr.x() + origin.x(), gr.y() + origin.y(), gr.width(), gr.height()],
        "leftRoom": root.property("pointBoxesWidth"),
        "x": rect(xbox),
        "y": rect(ybox),
        "xShown": bool(xbox.isVisible()),
        "dashShown": bool(xdash.isVisible()),
        "dashText": xdash.property("displayText"),
        "heading": [rect(head), bool(head.isVisible())] if head else None,
        "combo": rect(
            _named(root, lambda i: "ComboBox" in i.metaObject().className())[0]
        ),
        "deadzone": rect(first("responseCurveDeadzoneLabel")),
    }


out["defaultLayout"] = boxes_of(editor)
out["start"] = {
    "dot": dot(),
    "unchanged": bool(one("responseCurveUnchanged").isVisible()),
    "extra": len(_named(editor, lambda i: i.objectName() == "responseCurveExtraCurve")),
    "line": line_colour(),
    "visSize": one("responseCurveVis").property("size"),
}

put("liveValue", 0.5)
out["live"] = dot()
out["liveOutput"] = model.property("liveOutput")
put("liveInUse", False)
out["notInUse"] = dot()
put("liveInUse", True)
put("curveColor", "#3e65ff")
out["curveColour"] = line_colour()
put(
    "extraCurves",
    [{"points": [[-1.0, -1.0], [0.0, -0.5], [1.0, 1.0]], "color": "#ff7f0e"}],
)
extra = _named(editor, lambda i: i.objectName() == "responseCurveExtraCurve")
out["extra"] = [{"opacity": e.property("opacity"), "rect": rect(e)} for e in extra]
put("showUnchanged", True)
out["unchanged"] = bool(one("responseCurveUnchanged").isVisible())
out["grid"] = rect(one("responseCurveGrid"))

# Deadzone: two rows, a label left of each slider.
lower = one("responseCurveLowerHalfLabel")
upper = one("responseCurveUpperHalfLabel")
sliders = _named(editor, lambda i: "NumericalRangeSlider" in i.metaObject().className())
out["deadzone"] = {
    "label": rect(one("responseCurveDeadzoneLabel")),
    "lower": [rect(lower), lower.property("text")],
    "upper": [rect(upper), upper.property("text")],
    "sliders": [rect(s) for s in sliders],
    # The RangeSlider inside each (its bar between the two boxes).
    "bars": [
        rect(
            _named(
                s,
                lambda i: (
                    "RangeSlider" in i.metaObject().className()
                    and "Numerical" not in i.metaObject().className()
                ),
            )[0]
        )
        for s in sliders
    ],
}
texts = [
    i.property("text")
    for i in _named(editor, lambda i: isinstance(i.property("text"), str))
]
out["texts"] = texts
# Editing the lower slider's outer end still writes the deadzone.
QtQml.QQmlExpression(context, sliders[0], "firstEdited(-0.8)").evaluate()
settle(100)
out["deadzoneLow"] = model.deadzone.low

if sys.argv[-1].endswith(".png"):
    put("liveValue", 0.45)
    put("showUnchanged", False)
    put("extraCurves", [])
    put("curveColor", "")
    # Dark mode, as the program shows it by default.
    QtQml.QQmlExpression(context, editor, "Style.isDarkMode = true").evaluate()
    settle(300)
    window.grabWindow().save(sys.argv[-1])
    QtQml.QQmlExpression(context, editor, "Style.isDarkMode = false").evaluate()

# A fixed size wins over the width-based size.
editor.setProperty("fixedSize", 300)
settle(200)
out["fixed"] = {
    "visSize": one("responseCurveVis").property("size"),
    "widgetSize": rust_response_curve.widget_size(model),
    "grid": rect(one("responseCurveGrid")),
}
put("liveValue", float("nan"))
out["cleared"] = dot()["visible"]

# Right-click menu and editFinished (05 Round 5 W).
from PySide6 import QtTest  # noqa: E402

finished: list[int] = []
editor.editFinished.connect(lambda: finished.append(1))


def ev(expr: str):
    return QtQml.QQmlExpression(context, editor, expr).evaluate()[0]


def points() -> list[list[float]]:
    return [[p.center.x(), p.center.y()] for p in model.controlPoints]


def grid_pos(x: float, y: float) -> QtCore.QPoint:
    """A [-1, 1] grid point to window pixels."""
    g = rect(one("responseCurveGrid"))
    return QtCore.QPoint(
        round(g[0] + (x + 1) / 2 * g[2]), round(g[1] + (1 - y) / 2 * g[3])
    )


def click(pos: QtCore.QPoint, button=QtCore.Qt.MouseButton.LeftButton) -> None:
    QtTest.QTest.mouseClick(window, button, QtCore.Qt.KeyboardModifier(0), pos)
    settle(150)


menu: dict = {}
model.selectedPoint = 0
settle(50)
click(grid_pos(-0.5, 0.25), QtCore.Qt.MouseButton.RightButton)
menu["opened"] = bool(ev("_menu.opened"))
menu["rows"] = ev("_menu.describe().join('|')").split("|")
menu["deleteEnabled"] = bool(ev("_menu.itemAt(1).enabled"))
menu["at"] = [ev("_menuAt.x"), ev("_menuAt.y")]
before = len(points())
ev("_menu.itemAt(0).triggered()")
settle(100)
ev("_menu.close()")
settle(100)
menu["added"] = len(points()) - before
menu["addedAt"] = [p for p in points() if abs(p[0] + 0.5) < 0.02]
menu["finishedAfterAdd"] = len(finished)

# The added point chosen: Delete Point is on and removes it.
idx = next(i for i, p in enumerate(points()) if abs(p[0] + 0.5) < 0.02)
model.selectedPoint = idx
settle(50)
click(grid_pos(0.5, -0.5), QtCore.Qt.MouseButton.RightButton)
menu["deleteEnabledChosen"] = bool(ev("_menu.itemAt(1).enabled"))
ev("_menu.itemAt(1).triggered()")
settle(100)
ev("_menu.close()")
settle(100)
menu["afterDelete"] = len(points()) - before
menu["finishedAfterDelete"] = len(finished)
# The Delete key on an end point does nothing and sends nothing.
model.selectedPoint = 0
settle(50)
ev("deletePoint()")
menu["endPointKept"] = len(points()) - before
menu["finishedAfterEndDelete"] = len(finished)

# A host's rows, after a separator; "-" a separator; disabled greyed;
# shown false left out; run called.
ran: list[str] = []


class Host(QtCore.QObject):
    @QtCore.Slot(str)
    def ran(self, name: str) -> None:
        ran.append(name)


host = Host()
engine.rootContext().setContextProperty("testHost", host)
_ran = "run: function() { testHost.ran('%s') }"
ev(
    "extraActions = ["
    "{text: 'Undo', hint: 'Ctrl+Z', enabled: true, " + _ran % "undo" + "},"
    "{text: 'Redo', hint: 'Ctrl+Y', enabled: false, " + _ran % "redo" + "},"
    "'-',"
    "{text: 'Hidden', shown: false, run: function() {}},"
    "{text: 'Reset to Linear', enabled: function() { return true }, "
    + _ran
    % "reset"
    + "}"
    "]"
)
click(grid_pos(0.0, 0.5), QtCore.Qt.MouseButton.RightButton)
menu["hostRows"] = ev("_menu.describe().join('|')").split("|")
menu["hostCount"] = ev("_menu.count")
menu["redoEnabled"] = bool(ev("_menu.itemAt(5).enabled"))
ev("_menu.itemAt(4).triggered()")
ev("_menu.itemAt(7).triggered()")
settle(100)
ev("_menu.close()")
settle(100)
menu["ran"] = list(ran)
# Opening again rebuilds the rows (no duplicates).
click(grid_pos(0.0, 0.5), QtCore.Qt.MouseButton.RightButton)
menu["hostCountAgain"] = ev("_menu.count")
ev("_menu.close()")
settle(100)
ev("extraActions = []")
out["menu"] = menu

# editFinished: one per drag (at release), none for a plain click on a point,
# one per discrete change.
steps: dict = {}
model.addControlPoint(0.2, 0.2)
settle(100)
# The new point has its dot at once (counted before anything reads
# model.controlPoints, which would refresh it).
steps["dotsAfterAdd"] = [
    len(_named(editor, lambda i: "PointControl" in i.metaObject().className())),
    len(model.action_data.curve.control_points()),
]
mid = next(i for i, p in enumerate(points()) if 0 < i < len(points()) - 1)
start_pt = points()[mid]
pos = grid_pos(*start_pt)
n0 = len(finished)
click(pos)
steps["plainClick"] = len(finished) - n0
n0 = len(finished)
QtTest.QTest.mousePress(
    window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), pos
)
settle(50)
for k in range(1, 6):
    QtTest.QTest.mouseMove(window, pos + QtCore.QPoint(0, -6 * k))
    settle(30)
steps["duringDrag"] = len(finished) - n0
QtTest.QTest.mouseRelease(
    window,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier(0),
    pos + QtCore.QPoint(0, -30),
)
settle(150)
steps["drag"] = len(finished) - n0
steps["moved"] = points()[mid][1] > start_pt[1]
n0 = len(finished)
# The real controls: Invert, Symmetric, curve type.
buttons = _named(editor, lambda i: i.property("text") == "Invert Curve")
QtQml.QQmlExpression(context, buttons[0], "clicked()").evaluate()
settle(50)
steps["invert"] = len(finished) - n0
n0 = len(finished)
sym = _named(editor, lambda i: i.property("text") == "Symmetric")
QtQml.QQmlExpression(context, sym[0], "checked = !checked; clicked()").evaluate()
settle(50)
steps["symmetric"] = len(finished) - n0
n0 = len(finished)
combos = _named(editor, lambda i: "ComboBox" in i.metaObject().className())
QtQml.QQmlExpression(context, combos[0], "currentIndex = 1; activated(1)").evaluate()
settle(50)
steps["type"] = len(finished) - n0
steps["typeNow"] = model.curveType
# A typed deadzone value: one step after a short pause.
n0 = len(finished)
lower_slider = _named(
    editor, lambda i: "NumericalRangeSlider" in i.metaObject().className()
)[0]
for v in (-0.9, -0.85, -0.82):
    QtQml.QQmlExpression(context, lower_slider, f"firstEdited({v})").evaluate()
    settle(30)
steps["typedAtOnce"] = len(finished) - n0
settle(600)
steps["typed"] = len(finished) - n0
# A deadzone slider dragged: one step, at the release.
bar = _named(
    lower_slider,
    lambda i: (
        "RangeSlider" in i.metaObject().className()
        and "Numerical" not in i.metaObject().className()
    ),
)[0]
handle = QtQml.QQmlExpression(context, bar, "first.handle").evaluate()[0]
h = rect(handle)
hpos = QtCore.QPoint(round(h[0] + h[2] / 2), round(h[1] + h[3] / 2))
low_before = model.deadzone.low
n0 = len(finished)
QtTest.QTest.mousePress(
    window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), hpos
)
settle(50)
for k in range(1, 6):
    QtTest.QTest.mouseMove(window, hpos + QtCore.QPoint(5 * k, 0))
    settle(120)
steps["sliderDuring"] = len(finished) - n0
QtTest.QTest.mouseRelease(
    window,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier(0),
    hpos + QtCore.QPoint(25, 0),
)
settle(100)
steps["slider"] = len(finished) - n0
steps["sliderMoved"] = model.deadzone.low > low_before
settle(600)
steps["sliderLater"] = len(finished) - n0
# The owner changing the model sends nothing.
n0 = len(finished)
model.invertCurve()
model.addControlPoint(0.3, 0.3)
settle(600)
steps["owner"] = len(finished) - n0
out["steps"] = steps

# No invisible layer over the editor watching presses (it left the
# Sensitivity window's mouse stuck): no PointHandler, no z >= 100 item.
out["layer"] = {
    "pointHandlers": len(
        [
            o
            for o in editor.findChildren(QtCore.QObject)
            if "PointHandler" in o.metaObject().className()
        ]
    ),
    "highZ": len(_named(editor, lambda i: i.z() >= 100)),
}

# Curve type change to Cubic Bezier Spline in the real editor, then a drag
# on a point and Chosen Point on an end point (curve contract issues 3-4).
editor.setProperty("visible", False)
from gremlin import spline as _spline  # noqa: E402

bz_data = ResponseCurveData(InputType.JoystickAxis)
bz_data.curve = _spline.PiecewiseLinear([(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)])
bz_model = ResponseCurveModel.detached(bz_data, holder)
bz = component.createWithInitialProperties({"action": bz_model.qobject})
bz.setParentItem(window.contentItem())
bz.setProperty("x", 10)
bz.setProperty("y", 10)
bz.setProperty("width", 660)
settle(300)
bz_ctx = QtQml.QQmlEngine.contextForObject(bz)
bz_finished: list[int] = []
bz.editFinished.connect(lambda: bz_finished.append(1))


def _kinds(root) -> dict:
    names = [i.metaObject().className() for i in _named(root, lambda i: True)]
    return {
        "handle": sum("HandleControl" in n for n in names),
        "point": sum("PointControl" in n for n in names),
    }


bezier: dict = {"before": _kinds(bz)}
bz_combo = _named(bz, lambda i: "ComboBox" in i.metaObject().className())[0]
QtQml.QQmlExpression(bz_ctx, bz_combo, "currentIndex = 2; activated(2)").evaluate()
settle(200)
bezier["type"] = bz_model.curveType
bezier["after"] = _kinds(bz)
# Drag the middle point up by 40 px.
g = rect(_named(bz, lambda i: i.objectName() == "responseCurveGrid")[0])
mid_pos = QtCore.QPoint(round(g[0] + g[2] / 2), round(g[1] + g[3] / 2))
y0 = bz_data.curve(0.0)
bezier["typeFinished"] = len(bz_finished)
del bz_finished[:]
QtTest.QTest.mousePress(
    window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), mid_pos
)
settle(50)
for k in range(1, 9):
    QtTest.QTest.mouseMove(window, mid_pos + QtCore.QPoint(0, -5 * k))
    settle(30)
QtTest.QTest.mouseRelease(
    window,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier(0),
    mid_pos + QtCore.QPoint(0, -40),
)
settle(150)
bezier["dragRise"] = bz_data.curve(0.0) - y0
bezier["dragFinished"] = len(bz_finished)
# A plain click on the point, then a drag of its right handle: one step,
# at the release.
settle(600)
del bz_finished[:]
QtTest.QTest.mouseClick(
    window,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier(0),
    mid_pos + QtCore.QPoint(0, -40),
)
settle(600)
bezier["plainClick"] = len(bz_finished)
_moved_to = mid_pos + QtCore.QPoint(0, -40)


def _off(item) -> float:
    c = rect(item)
    return abs(c[0] + c[2] / 2 - _moved_to.x()) + abs(c[1] + c[3] / 2 - _moved_to.y())


mid_ctl = min(
    _named(bz, lambda i: "HandleControl" in i.metaObject().className()), key=_off
)
rh = QtQml.QQmlProperty.read(mid_ctl, "rightHandle")
r = rect(rh)
hp = QtCore.QPoint(round(r[0] + r[2] / 2), round(r[1] + r[3] / 2))
before = [bz_data.curve(i / 10) for i in range(-10, 11)]
QtTest.QTest.mousePress(
    window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), hp
)
settle(50)
for k in range(1, 6):
    QtTest.QTest.mouseMove(window, hp + QtCore.QPoint(0, -5 * k))
    settle(30)
bezier["handleDuring"] = len(bz_finished)
QtTest.QTest.mouseRelease(
    window,
    QtCore.Qt.MouseButton.LeftButton,
    QtCore.Qt.KeyboardModifier(0),
    hp + QtCore.QPoint(0, -25),
)
settle(150)
bezier["handleDrag"] = len(bz_finished)
bezier["handleMoved"] = [bz_data.curve(i / 10) for i in range(-10, 11)] != before
settle(600)
bezier["handleLater"] = len(bz_finished)


def _drawn_and_model() -> dict:
    """Each dot and handle as drawn and as the curve has it, [-1, 1]. The
    curve is read from the data, not model.controlPoints: reading that
    property refreshes the points, which would hide a stale drawing."""
    gr = rect(_named(bz, lambda i: i.objectName() == "responseCurveGrid")[0])

    def at(item) -> list[float]:
        c = rect(item)
        return [
            round((c[0] + c[2] / 2 - gr[0]) / gr[2] * 2 - 1, 2),
            round(1 - (c[1] + c[3] / 2 - gr[1]) / gr[3] * 2, 2),
        ]

    drawn, wanted = [], []
    ctls = sorted(
        _named(bz, lambda i: "HandleControl" in i.metaObject().className()),
        key=lambda i: i.x(),
    )
    for ctl, p in zip(ctls, bz_data.curve.control_points()):
        drawn.append(at(ctl))
        wanted.append([round(p.center.x, 2), round(p.center.y, 2)])
        for side, value in (
            ("leftHandle", p.handle_left),
            ("rightHandle", p.handle_right),
        ):
            if value is not None:
                drawn.append(at(QtQml.QQmlProperty.read(ctl, side)))
                wanted.append([round(value.x, 2), round(value.y, 2)])
    return {"drawn": drawn, "model": wanted}


def _drag_right_handle(dy: int) -> bool:
    """Drags the middle point's right handle; whether the curve changed."""
    ctl = sorted(
        _named(bz, lambda i: "HandleControl" in i.metaObject().className()),
        key=lambda i: i.x(),
    )[1]
    hr = rect(QtQml.QQmlProperty.read(ctl, "rightHandle"))
    at = QtCore.QPoint(round(hr[0] + hr[2] / 2), round(hr[1] + hr[3] / 2))
    was = [bz_data.curve(i / 10) for i in range(-10, 11)]
    QtTest.QTest.mousePress(
        window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), at
    )
    settle(50)
    for k in range(1, 6):
        QtTest.QTest.mouseMove(window, at + QtCore.QPoint(0, dy * k // 5))
        settle(30)
    QtTest.QTest.mouseRelease(
        window,
        QtCore.Qt.MouseButton.LeftButton,
        QtCore.Qt.KeyboardModifier(0),
        at + QtCore.QPoint(0, dy),
    )
    settle(150)
    return [bz_data.curve(i / 10) for i in range(-10, 11)] != was


# The same handle dragged again moves the curve again; after each release,
# and after a model change (Invert) that follows a drag, every dot and
# handle is drawn where the model has it.
bezier["secondDragMoved"] = _drag_right_handle(-20)
bezier["afterDrags"] = _drawn_and_model()
bz_model.invertCurve()
settle(150)
bezier["afterInvert"] = _drawn_and_model()
bezier["dragAfterInvertMoved"] = _drag_right_handle(20)
bezier["afterInvertDrag"] = _drawn_and_model()
# Chosen Point: point 0 chosen, the X box typed (as updateSelectedPoint).
bz_model.selectedPoint = 0
settle(50)
try:
    bz_model.updateSelectedPoint(0.1, 0.2)
    bezier["chosenError"] = ""
except Exception as e:  # noqa: BLE001 - reported to the test
    bezier["chosenError"] = repr(e)
settle(100)
first = bz_data.curve.control_points()[0].center
bezier["firstPoint"] = [first.x, first.y]
try:
    bezier["values"] = [bz_data.curve(i / 20) for i in range(-20, 21)]
except Exception as e:  # noqa: BLE001
    bezier["values"] = repr(e)
out["bezier"] = bezier
bz.setProperty("visible", False)
editor.setProperty("visible", True)
settle(100)

# Host options (05 Round 8 AG): boxes left under "Chosen Point", no grid,
# disabled look. A second editor in the same window, the first hidden.
editor.setProperty("visible", False)
host_model = ResponseCurveModel.detached(
    ResponseCurveData(InputType.JoystickAxis), holder
)
host_model.setLive(0.5)
hosted = component.createWithInitialProperties(
    {"action": host_model.qobject, "pointBoxesLeft": True, "fixedSize": 400}
)
hosted.setParentItem(window.contentItem())
hosted.setProperty("x", 10)
hosted.setProperty("y", 10)
hosted.setProperty("width", 680)
settle(300)
hctx = QtQml.QQmlEngine.contextForObject(hosted)
out["left"] = boxes_of(hosted)
host_model.selectedPoint = 0
settle(50)
out["left"]["xValue"] = QtQml.QQmlExpression(
    hctx, hosted, "_leftBoxes.item ? true : false"
).evaluate()[0]
hosted.setProperty("showGrid", False)
settle(150)


def shown(root, name) -> list[bool]:
    return [bool(i.isVisible()) for i in _named(root, lambda i: i.objectName() == name)]


before_pts = len(host_model.controlPoints)
g = rect(_named(hosted, lambda i: i.objectName() == "responseCurveGrid")[0])
centre = QtCore.QPoint(round(g[0] + g[2] / 4), round(g[1] + g[3] / 4))
QtTest.QTest.mouseDClick(
    window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), centre
)
settle(150)
out["noGrid"] = {
    "layout": boxes_of(hosted),
    "line": shown(hosted, "responseCurveLine"),
    "dot": shown(hosted, "responseCurveLiveDot"),
    "points": [
        bool(i.isVisible())
        for i in _named(
            hosted,
            lambda i: (
                "Loader" in i.metaObject().className()
                and i.parentItem() is not None
                and i.parentItem().objectName() == "responseCurveVis"
            ),
        )
    ],
    "clickAdded": len(host_model.controlPoints) - before_pts,
    "widgetSize": rust_response_curve.widget_size(host_model),
}
hosted.setProperty("enabled", False)
settle(150)


def greyed(root) -> dict:
    texts = {}
    for i in _named(root, lambda i: isinstance(i.property("text"), str)):
        t = i.property("text")
        if t in (
            "Invert Curve",
            "Symmetric",
            "Deadzone",
            "Lower half",
            "Upper half",
            "X",
            "Y",
            "Chosen Point",
        ):
            texts[t] = bool(i.property("enabled"))
    combos = _named(root, lambda i: "ComboBox" in i.metaObject().className())
    sliders = _named(
        root, lambda i: "NumericalRangeSlider" in i.metaObject().className()
    )
    lower = _named(root, lambda i: i.objectName() == "responseCurveLowerHalfLabel")[0]
    fields = [
        f
        for sl in sliders
        for f in _named(sl, lambda i: "TextField" in i.metaObject().className())
    ]
    frames = [f.parentItem() for f in fields]
    return {
        "boxText": [f.property("color").name() for f in fields],
        "boxFrame": [
            QtQml.QQmlExpression(
                QtQml.QQmlEngine.contextForObject(sl), fr, "String(border.color)"
            ).evaluate()[0]
            for sl, fr in zip([s for s in sliders for _ in (0, 1)], frames)
        ],
        "enabled": texts,
        "combo": bool(combos[0].property("enabled")),
        "sliders": [bool(s.property("enabled")) for s in sliders],
        "lowerColour": lower.property("color").name(),
    }


out["disabled"] = {"layout": boxes_of(hosted), **greyed(hosted)}
hosted.setProperty("enabled", True)
settle(100)
out["reenabled"] = boxes_of(hosted)
_back = greyed(hosted)
out["enabledColour"] = _back["lowerColour"]
out["enabledBoxText"] = _back["boxText"]
out["enabledBoxFrame"] = _back["boxFrame"]
out["fgDisabled"] = QtQml.QQmlExpression(
    hctx, hosted, "String(Style.fgDisabled)"
).evaluate()[0]

# Round 3 (contract curve-smooth-and-tracing, 2026-12-06): grab areas bigger
# than the drawn dots, the missed-press trace, Reset to Default. A third
# editor, the others hidden.
hosted.setProperty("visible", False)
import action_plugins.response_curve as _rc  # noqa: E402
from gremlin import trace as _trace  # noqa: E402

grab_lines: list[tuple[str, str]] = []
_trace.window_on = lambda: True  # type: ignore[assignment]
_trace.window = lambda c, t: grab_lines.append((c, t))  # type: ignore[assignment]
gb_data = ResponseCurveData(InputType.JoystickAxis)
gb_data.curve = _rc.default_curve(_spline.CubicBezierSpline)
gb_model = ResponseCurveModel.detached(gb_data, holder)
gb = component.createWithInitialProperties(
    {"action": gb_model.qobject, "fixedSize": 400}
)
gb.setParentItem(window.contentItem())
gb.setProperty("x", 10)
gb.setProperty("y", 10)
gb.setProperty("width", 660)
settle(300)
gb_finished: list[int] = []
gb.editFinished.connect(lambda: gb_finished.append(1))
gb_ctx = QtQml.QQmlEngine.contextForObject(gb)


def _gb_ctl(i: int):
    return sorted(
        _named(gb, lambda it: "HandleControl" in it.metaObject().className()),
        key=lambda it: it.x(),
    )[i]


def _centre(item) -> QtCore.QPoint:
    c = rect(item)
    return QtCore.QPoint(round(c[0] + c[2] / 2), round(c[1] + c[3] / 2))


def _gb_values() -> list[float]:
    return [gb_data.curve(i / 10) for i in range(-10, 11)]


def _drag(at: QtCore.QPoint, dx: int, dy: int) -> None:
    QtTest.QTest.mousePress(
        window, QtCore.Qt.MouseButton.LeftButton, QtCore.Qt.KeyboardModifier(0), at
    )
    settle(50)
    for k in range(1, 6):
        QtTest.QTest.mouseMove(window, at + QtCore.QPoint(dx * k // 5, dy * k // 5))
        settle(30)
    QtTest.QTest.mouseRelease(
        window,
        QtCore.Qt.MouseButton.LeftButton,
        QtCore.Qt.KeyboardModifier(0),
        at + QtCore.QPoint(dx, dy),
    )
    settle(150)


grab: dict = {}
mid = _gb_ctl(1)
rh_item = QtQml.QQmlProperty.read(mid, "rightHandle")
grab["drawn"] = rect(rh_item)[2]
areas = _named(gb, lambda it: it.objectName() == "responseCurveRightHandleGrab")
grab["area"] = areas[0].width() if areas else None
# A press 11 px right of the right handle's centre (6 px outside its drawn
# square) drags the handle; it keeps that offset from the mouse.
hc = _centre(rh_item)
before_vals = _gb_values()
n0 = len(gb_finished)
_drag(hc + QtCore.QPoint(11, 0), 0, -20)
grab["handleMoved"] = _gb_values() != before_vals
grab["handleFinished"] = len(gb_finished) - n0
after_c = _centre(QtQml.QQmlProperty.read(_gb_ctl(1), "rightHandle"))
grab["handleShift"] = [after_c.x() - hc.x(), after_c.y() - hc.y()]
# A press 11 px below the middle point's centre drags the point.
pc = _centre(_gb_ctl(1))
before_vals = _gb_values()
_drag(pc + QtCore.QPoint(0, 11), 0, -20)
grab["pointMoved"] = _gb_values() != before_vals
after_p = _centre(_gb_ctl(1))
grab["pointShift"] = [after_p.x() - pc.x(), after_p.y() - pc.y()]
# A press far from every point drags nothing, sends no edit, and writes the
# missed-press line naming the nearest point or handle.
gr = rect(_named(gb, lambda it: it.objectName() == "responseCurveGrid")[0])
far = QtCore.QPoint(round(gr[0] + gr[2] * 0.2), round(gr[1] + gr[3] * 0.2))
before_vals = _gb_values()
n0 = len(gb_finished)
del grab_lines[:]
_drag(far, 30, 30)
grab["farMoved"] = _gb_values() != before_vals
grab["farFinished"] = len(gb_finished) - n0
grab["missed"] = [t for c, t in grab_lines if t.startswith("press missed")]
grab["missedControl"] = [c for c, t in grab_lines if t.startswith("press missed")]
# Right-click near a point still opens the editor's menu (the grab areas
# take the left button only).
QtTest.QTest.mouseClick(
    window,
    QtCore.Qt.MouseButton.RightButton,
    QtCore.Qt.KeyboardModifier(0),
    _centre(_gb_ctl(1)) + QtCore.QPoint(0, 8),
)
settle(150)
gb_menu = gb.findChild(QtCore.QObject, "responseCurveMenu")
grab["menuNearPoint"] = bool(gb_menu.property("opened"))
grab["menuRows"] = (
    QtQml.QQmlExpression(gb_ctx, gb, "_menu.describe().join('|')")
    .evaluate()[0]
    .split("|")
)
# Reset to Default from the menu: the default S back, one editFinished.
n0 = len(gb_finished)
del grab_lines[:]
QtQml.QQmlExpression(
    gb_ctx, gb, "_menu.itemAt(2).triggered(); _menu.close()"
).evaluate()
settle(150)
grab["resetFinished"] = len(gb_finished) - n0
grab["resetValues"] = [gb_data.curve(x) for x in (-1.0, -0.5, 0.0, 0.5, 1.0)]
grab["resetType"] = gb_model.curveType
grab["resetTrace"] = [t for c, t in grab_lines]
# The dots are drawn where the reset curve has them.
grab["resetDots"] = [
    [
        round((_centre(c).x() - gr[0]) / gr[2] * 2 - 1, 2),
        round(1 - (_centre(c).y() - gr[1]) / gr[3] * 2, 2),
    ]
    for c in sorted(
        _named(gb, lambda it: "HandleControl" in it.metaObject().className()),
        key=lambda it: it.x(),
    )
]
out["grab"] = grab
gb.setProperty("visible", False)


# Round 4 (contract curve-smooth-and-tracing, 2026-12-06): end points and
# right-half points drag through -1..1 with Symmetric off and on (the mirror
# follows), and Shift + drag scales the whole curve toward y = 0.
def _r4_editor(curve_type, symmetric: bool):
    data = ResponseCurveData(InputType.JoystickAxis)
    data.curve = _rc.default_curve(curve_type)
    data.curve.is_symmetric = symmetric
    mdl = ResponseCurveModel.detached(data, holder)
    ed = component.createWithInitialProperties(
        {"action": mdl.qobject, "fixedSize": 400}
    )
    ed.setParentItem(window.contentItem())
    ed.setProperty("x", 10)
    ed.setProperty("y", 10)
    ed.setProperty("width", 660)
    settle(300)
    done: list[int] = []
    ed.editFinished.connect(lambda: done.append(1))
    return data, mdl, ed, done


def _r4_dots(ed, curve_type) -> list:
    cls = "HandleControl" if curve_type is _spline.CubicBezierSpline else "PointControl"
    return sorted(
        _named(ed, lambda it: cls in it.metaObject().className()),
        key=lambda it: it.x(),
    )


def _r4_ys(data) -> list[float]:
    ys = []
    for cp in data.curve.control_points():
        if isinstance(cp, _spline.CubicBezierSpline.ControlPoint):
            for p in (cp.center, cp.handle_left, cp.handle_right):
                if p is not None:
                    ys.append(p.y)
        else:
            ys.append(cp.y)
    return ys


def _r4_xy(data) -> list[list[float]]:
    return [
        [round(c.x, 3), round(c.y, 3)]
        for c in (getattr(cp, "center", cp) for cp in data.curve.control_points())
    ]


def _r4_drag(ed, at: QtCore.QPoint, to_y: float, shift: bool = False) -> None:
    """Drags from at to the grid row of to_y (past the edge for +-1)."""
    gr = rect(_named(ed, lambda it: it.objectName() == "responseCurveGrid")[0])
    ty = round(gr[1] + (1 - to_y) / 2 * gr[3])
    if to_y >= 1.0:
        ty -= 30
    elif to_y <= -1.0:
        ty += 30
    mod = (
        QtCore.Qt.KeyboardModifier.ShiftModifier
        if shift
        else QtCore.Qt.KeyboardModifier(0)
    )
    QtTest.QTest.mousePress(window, QtCore.Qt.MouseButton.LeftButton, mod, at)
    settle(40)
    for k in range(1, 9):
        QtTest.QTest.mouseMove(
            window, QtCore.QPoint(at.x(), at.y() + (ty - at.y()) * k // 8)
        )
        settle(20)
    QtTest.QTest.mouseRelease(
        window, QtCore.Qt.MouseButton.LeftButton, mod, QtCore.QPoint(at.x(), ty)
    )
    settle(120)


r4: dict = {"ends": {}, "middle": {}, "mirror": {}}
for _ct in (_spline.PiecewiseLinear, _spline.CubicSpline, _spline.CubicBezierSpline):
    for _sym in (False, True):
        name = f"{_ct.__name__}/{'sym' if _sym else 'plain'}"
        data, mdl, ed, done = _r4_editor(_ct, _sym)
        n = len(data.curve.control_points())
        reached = []
        for idx in (0, n - 1):
            for to_y in (1.0, -1.0, 1.0):
                _r4_drag(ed, _centre(_r4_dots(ed, _ct)[idx]), to_y)
                reached.append(_r4_xy(data)[idx])
        r4["ends"][name] = reached
        if n > 3:
            mids = []
            for to_y in (1.0, -1.0, 0.4):
                _r4_drag(ed, _centre(_r4_dots(ed, _ct)[n - 2]), to_y)
                mids.append(_r4_xy(data))
            r4["middle"][name] = mids
        if _sym:
            # The last point to 0.4: its mirror (the first) to -0.4.
            _r4_drag(ed, _centre(_r4_dots(ed, _ct)[n - 1]), 0.4)
            r4["mirror"][name] = _r4_xy(data)
        ed.setProperty("visible", False)

# Shift + drag: Piecewise Linear's last point (y 1) to 0.5: every y halved.
scale: dict = {}
data, mdl, ed, done = _r4_editor(_spline.PiecewiseLinear, False)
grab_lines.clear()
before = _r4_ys(data)
xs_before = [p[0] for p in _r4_xy(data)]
_r4_drag(ed, _centre(_r4_dots(ed, _spline.PiecewiseLinear)[-1]), 0.5, shift=True)
scale["half"] = {"before": before, "after": _r4_ys(data), "finished": len(done)}
scale["xsKept"] = [p[0] for p in _r4_xy(data)] == xs_before
scale["halfTrace"] = [t for c, t in grab_lines if t.startswith("scaled")]
# The dots are drawn where the scaled curve has them.
gr = rect(_named(ed, lambda it: it.objectName() == "responseCurveGrid")[0])
scale["dots"] = [
    round(1 - (_centre(c).y() - gr[1]) / gr[3] * 2, 2)
    for c in _r4_dots(ed, _spline.PiecewiseLinear)
]
ed.setProperty("visible", False)
# To 10 % and to 1 % (dragged past zero: the 1 % floor), fresh curves.
for key, to_y in (("ten", 0.1), ("one", -0.5)):
    data, mdl, ed, done = _r4_editor(_spline.PiecewiseLinear, True)
    grab_lines.clear()
    before = _r4_ys(data)
    _r4_drag(ed, _centre(_r4_dots(ed, _spline.PiecewiseLinear)[-1]), to_y, True)
    scale[key] = {
        "before": before,
        "after": _r4_ys(data),
        "finished": len(done),
        "trace": [t for c, t in grab_lines if t.startswith("scaled")],
    }
    ed.setProperty("visible", False)
# Bezier: the last point's handle too; and a Shift press on a handle.
data, mdl, ed, done = _r4_editor(_spline.CubicBezierSpline, False)
before = _r4_ys(data)
_r4_drag(ed, _centre(_r4_dots(ed, _spline.CubicBezierSpline)[-1]), 0.5, True)
scale["bezier"] = {"before": before, "after": _r4_ys(data), "finished": len(done)}
before = _r4_ys(data)
first = _r4_dots(ed, _spline.CubicBezierSpline)[0]
rh = QtQml.QQmlProperty.read(first, "rightHandle")
hy = data.curve.control_points()[0].handle_right.y
_r4_drag(ed, _centre(rh), hy * 0.5, True)
scale["bezierHandle"] = {
    "before": before,
    "after": _r4_ys(data),
    "finished": len(done),
}
ed.setProperty("visible", False)
# A Shift press on the centre point (y 0) is a plain drag (Symmetric off:
# the point moves, nothing scales).
data, mdl, ed, done = _r4_editor(_spline.PiecewiseLinear, False)
before = _r4_ys(data)
_r4_drag(ed, _centre(_r4_dots(ed, _spline.PiecewiseLinear)[2]), 0.3, True)
scale["zeroStart"] = {"before": before, "after": _r4_ys(data)}
ed.setProperty("visible", False)
r4["scale"] = scale
out["round4"] = r4
# Round 5 (contract curve-smooth-and-tracing, 2026-12-06): hover hints. The
# mouse moves over each item; the item's hint text and shown flag are read.
# Pressing hides the hint.
r5: dict = {}
_Z = QtCore.Qt.KeyboardModifier(0)


def _r5_hover(ed, at: QtCore.QPoint, objname: str) -> dict:
    QtTest.QTest.mouseMove(window, QtCore.QPoint(2, 2))
    settle(60)
    QtTest.QTest.mouseMove(window, at)
    settle(120)
    items = _named(ed, lambda it: it.objectName() == objname)
    shown = [bool(i.property("hintShown")) for i in items]
    texts = [i.property("hint") for i in items if i.property("hintShown")]
    return {"shown": shown, "texts": texts}


def _r5_ctl_item(ed, ct, idx, objname):
    """The grab area of dot idx (by the dot's x order)."""
    dots = _r4_dots(ed, ct)
    return dots[idx]


for _key, _ct in (("pl", _spline.PiecewiseLinear), ("bez", _spline.CubicBezierSpline)):
    data, mdl, ed, done = _r4_editor(_ct, False)
    dots = _r4_dots(ed, _ct)
    res: dict = {}
    vals0 = _r4_ys(data)
    middle = dots[2 if _key == "pl" else 1]
    res["middle"] = _r5_hover(ed, _centre(middle), "responseCurvePointGrab")
    res["first"] = _r5_hover(ed, _centre(dots[0]), "responseCurvePointGrab")
    res["last"] = _r5_hover(ed, _centre(dots[-1]), "responseCurvePointGrab")
    if _key == "bez":
        rh = QtQml.QQmlProperty.read(dots[1], "rightHandle")
        lh = QtQml.QQmlProperty.read(dots[1], "leftHandle")
        res["right"] = _r5_hover(ed, _centre(rh), "responseCurveRightHandleGrab")
        res["left"] = _r5_hover(ed, _centre(lh), "responseCurveLeftHandleGrab")
    gr = rect(_named(ed, lambda it: it.objectName() == "responseCurveGrid")[0])
    far = QtCore.QPoint(round(gr[0] + gr[2] * 0.2), round(gr[1] + gr[3] * 0.2))
    res["grid"] = _r5_hover(ed, far, "responseCurveGridArea")
    # Hovering alone moves nothing (the grab areas take hover moves too).
    res["hoverMoved"] = _r4_ys(data) != vals0 or len(done) != 0
    # Pressed: hidden.
    QtTest.QTest.mousePress(window, QtCore.Qt.MouseButton.LeftButton, _Z, far)
    settle(80)
    areas = _named(ed, lambda it: it.objectName() == "responseCurveGridArea")
    res["gridPressed"] = [bool(a.property("hintShown")) for a in areas]
    QtTest.QTest.mouseRelease(window, QtCore.Qt.MouseButton.LeftButton, _Z, far)
    settle(80)
    pt = _centre(dots[-1])
    QtTest.QTest.mouseMove(window, pt)
    settle(80)
    QtTest.QTest.mousePress(window, QtCore.Qt.MouseButton.LeftButton, _Z, pt)
    settle(80)
    pa = _named(ed, lambda it: it.objectName() == "responseCurvePointGrab")
    res["pointPressed"] = [bool(a.property("hintShown")) for a in pa]
    QtTest.QTest.mouseRelease(window, QtCore.Qt.MouseButton.LeftButton, _Z, pt)
    settle(80)
    if _key == "pl":
        mdl.setLive(0.27)
        settle(150)
        dotitems = _named(ed, lambda it: it.objectName() == "responseCurveLiveDot")
        res["dotVisible"] = bool(dotitems[0].isVisible())
        res["live"] = _r5_hover(ed, _centre(dotitems[0]), "responseCurveLiveDot")
    r5[_key] = res
    ed.setProperty("visible", False)
out["round5"] = r5
out["warnings"] = warnings
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
