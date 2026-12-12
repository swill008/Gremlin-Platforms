# SPDX-License-Identifier: GPL-3.0-only
# ruff: noqa: ANN401, E501

"""Makes response_curve_golden.json: scripted runs of the real Python ResponseCurveModel.

Run with the Poetry venv Python and a temporary USERPROFILE, from anywhere:
    USERPROFILE=<temp dir> python gen_response_curve.py

Each scenario is a start (curve kind, points, symmetric, deadzone, attached or detached,
trace on or off) and steps. After every step the file records the effects in order (signals
as the listener sees them, program notices, note_edit calls, WINDOW trace lines), the
exception if the slot raised (class and text), the step's return value, and the state
(properties) as repr text. Floats are written as Python repr strings, so the Rust test
compares bit for bit. The steps come from a fixed-seed generator.
"""

from __future__ import annotations

import hashlib
import json
import logging
import math
import random
import sys
from pathlib import Path
from types import SimpleNamespace
from typing import Any

ROOT = Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

import frozen_response_curve_model as rc_model  # noqa: E402
from PySide6 import QtCore  # noqa: E402

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from action_plugins.response_curve import ResponseCurveData  # noqa: E402
from gremlin import edits, spline, trace  # noqa: E402
from gremlin.signal import signal as program_signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui.action_model import SequenceIndex  # noqa: E402

KINDS = {
    "PL": spline.PiecewiseLinear,
    "CS": spline.CubicSpline,
    "CB": spline.CubicBezierSpline,
}
NAMES = ["Piecewise Linear", "Cubic Spline", "Cubic Bezier Spline"]
MODEL_SIGNALS = [
    "changed",
    "deadzoneChanged",
    "curveChanged",
    "controlPointChanged",
    "selectedPointChanged",
    "edited",
    "liveChanged",
    "liveInUseChanged",
    "curveColorChanged",
    "extraCurvesChanged",
    "showUnchangedChanged",
    "actionChanged",
]
DZ_SIGNALS = ["lowModified", "centerLowModified", "centerHighModified", "highModified"]

_APP = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])


def r(v: Any) -> str:
    return repr(v)


class _Recorder(logging.Handler):
    def __init__(self, rec: list[str]) -> None:
        super().__init__(logging.DEBUG)
        self._rec = rec

    def emit(self, record: logging.LogRecord) -> None:
        self._rec.append(f"log:{record.levelname}:{record.getMessage()}")


class Binding(QtCore.QObject):
    behaviorChanged = QtCore.Signal()
    behavior_type = InputType.JoystickAxis

    def __init__(self) -> None:
        super().__init__()
        self.input_item_binding = SimpleNamespace(input_item=None)


def dump_curve(curve: Any) -> str:
    def pt(p: Any) -> str:
        return f"({r(p.x)},{r(p.y)})"

    if isinstance(curve, spline.CubicBezierSpline):
        return " ".join(
            "[{} L{} R{}]".format(
                pt(k.center),
                "None" if k.handle_left is None else pt(k.handle_left),
                "None" if k.handle_right is None else pt(k.handle_right),
            )
            for k in curve.control_points()
        )
    return " ".join(pt(p) for p in curve.control_points())


