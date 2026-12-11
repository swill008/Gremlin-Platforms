# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Response Curve: stick axis 1 through a deadzone, then a curve, to vJoy 1
axis 1 (spec 05 section 8: "applies deadzone then curve to the value").

The expected values are worked out from the spec's description of the
deadzone (the stick range between the center limits gives 0, the rest is
stretched to the full range, each half on its own) and of the curves
(Piecewise Linear joins the control points; a Cubic Spline passes through
them, S112), not read off the program."""

from __future__ import annotations

import pytest

from .harness import Gremlin

LINEAR_ID = "00000000-0000-0000-0000-000000a71005"
SPLINE_ID = "00000000-0000-0000-0000-000000a7100b"


def _out(gremlin: Gremlin, value: float) -> float:
    gremlin.axis_in(1, value)
    return gremlin.axis(1)


def test_piecewise_linear_points_on_the_curve(gremlin: Gremlin) -> None:
    # Points (-1,-1) (0,0) (0.5,0.25) (1,1), joined by straight lines.
    gremlin.load("avjoy_curve.xml")

    expected = {
        -1.0: -1.0,
        -0.5: -0.5,  # on the first segment
        0.25: 0.125,  # halfway to the 0.5 point
        0.5: 0.25,  # a control point
        0.75: 0.625,  # halfway on the last segment
        1.0: 1.0,
    }
    for stick, result in expected.items():
        assert _out(gremlin, stick) == pytest.approx(result, abs=0.01), stick


def test_a_cubic_spline_passes_through_its_control_points(gremlin: Gremlin) -> None:
    # Points (-1,-1) (0,0) (0.5,0.3) (1,1) (05 S112).
    gremlin.load(
        "avjoy_curve_spline.xml", changes={SPLINE_ID: {"curve-type": "CubicSpline"}}
    )

    for stick, result in {-1.0: -1.0, 0.5: 0.3, 1.0: 1.0}.items():
        assert _out(gremlin, stick) == pytest.approx(result, abs=0.01), stick
    # Between the points the curve stays between its neighbours.
    assert 0.3 < _out(gremlin, 0.75) < 1.0


def test_inverted_curve(gremlin: Gremlin) -> None:
    # Points (-1,1) and (1,-1): the output is the stick reversed.
    gremlin.load("avjoy_curve_invert.xml")

    for stick in (-1.0, -0.4, 0.3, 0.8, 1.0):
        assert _out(gremlin, stick) == pytest.approx(-stick, abs=0.01), stick


def test_linear_curve_without_deadzone_passes_the_value_on(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_curve_linear.xml")

    for stick in (-1.0, -0.6, 0.2, 0.7, 1.0):
        assert _out(gremlin, stick) == pytest.approx(stick, abs=0.01), stick


def test_center_deadzone_and_outer_deadzone(gremlin: Gremlin) -> None:
    # Center deadzone -0.1..0.1, outer ends at -0.9 and 0.9, a linear curve.
    gremlin.load(
        "avjoy_curve_linear.xml",
        changes={LINEAR_ID: {
            "low": "-0.9", "center-low": "-0.1", "center-high": "0.1", "high": "0.9",
        }},
    )

    # Inside the center deadzone: 0.
    assert _out(gremlin, 0.05) == pytest.approx(0.0, abs=0.01)
    assert _out(gremlin, -0.05) == pytest.approx(0.0, abs=0.01)
    # Between the limits: stretched, each half over its own width of 0.8.
    assert _out(gremlin, 0.55) == pytest.approx(0.5625, abs=0.01)
    assert _out(gremlin, -0.55) == pytest.approx(-0.5625, abs=0.01)
    # Past the outer limits: full deflection.
    assert _out(gremlin, 0.95) == pytest.approx(1.0, abs=0.01)
    assert _out(gremlin, -0.95) == pytest.approx(-1.0, abs=0.01)


def test_the_two_halves_of_the_deadzone_are_independent(gremlin: Gremlin) -> None:
    # Only the upper half has a center deadzone (0.2).
    gremlin.load(
        "avjoy_curve_linear.xml", changes={LINEAR_ID: {"center-high": "0.2"}}
    )

    assert _out(gremlin, 0.1) == pytest.approx(0.0, abs=0.01)
    assert _out(gremlin, 0.6) == pytest.approx(0.5, abs=0.01)  # (0.6-0.2)/0.8
    assert _out(gremlin, -0.1) == pytest.approx(-0.1, abs=0.01)
