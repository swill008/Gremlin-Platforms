# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only
"""Writes golden.json: what the real Python SensitivityWindowModel
(py_model.py, the frozen copy of the removed
gremlin/ui/sensitivity_window.py) does for scripted calls, over a fake page,
so the Rust rules (sensitivity_window.rs) can be compared with it.

Run from the repo root with the Poetry interpreter and a temporary USERPROFILE:
    python native/crates/ui/src/sensitivity_window/testdata/gen_golden.py

Floats are written as Python repr text (the Rust test parses them and compares
the bits); a list of floats is a list of such texts.
"""

from __future__ import annotations

import json
import math
import pathlib
import sys
import uuid
from types import SimpleNamespace
from typing import Any

ROOT = pathlib.Path(__file__).resolve().parents[6]
sys.path.insert(0, str(ROOT))

from PySide6 import QtCore  # noqa: E402

app = QtCore.QCoreApplication.instance() or QtCore.QCoreApplication([])

import importlib.util  # noqa: E402

# The Python model was removed from the program when the window moved to Rust; this is a
# frozen copy of it (py_model.py, the version that made golden.json) so the file can be
# made again.
_spec = importlib.util.spec_from_file_location(
    "sensitivity_py_model", pathlib.Path(__file__).with_name("py_model.py")
)
assert _spec is not None and _spec.loader is not None
sw = importlib.util.module_from_spec(_spec)
sys.modules["sensitivity_py_model"] = sw
_spec.loader.exec_module(sw)
import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import spline, trace  # noqa: E402
from gremlin.axis_shaping import basic_to_bezier  # noqa: E402
from gremlin.types import Event, InputType  # noqa: E402

OUT = pathlib.Path(__file__).with_name("golden.json")
KEY = "parent:axis:1"
STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")


def fl(value: float) -> str:
    return repr(float(value))


class FakeLayout(QtCore.QObject):
    paneModelChanged = QtCore.Signal()

    def __init__(self) -> None:
        super().__init__()
        self.pane_on = False
        self._mode = "Default"
        self.deviceName = "Test Stick"

    def _item_for(self, key: str) -> Any:  # noqa: ANN401
        return SimpleNamespace(type=InputType.JoystickAxis, id=1, choice_label="X")

    def _pane_on(self, key: str) -> bool:
        return self.pane_on

    def paneDirty(self) -> bool:  # noqa: N802
        return self.pane_on

    def _device_guid(self) -> uuid.UUID:
        return STICK


class Env:
    """What the harness controls: Run, the button's state, the trace."""

    running = False
    pressed = False
    traced: list[str] = []


sw.editing_locked = lambda: Env.running  # type: ignore[assignment]
sw._Button.test = lambda self, works: Env.pressed  # type: ignore[method-assign]
trace.window_on = lambda: True  # type: ignore[assignment]
trace.window = lambda name, text: Env.traced.append(text)  # type: ignore[assignment]


def new_model() -> tuple[Any, dict]:
    Env.running = False
    Env.pressed = False
    Env.traced = []
    model = sw.SensitivityWindowModel()
    model._layout = FakeLayout()
    model._key = KEY
    counts = {"changed": 0, "live": 0, "history": 0}

    def bump(name: str) -> Any:  # noqa: ANN401
        def go(*_a: object) -> None:
            counts[name] += 1

        return go

    model.changed.connect(bump("changed"))
    model.liveChanged.connect(bump("live"))
    model.historyChanged.connect(bump("history"))
    return model, counts


def safe(read: Any) -> Any:  # noqa: ANN401
    """A property's value, or the exception its getter raised (what the QML would
    see as no value)."""
    try:
        return read()
    except Exception as exc:  # noqa: BLE001 - recorded, compared in Rust
        return {"error": type(exc).__name__, "message": str(exc)}


