# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Dual Axis Deadzone: stick axes 1 (X) and 2 (Y) read together, a round
inner and a square outer deadzone, X sent to vJoy 1 axis 1 and Y to axis 2
(spec 05 section 8: "inner circle/outer square, sends X to first list, Y to
second"). Inner 0.2, outer 0.9; the binding is on axis 1, so each check
moves Y first and then X, which runs the action.

With the stick at angle a, the inner limit on each axis is |cos a| * inner
(|sin a| * inner on Y); an axis gives (|v| - limit) / (outer - limit)
clamped to 0..1, with the stick's sign."""

from __future__ import annotations

import math

import pytest

from .harness import Gremlin

INNER, OUTER = 0.2, 0.9


def _expected(x: float, y: float) -> tuple[float, float]:
    a = math.atan2(y, x)
    lx, ly = abs(math.cos(a) * INNER), abs(math.sin(a) * INNER)

    def part(v: float, lo: float) -> float:
        return math.copysign(max(0.0, min(1.0, (abs(v) - lo) / (OUTER - lo))), v)

    return part(x, lx), part(y, ly)


def _move(gremlin: Gremlin, x: float, y: float) -> tuple[float, float]:
    gremlin.axis_in(2, y)
    gremlin.axis_in(1, x)
    return gremlin.axis(1), gremlin.axis(2)


def test_inside_the_inner_circle_gives_zero(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_dual_axis_deadzone.xml")

    out = _move(gremlin, 0.1, 0.1)  # distance 0.141, inside the 0.2 circle

    assert out == (pytest.approx(0.0, abs=0.01), pytest.approx(0.0, abs=0.01))


def test_values_between_the_deadzones_are_stretched(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_dual_axis_deadzone.xml")

    for x, y in ((0.5, 0.0), (0.5, 0.5), (-0.5, 0.3), (0.3, -0.7)):
        out = _move(gremlin, x, y)
        want = _expected(x, y)
        assert out == (
            pytest.approx(want[0], abs=0.01), pytest.approx(want[1], abs=0.01)
        ), (x, y)


def test_the_outer_deadzone_is_square(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_dual_axis_deadzone.xml")

    # Each axis reaches full deflection at 0.9 on its own, whatever the other does.
    out = _move(gremlin, 0.95, 0.3)
    assert out[0] == pytest.approx(1.0, abs=0.01)
    assert out[1] == pytest.approx(_expected(0.95, 0.3)[1], abs=0.01)
    out = _move(gremlin, -1.0, -1.0)
    assert out == (pytest.approx(-1.0, abs=0.01), pytest.approx(-1.0, abs=0.01))
