# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Axis Sensitivity: stick axis 1 reshaped to vJoy 1 axis 1 (spec 05 S151,
S152). With k = Curvature / 100, s = Output range / 100 and
f(t) = (1 - k) t + k t^3 for Curvature 0 to +100: Center gives s f(x); One
end, gentle at Start gives -1 + 2 s f((x + 1) / 2); gentle at End gives
1 - 2 s f((1 - x) / 2). Below 0 the curve is the inverse of the matching
positive one. The expected values are worked out here from that text."""

from __future__ import annotations

import pytest

from .harness import Gremlin

SENSITIVITY_ID = "00000000-0000-0000-0000-000000a7100e"


def _f(t: float, curvature: int) -> float:
    k = abs(curvature) / 100.0
    if curvature >= 0:
        return (1 - k) * t + k * t**3
    # The inverse of the positive curve (f is rising): bisection.
    low, high = -1.0, 1.0
    for _ in range(60):
        mid = (low + high) / 2
        if (1 - k) * mid + k * mid**3 < t:
            low = mid
        else:
            high = mid
    return (low + high) / 2


def _expected(x: float, curvature: int = 0, output: int = 100,
              shape: str = "center", gentle: str = "start") -> float:
    s = output / 100.0
    if shape == "one-end":
        if gentle == "end":
            return 1 - 2 * s * _f((1 - x) / 2, curvature)
        return -1 + 2 * s * _f((x + 1) / 2, curvature)
    return s * _f(x, curvature)


def _changes(curvature: int = 0, output: int = 100, shape: str = "center",
             gentle: str = "start") -> dict:
    return {SENSITIVITY_ID: {
        "curvature": str(curvature), "output-range": str(output),
        "shape": shape, "gentle-end": gentle,
    }}


def _check(gremlin: Gremlin, xs: tuple[float, ...], **kw: object) -> None:
    for x in xs:
        gremlin.axis_in(1, x)
        assert gremlin.axis(1) == pytest.approx(
            _expected(x, **kw), abs=0.01  # type: ignore[arg-type]
        ), (x, kw)


def test_defaults_leave_the_axis_unchanged(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_axis_sensitivity.xml")

    _check(gremlin, (-1.0, -0.5, 0.3, 0.8, 1.0))


def test_positive_curvature_is_gentler_near_the_center(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_axis_sensitivity.xml", changes=_changes(curvature=50))

    gremlin.axis_in(1, 0.5)
    assert gremlin.axis(1) == pytest.approx(0.3125, abs=0.01)  # 0.5*0.5 + 0.5*0.125
    _check(gremlin, (-1.0, -0.5, 0.0, 0.25, 1.0), curvature=50)


def test_negative_curvature_is_quicker_and_odd_symmetric(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_axis_sensitivity.xml", changes=_changes(curvature=-50))

    # The inverse of the +50 curve: 0.3125 on the stick gives 0.5.
    gremlin.axis_in(1, 0.3125)
    assert gremlin.axis(1) == pytest.approx(0.5, abs=0.01)
    gremlin.axis_in(1, -0.3125)
    assert gremlin.axis(1) == pytest.approx(-0.5, abs=0.01)
    _check(gremlin, (-1.0, -0.6, 0.1, 0.6, 1.0), curvature=-50)


def test_output_range_is_what_full_deflection_gives(gremlin: Gremlin) -> None:
    gremlin.load("avjoy_axis_sensitivity.xml", changes=_changes(output=50))

    gremlin.axis_in(1, 1.0)
    assert gremlin.axis(1) == pytest.approx(0.5, abs=0.01)
    gremlin.axis_in(1, -1.0)
    assert gremlin.axis(1) == pytest.approx(-0.5, abs=0.01)
    _check(gremlin, (0.5, -0.25), output=50)


def test_one_end_gentle_at_start(gremlin: Gremlin) -> None:
    gremlin.load(
        "avjoy_axis_sensitivity.xml",
        changes=_changes(curvature=50, shape="one-end", gentle="start"),
    )

    # x = 0 is t = 0.5, f = 0.3125: -1 + 2 * 0.3125.
    gremlin.axis_in(1, 0.0)
    assert gremlin.axis(1) == pytest.approx(-0.375, abs=0.01)
    _check(gremlin, (-1.0, -0.5, 0.5, 1.0), curvature=50, shape="one-end")


def test_one_end_gentle_at_end(gremlin: Gremlin) -> None:
    gremlin.load(
        "avjoy_axis_sensitivity.xml",
        changes=_changes(curvature=50, shape="one-end", gentle="end"),
    )

    gremlin.axis_in(1, 0.0)
    assert gremlin.axis(1) == pytest.approx(0.375, abs=0.01)
    _check(gremlin, (-1.0, -0.5, 0.5, 1.0), curvature=50, shape="one-end", gentle="end")


def test_out_of_range_values_are_set_to_the_nearest_end(gremlin: Gremlin) -> None:
    # Curvature 500 reads as 100 (a cube), Output range 5 as 10 (S151).
    gremlin.load("avjoy_axis_sensitivity.xml", changes=_changes(curvature=500))
    gremlin.axis_in(1, 0.5)
    assert gremlin.axis(1) == pytest.approx(0.125, abs=0.01)

    gremlin.load("avjoy_axis_sensitivity.xml", changes=_changes(output=5))
    gremlin.axis_in(1, 1.0)
    assert gremlin.axis(1) == pytest.approx(0.1, abs=0.01)
