# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/axis_math.json: inputs and outputs of today's pure
axis math (Rust port stage F), read by native/crates/actions/src/math.rs tests.

Real Python functions are called for the deadzone, the curves, Response Curve,
Axis Sensitivity, the Merge Axis operations and the Split Axis interpolation.
Dual Axis Deadzone's math lives inside its functor (which reads the input
modules), so it is copied here line for line.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_axis_math.py

Run it with a temporary USERPROFILE; it never loads real vJoy.
"""

from __future__ import annotations

import json
import math
import os
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="axis_math_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from action_plugins.merge_axis import MergeAxisFunctor, MergeOperation  # noqa: E402
from action_plugins.response_curve import (  # noqa: E402
    ResponseCurveData,
    response_value,
)
from gremlin import spline, util  # noqa: E402
from gremlin.axis_shaping import (  # noqa: E402
    clamp_curvature,
    clamp_output_range,
    deadzone,
    sensitivity,
)

GRID = [-1.5, -1.0, -0.9, -0.75, -0.5, -0.3125, -0.25, -0.1, -0.01, -0.005, 0.0,
        0.005, 0.01, 0.1, 0.25, 0.3125, 0.5, 0.75, 0.9, 1.0, 1.5]  # fmt: skip

DEADZONES = [
    [-1.0, 0.0, 0.0, 1.0],
    [-0.9, -0.1, 0.1, 0.9],
    [-1.0, -0.2, 0.05, 0.8],
    [-0.5, -0.5, 0.5, 0.5],  # width 0: the 0.01 floor
    [-0.995, -0.99, 0.99, 0.995],  # widths below 0.01
]

CURVES = {
    "pl_default": ("PiecewiseLinear", [(-1.0, -1.0), (1.0, 1.0)]),
    "pl_three": ("PiecewiseLinear", [(-1.0, -1.0), (-0.2, 0.3), (1.0, 0.5)]),
    "pl_unsorted": ("PiecewiseLinear", [(1.0, 1.0), (0.0, -0.5), (-1.0, -1.0)]),
    "pl_partial": ("PiecewiseLinear", [(-0.5, -0.2), (0.5, 0.4)]),
    "cs_default_s": ("CubicSpline", [(-1.0, -1.0), (-0.5, -0.3125), (0.0, 0.0),
                                     (0.5, 0.3125), (1.0, 1.0)]),  # fmt: skip
    "cs_two": ("CubicSpline", [(-1.0, -1.0), (1.0, 1.0)]),
    "cs_three": ("CubicSpline", [(-1.0, -1.0), (0.0, 0.5), (1.0, 1.0)]),
    "cs_irregular": ("CubicSpline", [(-1.0, -1.0), (-0.9, 0.4), (-0.2, -0.3),
                                     (0.1, 0.9), (0.6, -0.8), (1.0, 1.0)]),  # fmt: skip
    "cs_overshoot": ("CubicSpline",
                     [(-1.0, -1.0), (-0.1, 0.9), (0.1, -0.9), (1.0, 1.0)]),
    "cs_narrow": ("CubicSpline",
                  [(-1.0, -1.0), (0.0, 0.0), (0.0000000001, 0.5), (1.0, 1.0)]),
}  # fmt: skip


def make_curve(kind: str, points: list) -> spline.AbstractCurve:
    cls = {"PiecewiseLinear": spline.PiecewiseLinear, "CubicSpline": spline.CubicSpline}
    return cls[kind]([list(p) for p in points])


def curve_vectors() -> list:
    out = []
    for name, (kind, points) in CURVES.items():
        curve = make_curve(kind, points)
        xs = sorted(set(GRID + [p[0] for p in points]))
        out.append(
            {
                "name": name,
                "kind": kind,
                "points": [list(p) for p in points],
                "cases": [[x, curve(x)] for x in xs],
            }
        )
    return out


def response_vectors() -> list:
    out = []
    for name in ("pl_three", "cs_default_s", "cs_irregular"):
        kind, points = CURVES[name]
        for dz in DEADZONES:
            data = ResponseCurveData()
            data.deadzone = list(dz)
            data.curve = make_curve(kind, points)
            out.append(
                {
                    "curve": name,
                    "deadzone": dz,
                    "cases": [[x, response_value(data, x)] for x in GRID],
                }
            )
    return out


def sensitivity_vectors() -> list:
    cases = []
    curvatures = [
        -150,
        -100,
        -90,
        -50,
        -10,
        -1,
        0,
        1,
        25,
        50,
        99,
        100,
        150,
        2.5,
        3.5,
        -0.5,
        -2.5,
    ]
    ranges = [5, 10, 33, 50, 100, 150, 12.5, 13.5]
    xs = [-1.5, -1.0, -0.6, -0.1, 0.0, 0.1, 0.5, 1.0, 1.5]
    for shape in ("center", "one-end"):
        for gentle in ("start", "end"):
            for c in curvatures:
                for r in ranges if c in (0, 50, -50, 2.5, -100) else [100, 40]:
                    for x in xs:
                        cases.append(
                            [x, c, r, shape, gentle,
                             sensitivity(x, curvature=c, output_range=r,
                                         shape=shape, gentle_end=gentle)]
                        )  # fmt: skip
    clamps = [
        -1000,
        -150,
        -100.5,
        -2.5,
        -0.5,
        0,
        0.5,
        1.5,
        2.5,
        9.4,
        10,
        55.5,
        100,
        100.4,
        500,
    ]
    return {
        "cases": cases,
        "clamp_curvature": [[v, clamp_curvature(v)] for v in clamps],
        "clamp_output_range": [[v, clamp_output_range(v)] for v in clamps],
    }  # type: ignore[return-value]


def dual_axis(
    x: float, y: float, inner: float, outer: float
) -> list[float] | None:
    """Copied from DualAxisDeadzoneFunctor.__call__ (None: ZeroDivisionError)."""
    alpha = math.atan2(y, x)
    lower = (abs(math.cos(alpha) * inner), abs(math.sin(alpha) * inner))
    upper = (outer, outer)
    try:
        px = max(0.0, min(1.0, (abs(x) - lower[0]) / (upper[0] - lower[0])))
        py = max(0.0, min(1.0, (abs(y) - lower[1]) / (upper[1] - lower[1])))
        return [math.copysign(px, x), math.copysign(py, y)]
    except ZeroDivisionError:
        return None


def dual_axis_vectors() -> list:
    cases = []
    vals = [-1.0, -0.7, -0.3, -0.05, 0.0, 0.05, 0.3, 0.7, 1.0]
    for inner, outer in [
        (0.0, 1.0),
        (0.1, 1.0),
        (0.3, 0.9),
        (0.5, 0.5),
        (0.0, 0.0),
        (1.0, 1.0),
    ]:
        for x in vals:
            for y in vals:
                cases.append([x, y, inner, outer, dual_axis(x, y, inner, outer)])
    return cases


def merge_vectors() -> list:
    vals = [-1.0, -0.5, -0.25, 0.0, 0.25, 0.5, 1.0]
    out = []
    for op in MergeOperation:
        name = MergeOperation.to_string(op)
        fn = MergeAxisFunctor.actions[op]
        out.append(
            {"operation": name, "cases": [[a, b, fn(a, b)] for a in vals for b in vals]}
        )
    return out


def split_vectors() -> list:
    out = []
    for split in (-1.0, -0.5, 0.0, 0.3, 1.0):
        cases = []
        for v in [-1.0, -0.75, -0.5, -0.1, 0.0, 0.3, 0.5, 1.0]:
            side = "lower" if v < split else "upper"
            if side == "lower":
                half = -util.linear_axis_value_interpolation(v, -1.0, split)
            else:
                half = util.linear_axis_value_interpolation(v, split, 1.0)
            cases.append([v, side, half])
        out.append({"split": split, "cases": cases})
    return out


BEZIERS = {
    # Flat point lists as the profile stores them: handle, knot, handle, ...
    "bz_straight": [(-1.0, -1.0), (-0.6, -0.6), (0.6, 0.6), (1.0, 1.0)],
    "bz_three_knots": [
        (-1.0, -1.0), (-0.7, -1.0), (-0.3, -0.2), (0.0, 0.0), (0.3, 0.2),
        (0.7, 1.0), (1.0, 1.0),
    ],
    "bz_irregular": [
        (-1.0, -1.0), (-0.8, 0.2), (-0.6, -0.5), (-0.3, 0.1), (0.0, 0.4),
        (0.2, -0.4), (0.5, 0.9), (1.0, 0.0),
    ],
    "bz_two_points": [(-1.0, -1.0), (1.0, 1.0)],
    "bz_default": [(-1.0, -1.0), (-0.95, -0.95), (0.95, 0.95), (1.0, 1.0)],
}  # fmt: skip

SYMMETRIC = {
    "sym_pl_even": ("PiecewiseLinear", [(-1.0, -0.8), (-0.3, -0.1), (0.4, 0.5),
                                        (1.0, 0.2)]),  # fmt: skip
    "sym_pl_odd": ("PiecewiseLinear", [(-1.0, -1.0), (0.1, 0.9), (0.6, 0.3)]),
    "sym_cs_even": ("CubicSpline", [(-1.0, -1.0), (-0.4, -0.2), (0.3, 0.6),
                                    (1.0, 1.0)]),  # fmt: skip
    "sym_cs_odd": ("CubicSpline", [(-1.0, -1.0), (-0.4, 0.3), (0.2, 0.4),
                                   (0.6, 0.2), (1.0, 0.9)]),  # fmt: skip
    "sym_bz": ("CubicBezierSpline", BEZIERS["bz_three_knots"]),
    "sym_bz_even": ("CubicBezierSpline", BEZIERS["bz_straight"]),
}


def bezier_vectors() -> list:
    out = []
    for name, flat in BEZIERS.items():
        curve = spline.CubicBezierSpline([list(p) for p in flat])
        xs = sorted(set(GRID + [p[0] for p in flat]))
        out.append(
            {
                "name": name,
                "points": [list(p) for p in flat],
                "cases": [[x, curve(x)] for x in xs],
            }
        )
    return out


def symmetric_vectors() -> list:
    out = []
    cls = {
        "PiecewiseLinear": spline.PiecewiseLinear,
        "CubicSpline": spline.CubicSpline,
        "CubicBezierSpline": spline.CubicBezierSpline,
    }
    for name, (kind, points) in SYMMETRIC.items():
        curve = cls[kind]([list(p) for p in points])
        curve.is_symmetric = True
        out.append(
            {
                "name": name,
                "kind": kind,
                "points": [list(p) for p in points],
                "cases": [[x, curve(x)] for x in GRID],
            }
        )
    return out


def bezier_response_vectors() -> list:
    out = []
    for name in ("bz_three_knots", "bz_irregular"):
        for dz in DEADZONES:
            data = ResponseCurveData()
            data.deadzone = list(dz)
            data.curve = spline.CubicBezierSpline([list(p) for p in BEZIERS[name]])
            out.append(
                {
                    "curve": name,
                    "deadzone": dz,
                    "cases": [[x, response_value(data, x)] for x in GRID],
                }
            )
    return out


def main() -> None:
    doc = {
        "deadzone": [
            {"limits": dz, "cases": [[x, deadzone(x, *dz)] for x in GRID]}
            for dz in DEADZONES
        ],
        "curves": curve_vectors(),
        "response_curve": response_vectors(),
        "sensitivity": sensitivity_vectors(),
        "dual_axis_deadzone": dual_axis_vectors(),
        "merge_axis": merge_vectors(),
        "split_axis": split_vectors(),
        # Added for the Rust port (RUST-BEZIER): the Cubic Bezier Spline and symmetry.
        "bezier_curves": bezier_vectors(),
        "symmetric_curves": symmetric_vectors(),
        "bezier_response_curve": bezier_response_vectors(),
    }
    out = ROOT / "test" / "golden_files" / "axis_math.json"
    # One line per top-level key keeps the file diffable without 28k lines.
    lines = [
        f" {json.dumps(k)}: {json.dumps(v, allow_nan=False)}" for k, v in doc.items()
    ]
    out.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