def state(model: Any, counts: dict) -> dict:  # noqa: ANN401
    return {
        "shape": model.shape,
        "gentle": model.gentle,
        "gentleEnd": model.gentleEnd,
        "normalCurvature": model.normalCurvature,
        "normalOutput": model.normalOutput,
        "precisionCurvature": model.precisionCurvature,
        "precisionOutput": model.precisionOutput,
        "precisionOn": model.precisionOn,
        "works": model.works,
        "buttonText": model.buttonText,
        "dirty": model.dirty,
        "precisionTip": model.precisionTip,
        "graphNormal": safe(lambda: [fl(v) for v in model.graphNormal]),
        "graphPrecision": safe(lambda: [fl(v) for v in model.graphPrecision]),
        "stickTable": safe(lambda: model.stickTable),
        "normalPick": model.normalPick,
        "precisionPick": model.precisionPick,
        "normalKind": model.normalKind,
        "precisionKind": model.precisionKind,
        "canUndo": model.canUndo,
        "canRedo": model.canRedo,
        "canSave": model.canSave,
        "saveProblem": model.saveProblem,
        "running": model.running,
        "liveValue": fl(model.liveValue),
        "precisionLive": model.precisionLive,
        "previewing": model.previewing,
        "outputNow": safe(lambda: fl(model.outputNow)),
        "outputTip": safe(lambda: model.outputTip),
        "alsoAxes": model.alsoAxes,
        "signals": dict(counts),
        "trace": list(Env.traced),
    }


def button_event(input_id: int) -> Event:
    return Event(InputType.JoystickButton, input_id, STICK, "Default", None, True)


def apply(model: Any, op: list) -> list:  # noqa: ANN401
    """Runs one op on the Python model; returns the op as the Rust test needs it
    (with what only Python knows added)."""
    name = op[0]
    if name == "take_button":
        model._take(button_event(op[1]))
        return ["take_button", op[1], model.buttonText]
    if name == "pressed":
        Env.pressed = bool(op[1])
        model._poll_precision()
        return op
    if name == "run":
        Env.running = bool(op[1])
        model.refresh()
        return op
    if name == "live":
        model._live = float(op[1])
        model.liveChanged.emit()
        return op
    if name == "also_rows":
        model._also = [dict(r) for r in op[1]]
        return op
    if name == "pane":
        model._layout.pane_on = bool(op[1])
        model._pane_held = [KEY] if op[1] else []
        return op
    if name == "button_event":
        # The precision button's own event with Run off.
        ev = button_event(op[1])
        ev.is_pressed = bool(op[2])
        model._on_button(ev)
        return op
    if name == "edit_curve":
        data = model._advanced[op[1]]
        if op[2] is not None:
            data.curve = spline.CubicBezierSpline(
                [tuple(float(v) for v in p) for p in op[2]]
            )
        model._on_curve_edited(op[1])
        return op
    if name == "edit_deadzone":
        data = model._advanced[op[1]]
        data.deadzone = list(op[2])
        model._on_curve_edited(op[1])
        return op
    if name == "flush_live":
        model._live_pending = float(op[1])
        model._flush_live()
        return op
    if name == "set_kind":
        model.setKind(op[1], op[2])
        return op
    method = {
        "set_shape": "setShape",
        "set_gentle": "setGentle",
        "set_gentle_end": "setGentleEnd",
        "set_normal_curvature": "setNormalCurvature",
        "set_normal_output": "setNormalOutput",
        "set_precision_curvature": "setPrecisionCurvature",
        "set_precision_output": "setPrecisionOutput",
        "set_precision_on": "setPrecisionOn",
        "set_works": "setWorks",
        "quick_pick": "quickPick",
        "set_also_axis": "setAlsoAxis",
        "copy_curve": "copyCurve",
        "reset_to_linear": "resetToLinear",
        "reset_basic_to_default": "resetBasicToDefault",
        "commit_step": "commitStep",
        "undo": "undo",
        "redo": "redo",
        "clear_history": "_clear_history",
    }[name]
    getattr(model, method)(*op[1:])
    return op


BEZ = [
    [-1.0, -1.0],
    [-0.7, -0.7],
    [-0.3, -0.2],
    [0.0, 0.0],
    [0.3, 0.4],
    [0.7, 0.8],
    [1.0, 1.0],
]
# A flat Bezier list: knot, handle, handle, knot ... (two knots, one handle each side).
FLAT_A = [[-1.0, -1.0], [-0.5, -0.9], [0.5, 0.3], [1.0, 1.0]]
FLAT_ZERO = [[0.0, -1.0], [0.0, -0.3], [0.0, 0.3], [0.0, 1.0]]
FLAT_NAN = [[-1.0, -1.0], [-0.5, "nan"], [0.5, 0.3], [1.0, 1.0]]
FLAT_B = [
    [-1.0, -1.0],
    [-0.4, -0.6],
    [-0.2, -0.3],
    [0.0, 0.1],
    [0.2, 0.5],
    [0.6, 0.7],
    [1.0, 1.0],
]

