# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds native/crates/ui/src/action_editor_backend/testdata/detached.json: what
today's Python answers a DETACHED Response Curve editor (the Sensitivity window's
private copy, 05 S155; `ResponseCurveModel.detached`): the shared calls
(`base_state`, `base_get`, ...) and the curve's own (`rc_state`, `rc_write`,
`rc_connect_feed`), over a stand-in binding that holds no root action. Recorded
per call as editor_backend_common.py says, plus `data`: the private data after
the call (deadzone, curve points or knots, a Bezier curve's lookup). The Rust
backend (`action_editor_backend::tests`) replays the same calls over its own
detached record.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_editor_backend_detached_expected.py

Run it with a temporary USERPROFILE (set by editor_backend_common); the hooks are
off before any program import and it never loads real vJoy.
"""

from __future__ import annotations

# isort: off
import editor_backend_common as c  # noqa: I001 - first: the hooks go off before any program module

# isort: on
import gremlin.windows_event_hook as _hooks

# No keyboard or mouse hook, whatever the modules start on import.
_hooks.enabled = False

from typing import Any

from action_plugins.response_curve import ResponseCurveData
from action_plugins.response_curve import model as rc_model
from gremlin import spline
from gremlin.types import InputType
from gremlin.ui import rust_action_editors as ed
from gremlin.ui.action_model import SequenceIndex

OUT = (
    c.ROOT
    / "native"
    / "crates"
    / "ui"
    / "src"
    / "action_editor_backend"
    / "testdata"
    / "detached.json"
)

PL = {
    "kind": "Piecewise Linear",
    "symmetric": False,
    "points": [[-1, -1], [0, 0], [1, 1]],
}
CS = {
    "kind": "Cubic Spline",
    "symmetric": True,
    "points": [[-1.0, -1.0], [0.0, 0.0], [0.5, 0.7], [1.0, 1.0]],
}
BEZ = {
    "kind": "Cubic Bezier Spline",
    "symmetric": False,
    "knots": [
        [[-1.0, -1.0], None, [-0.5, -0.8]],
        [[0.0, 0.0], [-0.2, -0.1], [0.2, 0.1]],
        [[1.0, 1.0], [0.6, 0.9], None],
    ],
    "fits": True,
}
BEZ_NOFIT = {**BEZ, "fits": False}
PL_TWO = {"kind": "Piecewise Linear", "symmetric": False, "points": [[0, 0], [0, 1]]}


def dump(data: Any) -> dict[str, Any]:  # noqa: ANN401
    """The private data as it is now."""
    curve = data.curve
    out: dict[str, Any] = {
        "deadzone": list(data.deadzone),
        "symmetric": bool(curve.is_symmetric),
    }
    if isinstance(curve, spline.CubicBezierSpline):
        out["kind"] = "Cubic Bezier Spline"
        out["knots"] = [
            [
                [cp.center.x, cp.center.y],
                None if cp.handle_left is None else [cp.handle_left.x, cp.handle_left.y],
                None
                if cp.handle_right is None
                else [cp.handle_right.x, cp.handle_right.y],
            ]
            for cp in curve.control_points()
        ]
        out["lookup"] = [
            [[p.x, p.y] for _t, p in segment] for segment in curve._lookup
        ]
    else:
        out["kind"] = (
            "Piecewise Linear"
            if isinstance(curve, spline.PiecewiseLinear)
            else "Cubic Spline"
        )
        out["points"] = [[p.x, p.y] for p in curve.control_points()]
    return out


def make(data: Any) -> Any:  # noqa: ANN401
    """A detached editor's record over `data` (`ResponseCurveModel.detached`)."""
    binding = rc_model._DetachedBinding(None)  # noqa: SLF001
    index = SequenceIndex(None, None, 0)
    handle = next(ed._handles)
    rec = ed._Record(handle, "response-curve", data, binding, index, index)
    ed._records[handle] = rec
    return rec


def step(steps: list, who: str, rec: Any, name: str, *args: Any) -> Any:  # noqa: ANN401
    answer = c.call(steps, who, rec, name, *args)
    steps[-1]["data"] = c.plain(dump(rec.data))
    return answer


BASE_GETS = [
    "inputType",
    "name",
    "qmlPath",
    "icon",
    "userFeedback",
    "isValid",
    "id",
    "sequenceIndex",
    "rootActionId",
    "lastInContainer",
    "actionBehavior",
]


def scenario(name: str, setup: Any) -> dict[str, Any]:  # noqa: ANN401
    c._n[0] = 0  # noqa: SLF001
    data = ResponseCurveData(InputType.JoystickAxis)
    setup(data)
    rec = make(data)
    initial = c.plain(dump(data))
    steps: list[dict[str, Any]] = []
    who = f"detached:{name}"
    step(steps, who, rec, "base_state")
    for prop in BASE_GETS:
        step(steps, who, rec, "base_get", prop)
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_connect_feed")
    step(steps, who, rec, "set_label", "Normal curve")
    step(steps, who, rec, "base_state")
    step(steps, who, rec, "set_activation", "Press")
    step(steps, who, rec, "base_state")
    step(steps, who, rec, "set_activation", "Both")
    step(steps, who, rec, "trace", "Response Curve", "a line")
    c.TRACE_ON[0] = True
    step(steps, who, rec, "trace_on")
    c.TRACE_ON[0] = False
    step(steps, who, rec, "trace_on")
    # The editor writes its changes back.
    step(steps, who, rec, "rc_write", {"deadzone": [-0.9, -0.1, 0.1, 0.9], "curve": PL}, False)
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_write", {"deadzone": [-0.9, -0.1, 0.1, 0.9], "curve": CS}, True)
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_write", {"deadzone": [-1.0, 0.0, 0.0, 1.0], "curve": BEZ}, True)
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_write", {"deadzone": [-1.0, 0.0, 0.0, 1.0], "curve": {**BEZ, "symmetric": True}}, False)
    step(steps, who, rec, "rc_state")
    # A Bezier curve that cannot be fitted keeps its old lookup.
    step(steps, who, rec, "rc_write", {"deadzone": [-1.0, 0.0, 0.0, 1.0], "curve": BEZ_NOFIT}, False)
    step(steps, who, rec, "rc_state")
    step(steps, who, rec, "rc_write", {"deadzone": [-1.0, 0.0, 0.0, 1.0], "curve": PL}, True)
    step(steps, who, rec, "rc_state")
    # A curve whose points cannot be fitted.
    step(steps, who, rec, "rc_write", {"deadzone": [-1.0, 0.0, 0.0, 1.0], "curve": PL_TWO}, False)
    step(steps, who, rec, "rc_state")
    # Calls a detached editor has no answer for.
    step(steps, who, rec, "shared_with")
    step(steps, who, rec, "compatible_inputs")
    step(steps, who, rec, "no_such_call")
    ed._records.pop(rec.handle, None)  # noqa: SLF001
    return {"name": name, "id": str(data.id), "initial": initial, "steps": steps}


def default(_data: Any) -> None:  # noqa: ANN401
    return


def from_state(state: dict[str, Any], zone: list[float]) -> Any:  # noqa: ANN401
    def setup(data: Any) -> None:  # noqa: ANN401
        data.deadzone = list(zone)
        data.curve = rc_model.curve_of(state)

    return setup


result = {
    "world": c.world(),
    "scenarios": [
        scenario("default", default),
        scenario("spline", from_state(CS, [-0.8, -0.05, 0.05, 0.8])),
        scenario("bezier", from_state(BEZ, [-1.0, 0.0, 0.0, 1.0])),
    ],
}
c.write(OUT, result)
