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

spec = importlib.util.spec_from_file_location(
    "fake_hardware", ROOT / "test" / "fake_hardware.py"
)
assert spec is not None and spec.loader is not None
fake_hardware = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fake_hardware)
fake_hardware.install()

from PySide6 import QtCore, QtGui, QtQml, QtQuick  # noqa: E402

import gremlin.ui.model_factory  # noqa: E402, F401  (the singleton)
import gremlin.ui.window_placement  # noqa: E402, F401  (Gremlin.UI)
from action_plugins.response_curve import (  # noqa: E402
    ResponseCurveData,
    ResponseCurveModel,
)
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
QtQml.qmlRegisterType(
    ResponseCurveModel, "Gremlin.ActionPlugins", 1, 0, "ResponseCurveModel"
)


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
editor = component.createWithInitialProperties({"action": model})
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
    "widgetSize": model.widget_size,
    "grid": rect(one("responseCurveGrid")),
}
put("liveValue", float("nan"))
out["cleared"] = dot()["visible"]
out["warnings"] = warnings
print("RESULT " + json.dumps(out), flush=True)
smoke_exit(0)