class Run:
    """One scenario's model, recorder and state reader."""

    def __init__(self, sc: dict) -> None:
        self.sc = sc
        self.rec: list[str] = []
        self.trace_on = sc["trace"]
        trace.window_on = lambda: self.trace_on
        trace.window = lambda control, text: self.rec.append(f"trace:{control}:{text}")
        rc_model.note_edit = lambda: self.rec.append("note_edit")
        edits.note_edit = lambda: self.rec.append("edit_noted")
        logger = logging.getLogger("system")
        logger.setLevel(logging.DEBUG)
        logger.propagate = False
        logger.handlers = [_Recorder(self.rec)]
        data = ResponseCurveData(InputType.JoystickAxis)
        curve = (
            KINDS[sc["kind"]]([tuple(map(float, p)) for p in sc["points"]])
            if sc["points"]
            else KINDS[sc["kind"]]()
        )
        curve.is_symmetric = sc["symmetric"]
        data.curve = curve
        data.deadzone = [float(v) for v in sc["deadzone"]]
        self.data = data
        self.parent = QtCore.QObject()
        if sc["detached"]:
            self.model = rc_model.ResponseCurveModel.detached(data, self.parent)
        else:
            self.binding = Binding()
            index = SequenceIndex(None, None, 0)
            self.model = rc_model.ResponseCurveModel(
                data, self.binding, index, index, self.parent
            )
        for name in MODEL_SIGNALS:
            getattr(self.model, name).connect(
                lambda *a, n=name: self.rec.append(f"sig:{n}")
            )
        program_signal.actionsChanged.connect(
            lambda *a: self.rec.append("program:actionsChanged")
        )
        self.known: dict[int, int] = {}
        self.dz: Any = None

    def connect_new(self) -> None:
        """Listens to every dot object the model made so far (the recorder cannot be
        connected before an object exists)."""
        for i, p in enumerate(self.model._control_points):
            if id(p) not in self.known:
                self.known[id(p)] = i
                p.changed.connect(
                    lambda i_=id(p): self.rec.append(
                        f"sig:point.changed[{self.known[i_]}]"
                    )
                )

    def read_points(self) -> dict:
        m = self.model
        reset = m._points_curve is not m._curve
        before = {id(p) for p in m._control_points}
        pts = m.controlPoints
        ids = [id(p) for p in pts]
        created = sum(1 for i in ids if i not in before)
        views = []
        for p in pts:

            def q(v: Any) -> str:
                return "None" if v is None else f"({r(v.x())},{r(v.y())})"

            views.append(f"{q(p.center)} L{q(p.handleLeft)} R{q(p.handleRight)}")
        return {"views": views, "reset": reset, "created": created}

    def state(self) -> dict:
        m = self.model
        out: dict[str, Any] = {
            "curveType": m.curveType,
            "isSymmetric": m.isSymmetric,
            "selectedPoint": m.selectedPoint,
            "curve": dump_curve(self.data.curve),
            "deadzone": [r(v) for v in self.data.deadzone],
            "liveValue": r(self.model._live),
            "liveInUse": m.liveInUse,
            "curveColor": m.curveColor,
            "extraCurves": json.dumps(m.extraCurves, separators=(",", ":")),
            "showUnchanged": m.showUnchanged,
        }
        try:
            c = m.selectedPointCoord
            out["selectedPointCoord"] = f"({r(c.x())},{r(c.y())})"
        except Exception as e:  # noqa: BLE001
            out["selectedPointCoord"] = f"!{type(e).__name__}: {e}"
        try:
            out["liveOutput"] = r(m.liveOutput)
        except Exception as e:  # noqa: BLE001
            out["liveOutput"] = f"!{type(e).__name__}: {e}"
        try:
            lp = m.linePoints
            text = ";".join(f"{r(p.x())},{r(p.y())}" for p in lp)
            out["linePoints"] = hashlib.sha256(text.encode()).hexdigest()
        except Exception as e:  # noqa: BLE001
            out["linePoints"] = f"!{type(e).__name__}: {e}"
        return out

    def step(self, op: list) -> dict:
        self.rec.clear()
        name, args = op[0], op[1:]
        m = self.model
        ret: Any = None
        err = None
        f = [
            float(a)
            if isinstance(a, str) and a not in ("",) and name_is_float(name, i)
            else a
            for i, a in enumerate(args)
        ]
        try:
            ret = self.call(m, name, f)
        except Exception as e:  # noqa: BLE001
            err = f"{type(e).__name__}: {e}"
        effects = list(self.rec)
        self.connect_new()
        return {"effects": effects, "error": err, "ret": ret, "state": self.state()}

    def call(self, m: Any, name: str, a: list) -> Any:
        match name:
            case "add":
                m.addControlPoint(a[0], a[1])
            case "remove":
                m.removeControlPoint(a[0])
            case "setpoint":
                m.setControlPoint(a[0], a[1], a[2], a[3])
            case "sethandle":
                m.setControlHandle(a[0], a[1], a[2], a[3], a[4])
            case "updsel":
                m.updateSelectedPoint(a[0], a[1])
            case "widget":
                m.setWidgetSize(a[0])
            case "invert":
                m.invertCurve()
            case "reset":
                m.resetToDefault()
            case "missed":
                m.traceMissedPress(a[0], a[1])
            case "beginscale":
                return m.beginScale(a[0], a[1])
            case "scaleto":
                m.scaleTo(a[0])
            case "redraw":
                m.redrawElements()
            case "setsym":
                m.isSymmetric = a[0]
            case "settype":
                m.curveType = a[0]
            case "setsel":
                m.selectedPoint = a[0]
            case "setlive":
                m.setLive(a[0])
            case "setinuse":
                m.setLiveInUse(a[0])
            case "setcolor":
                m.setCurveColor(a[0])
            case "setextra":
                m.setExtraCurves(json.loads(a[0]))
            case "setunchanged":
                m.setShowUnchanged(a[0])
            case "dzread":
                self.dz = m.deadzone
                for n in DZ_SIGNALS:
                    if not getattr(self, "_dzc", False):
                        getattr(self.dz, n).connect(
                            lambda *a_, n_=n: self.rec.append(f"sig:deadzone.{n_}")
                        )
                self._dzc = True
            case "dzset":
                setattr(self.dz, ["low", "centerLow", "centerHigh", "high"][a[0]], a[1])
            case "readpoints":
                return self.read_points()
            case "kept":
                kept = m.keptCurves()
                m.restoreKept(kept)
                return {k: dump_curve(v) for k, v in kept.items()}
            case "replace":
                self.data.curve = KINDS[a[0]](
                    [tuple(map(float, p)) for p in json.loads(a[1])]
                )
            case _:
                raise ValueError(name)
        return None