SCENARIOS: dict[str, list[list]] = {
    "defaults": [["commit_step"]],
    "basic_shape_gentle": [
        ["set_normal_curvature", 40],
        ["set_shape", "one-end"],
        ["set_gentle", "end"],
        ["set_gentle", "none"],
        ["set_gentle", "center"],
        ["set_shape", "center"],
        ["set_gentle", "center"],
        ["set_gentle_end", "end"],
        ["set_gentle_end", "bogus"],
        ["set_shape", "bogus"],
        ["set_normal_curvature", 500],
        ["set_normal_curvature", -500],
        ["set_normal_output", 3],
        ["set_normal_output", 77],
        ["commit_step"],
    ],
    "quick_picks": [
        ["quick_pick", "normal", "Very gentle"],
        ["quick_pick", "precision", " HALF SPEED "],
        ["quick_pick", "normal", "linear"],
        ["quick_pick", "normal", "nope"],
        ["quick_pick", "other", "gentle"],
        ["quick_pick", "precision", "gentle"],
        ["set_precision_curvature", 41],
        ["set_precision_output", 99],
        ["undo"],
        ["undo"],
        ["redo"],
        ["undo"],
        ["undo"],
        ["undo"],
        ["undo"],
        ["redo"],
        ["redo"],
    ],
    "precision_button": [
        ["set_precision_on", True],
        ["take_button", 5],
        ["set_works", "switched"],
        ["live", 0.5],
        ["button_event", 5, True],
        ["button_event", 5, False],
        ["button_event", 5, True],
        ["set_works", "held"],
        ["pressed", True],
        ["pressed", False],
        ["button_event", 5, True],
        ["run", True],
        ["pressed", True],
        ["live", -0.25],
        ["run", False],
        ["set_works", "bogus"],
        ["set_precision_on", False],
        ["undo"],
        ["undo"],
        ["undo"],
        ["redo"],
    ],
    "save_problems": [
        ["set_precision_on", True],
        ["run", True],
        ["run", False],
        ["pane", True],
        ["pane", False],
        ["take_button", 2],
        ["take_button", 2],
        ["take_button", 3],
        ["set_precision_on", False],
    ],
    "also_axes": [
        [
            "also_rows",
            [
                {"key": "parent:axis:2", "name": "Y", "ticked": False},
                {"key": "parent:axis:3", "name": "Z", "ticked": True},
            ],
        ],
        ["clear_history"],
        ["set_also_axis", "parent:axis:2", True],
        ["set_also_axis", "parent:axis:2", True],
        ["set_also_axis", "parent:axis:3", False],
        ["set_also_axis", "parent:axis:9", True],
        ["undo"],
        ["undo"],
        ["redo"],
    ],
    "advanced_first_time": [
        ["set_normal_curvature", 40],
        ["set_kind", "normal", "advanced"],
        ["set_kind", "normal", "advanced"],
        ["set_kind", "precision", "bogus"],
        ["set_kind", "other", "basic"],
        ["set_precision_on", True],
        ["set_precision_curvature", -60],
        ["set_kind", "precision", "advanced"],
        ["set_kind", "normal", "basic"],
        ["set_kind", "normal", "advanced"],
        ["undo"],
        ["undo"],
        ["undo"],
        ["redo"],
    ],
    "advanced_negative_and_one_end": [
        ["set_shape", "one-end"],
        ["set_normal_curvature", -80],
        ["set_normal_output", 50],
        ["set_kind", "normal", "advanced"],
        ["set_gentle_end", "end"],
        ["set_precision_on", True],
        ["quick_pick", "precision", "gentle"],
        ["set_kind", "precision", "advanced"],
    ],
    # Python raises where Rust's curve gives NaN: a Bezier segment with one x all
    # through (ZeroDivisionError) and a curve of NaN knots (int(nan) -> ValueError).
    "raises_zero_division": [
        ["set_kind", "normal", "advanced"],
        ["live", 0.4],
        ["edit_curve", "normal", FLAT_ZERO],
        ["set_precision_on", True],
        ["take_button", 6],
        ["pressed", True],
        ["quick_pick", "precision", "gentle"],
        ["undo"],
        ["redo"],
        ["edit_curve", "normal", FLAT_B],
        ["pressed", False],
        ["set_kind", "precision", "advanced"],
        ["edit_curve", "precision", FLAT_ZERO],
        ["live", 0.1],
        ["reset_to_linear", "precision"],
    ],
    "raises_value_error": [
        ["set_shape", "one-end"],
        ["set_kind", "normal", "advanced"],
        ["edit_curve", "normal", FLAT_NAN],
        ["live", -0.5],
        ["set_kind", "normal", "basic"],
        ["set_kind", "normal", "advanced"],
        ["undo"],
        ["redo"],
    ],
    "advanced_edits": [
        ["set_kind", "normal", "advanced"],
        ["edit_curve", "normal", None],
        ["edit_curve", "normal", FLAT_A],
        ["edit_curve", "normal", FLAT_A],
        ["edit_curve", "normal", FLAT_B],
        ["edit_deadzone", "normal", [-0.9, -0.1, 0.1, 0.9]],
        ["live", 0.3],
        ["undo"],
        ["undo"],
        ["redo"],
        ["reset_to_linear", "normal"],
        ["undo"],
    ],
    "copy_and_reset": [
        ["set_normal_curvature", 70],
        ["set_normal_output", 60],
        ["set_precision_on", True],
        ["copy_curve", "normal", "precision"],
        ["copy_curve", "normal", "normal"],
        ["copy_curve", "bogus", "normal"],
        ["set_kind", "normal", "advanced"],
        ["copy_curve", "normal", "precision"],
        ["reset_to_linear", "precision"],
        ["reset_basic_to_default", "normal"],
        ["set_kind", "precision", "basic"],
        ["reset_basic_to_default", "precision"],
        ["reset_to_linear", "normal"],
        ["copy_curve", "precision", "normal"],
        ["undo"],
        ["undo"],
        ["undo"],
        ["undo"],
    ],
    "output_tips": [
        ["live", 0.5],
        ["set_normal_curvature", 40],
        ["set_precision_on", True],
        ["take_button", 4],
        ["pressed", True],
        ["live", -0.3333],
        ["pressed", False],
        ["live", "nan"],
        ["live", 0.125],
        ["flush_live", 0.9],
    ],
    "gentle_none_rules": [
        ["set_normal_curvature", 30],
        ["set_gentle", "none"],
        ["set_precision_on", True],
        ["set_precision_curvature", 20],
        ["set_normal_curvature", 0],
        ["set_gentle", "none"],
        ["reset_basic_to_default", "precision"],
        ["set_shape", "one-end"],
        ["set_gentle", "start"],
        ["set_shape", "center"],
    ],
    "undo_limit": sum(
        ([["set_normal_curvature", (i % 99) + 1], ["commit_step"]] for i in range(60)),
        [],
    ),
}


def history_with_limit() -> None:
    pass


def main() -> None:
    scenarios = []
    for name, ops in SCENARIOS.items():
        model, counts = new_model()
        steps = []
        for op in ops:
            op = json.loads(json.dumps(op, allow_nan=True))
            done = apply(model, op)
            steps.append({"op": done, "state": state(model, counts)})
        scenarios.append({"name": name, "steps": steps})

    # basic_to_bezier and bezier_through over a grid.
    beziers = []
    for shape in ("center", "one-end"):
        for gentle_end in ("start", "end"):
            for curvature in (-100, -90, -80, -40, -1, 0, 1, 20, 40, 80, 100):
                for output in (10, 50, 100):
                    points, slopes = basic_to_bezier(
                        shape=shape,
                        gentle_end=gentle_end,
                        curvature=curvature,
                        output_range=output,
                    )
                    curve = spline.bezier_through(points, slopes)
                    flat: list[list[float]] = []
                    for cp in curve.control_points():
                        if cp.handle_left is not None:
                            flat.append([cp.handle_left.x, cp.handle_left.y])
                        flat.append([cp.center.x, cp.center.y])
                        if cp.handle_right is not None:
                            flat.append([cp.handle_right.x, cp.handle_right.y])
                    beziers.append(
                        {
                            "shape": shape,
                            "gentle_end": gentle_end,
                            "curvature": curvature,
                            "output": output,
                            "points": [[fl(x), fl(y)] for x, y in points],
                            "slopes": [fl(s) for s in slopes],
                            "flat": [[fl(x), fl(y)] for x, y in flat],
                            "values": [
                                fl(curve(-1.0 + 2.0 * i / 20)) for i in range(21)
                            ],
                        }
                    )

    OUT.write_text(
        json.dumps(
            {"scenarios": scenarios, "beziers": beziers}, indent=1, allow_nan=True
        )
        + "\n",
        encoding="utf-8",
    )
    print(f"wrote {OUT}: {len(scenarios)} scenarios, {len(beziers)} bezier cases")


if __name__ == "__main__":
    main()
    assert math  # keep the import for editors