FLOAT_ARGS = {
    "add": {0, 1},
    "setpoint": {0, 1},
    "sethandle": {0, 1},
    "updsel": {0, 1},
    "missed": {0, 1},
    "scaleto": {0},
    "setlive": {0},
    "dzset": {1},
}


def name_is_float(name: str, i: int) -> bool:
    return i in FLOAT_ARGS.get(name, ())


def make_scenarios() -> list[dict]:
    rng = random.Random(24)
    vals = [-1.5, -1.0, -0.7, -0.3, 0.0, 0.2, 0.5, 0.9, 1.0, 1.4, math.nan]

    def val() -> float:
        return (
            rng.choice(vals)
            if rng.random() < 0.7
            else round(rng.uniform(-1.1, 1.1), rng.choice([1, 3, 12]))
        )

    def f(v: float) -> str:
        return r(v)

    scenarios: list[dict] = []
    starts = [
        ("PL", [], False),
        ("PL", [[-1, -1], [-0.2, 0.1], [0.4, 0.3], [1, 1]], False),
        ("PL", [[-1, -1], [0, 0], [1, 1]], True),
        ("CS", [], False),
        ("CS", [[-1, -1], [-0.5, -0.2], [0, 0], [0.5, 0.2], [1, 1]], True),
        ("CS", [[-1, -1], [-0.3, 0.2], [0.6, 0.1], [1, 1]], False),
        ("CB", [], False),
        (
            "CB",
            [
                [-1, -1],
                [-0.8, -0.8],
                [-0.1, -0.1],
                [0, 0],
                [0.1, 0.1],
                [0.8, 0.8],
                [1, 1],
            ],
            True,
        ),
        (
            "CB",
            [
                [-1, -1],
                [-0.9, -0.5],
                [-0.5, 0.2],
                [0, 0.1],
                [0.5, 0.4],
                [0.9, 0.8],
                [1, 1],
            ],
            False,
        ),
    ]
    ops = [
        "add",
        "add",
        "remove",
        "setpoint",
        "setpoint",
        "sethandle",
        "updsel",
        "widget",
        "invert",
        "reset",
        "missed",
        "beginscale",
        "scaleto",
        "redraw",
        "beginscale",
        "beginscale",
        "scaleto",
        "setsym",
        "settype",
        "settype",
        "setsel",
        "setlive",
        "setinuse",
        "setcolor",
        "setextra",
        "setunchanged",
        "dzset",
        "readpoints",
        "readpoints",
        "kept",
        "replace",
    ]
    n = 0
    for kind, points, sym in starts:
        for variant in range(4):
            n += 1
            sc: dict[str, Any] = {
                "name": f"{kind}-{n}",
                "kind": kind,
                "points": points,
                "symmetric": sym,
                "deadzone": [-1.0, 0.0, 0.0, 1.0]
                if variant != 1
                else [-0.9, -0.1, 0.2, 0.8],
                "detached": variant >= 2,
                "trace": variant in (1, 3),
                "steps": [["readpoints"], ["dzread"]],
            }
            held = 0
            for _ in range(40):
                op = rng.choice(ops)
                idx = rng.choice([-1, 0, 1, 2, 3, 4, 5, 9, held])
                if op == "add":
                    step = ["add", f(val()), f(val())]
                elif op == "remove":
                    step = ["remove", idx]
                elif op == "setpoint":
                    step = ["setpoint", f(val()), f(val()), idx, rng.random() < 0.5]
                elif op == "sethandle":
                    step = [
                        "sethandle",
                        f(val()),
                        f(val()),
                        idx,
                        rng.choice(["center", "left", "right", "x"]),
                        rng.random() < 0.5,
                    ]
                elif op == "updsel":
                    step = ["updsel", f(val()), f(val())]
                elif op == "widget":
                    step = ["widget", rng.choice([200, 400, 333])]
                elif op in ("invert", "reset", "redraw", "readpoints", "kept"):
                    step = [op]
                elif op == "missed":
                    step = ["missed", f(val()), f(val())]
                elif op == "scaleto":
                    step = ["scaleto", f(val())]
                elif op == "setsym":
                    step = ["setsym", rng.random() < 0.5]
                elif op == "settype":
                    step = ["settype", rng.choice(NAMES + ["Bogus"])]
                elif op == "setsel":
                    step = ["setsel", rng.choice([-1, 0, 1, 2, 3, 7])]
                elif op == "setlive":
                    step = ["setlive", f(val())]
                elif op == "setinuse":
                    step = ["setinuse", rng.random() < 0.5]
                elif op == "setcolor":
                    step = ["setcolor", rng.choice(["", "#ff0000", "red"])]
                elif op == "setextra":
                    step = [
                        "setextra",
                        rng.choice(
                            [
                                "[]",
                                '[{"points": [[0, 0], [1, 1]], "color": "#fff"}]',
                                '[{"points": [[0.0, 0.0], [1.0, 1.0]], "color": "#fff"}]',
                            ]
                        ),
                    ]
                elif op == "setunchanged":
                    step = ["setunchanged", rng.random() < 0.5]
                elif op == "dzset":
                    step = ["dzset", rng.choice([0, 1, 2, 3]), f(val())]
                elif op == "beginscale":
                    step = ["beginscale", idx, rng.choice(["center", "left", "right"])]
                else:
                    which = rng.choice(["PL", "CS", "CB"])
                    pts = (
                        [[-1, -1], [-0.9, -0.9], [0.9, 0.9], [1, 1]]
                        if which == "CB"
                        else rng.choice(
                            [[[-1, -1], [1, 1]], [[-1, -1], [0, 0], [1, 1]]]
                        )
                    )
                    step = ["replace", which, json.dumps(pts)]
                sc["steps"].append(step)
                held = rng.choice([0, 1, 2])
            scenarios.append(sc)
    manual = [
        (
            "CB",
            [],
            False,
            False,
            True,
            [
                ["add", "1.0", "0.3"],
                ["readpoints"],
                ["add", "0.5", "0.5"],
                ["setpoint", "0.2", "0.1", 1, False],
                ["invert"],
                ["settype", "Piecewise Linear"],
                ["settype", "Cubic Bezier Spline"],
                ["remove", 1],
                ["add", "-1.0", "0.1"],
                ["settype", "Cubic Spline"],
                ["settype", "Cubic Bezier Spline"],
            ],
        ),
        (
            "PL",
            [],
            True,
            False,
            True,
            [
                ["add", "0.0", "0.0"],
                ["readpoints"],
                ["add", "0.3", "0.4"],
                ["remove", 2],
                ["invert"],
                ["readpoints"],
                ["setsym", False],
                ["setsym", True],
                ["add", "0.0", "0.5"],
                ["setpoint", "0.1", "0.2", 3, False],
                ["settype", "Cubic Spline"],
                ["add", "0.0", "0.0"],
                ["invert"],
                ["settype", "Cubic Bezier Spline"],
                ["add", "0.0", "0.0"],
                ["invert"],
                ["readpoints"],
                ["setsym", False],
                ["setsym", True],
            ],
        ),
        (
            "CB",
            [
                [-1, -1],
                [-0.8, -0.8],
                [-0.1, -0.1],
                [0, 0],
                [0.1, 0.1],
                [0.8, 0.8],
                [1, 1],
            ],
            True,
            True,
            True,
            [
                ["readpoints"],
                ["sethandle", "-0.7", "-0.6", 0, "right", False],
                ["sethandle", "0.5", "0.4", 1, "left", True],
                ["sethandle", "0.5", "0.4", 1, "center", True],
                ["redraw"],
                ["beginscale", 1, "left"],
                ["scaleto", "0.2"],
                ["redraw"],
                ["setsym", False],
                ["sethandle", "0.5", "0.4", 5, "left", False],
                ["setsym", True],
                ["invert"],
                ["add", "0.0", "0.0"],
                ["add", "0.4", "0.4"],
                ["remove", 2],
                ["settype", "Piecewise Linear"],
                ["settype", "Cubic Bezier Spline"],
            ],
        ),
    ]
    for kind, points, sym, detached, tr, steps in manual:
        scenarios.append(
            {
                "name": f"manual-{kind}-{len(scenarios)}",
                "kind": kind,
                "points": points,
                "symmetric": sym,
                "deadzone": [-1.0, 0.0, 0.0, 1.0],
                "detached": detached,
                "trace": tr,
                "steps": [["readpoints"], ["dzread"], *steps],
            }
        )
    return scenarios


def main() -> None:
    out_path = Path(__file__).with_name("response_curve_golden.json")
    scenarios = make_scenarios()
    result = []
    for sc in scenarios:
        run = Run(sc)
        results = [run.step(step) for step in sc["steps"]]
        result.append({**sc, "results": results})
    out_path.write_text(json.dumps(result, indent=0))
    print(f"wrote {out_path} ({len(result)} scenarios)")


if __name__ == "__main__":
    main()
