# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Crashes and lost work from the 3 Oct review (ACT5, ACT7-9, ACT13-15, DEV13).

- Split Axis split at 1.0: full deflection divided by zero (ACT5).
- A Chain with every sequence removed, an empty macro, and Cycle / Switch /
  Temporary with no mode crashed on each press; they now do nothing
  (ACT7, ACT8, ACT9).
- Calibration: a capture started from 0 instead of the stick's position,
  and a range saved without moving the axis divided by zero on every event;
  such a save is now refused with the reason (DEV13).
- Response Curve: Symmetric was not saved (ACT13); changing the curve type
  threw the points away, it now keeps them (ACT14).
- A profile of another version replaced the open one with an empty profile
  and went into Recent; it now raises, so the open one is put back (ACT15).
"""

from __future__ import annotations

import sys

sys.path.append(".")

import pathlib
from types import SimpleNamespace
from xml.etree import ElementTree

import pytest

from gremlin import error, util
from gremlin.base_classes import Value

# ACT5 ---------------------------------------------------------------------


def test_a_range_of_no_width_does_not_divide_by_zero() -> None:
    assert util.linear_axis_value_interpolation(1.0, 1.0, 1.0) == -1.0
    assert util.linear_axis_value_interpolation(-1.0, -1.0, -1.0) == -1.0
    assert util.linear_axis_value_interpolation(0.5, 0.0, 1.0) == 0.0  # unchanged


@pytest.mark.parametrize("split", [1.0, -1.0])
def test_split_axis_at_the_end_handles_full_deflection(split: float) -> None:
    from action_plugins.split_axis import SplitAxisFunctor

    functor = object.__new__(SplitAxisFunctor)
    functor.data = SimpleNamespace(split_value=split)
    functor._side = None
    seen = []
    functor.functors = {
        "lower": [lambda e, v, p: seen.append(("lower", v.current))],
        "upper": [lambda e, v, p: seen.append(("upper", v.current))],
    }
    for value in (-1.0, 0.0, 1.0):
        functor(None, Value(value), [])
    # (crossing the split also puts the half it leaves at rest: ACT4)
    assert seen and all(-1.0 <= v <= 1.0 for _, v in seen)


# ACT7, ACT8, ACT9 ---------------------------------------------------------------


def test_a_chain_with_no_sequences_does_nothing() -> None:
    from action_plugins.chain import ChainFunctor

    functor = object.__new__(ChainFunctor)
    functor.data = SimpleNamespace(chain_sequences=[], timeout=0.0)
    functor.functors = {}
    functor.current_index = 0
    functor.last_execution = 0.0
    functor(None, Value(True), [])
    functor(None, Value(False), [])


def test_an_empty_macro_does_nothing() -> None:
    from gremlin.macro import Macro, _with_default_pauses

    macro = Macro()
    assert _with_default_pauses(macro.sequence, 0.01) == []
    assert macro.sequence == []


@pytest.mark.parametrize("kind", ["Switch", "Cycle", "Temporary"])
def test_a_mode_change_with_no_mode_does_nothing(kind: str) -> None:
    from action_plugins.change_mode import ChangeModeFunctor, ChangeType

    functor = object.__new__(ChangeModeFunctor)
    functor.data = SimpleNamespace(
        change_type=ChangeType[kind], target_modes=[], _target_modes=[]
    )
    functor._mode_sequence = None
    functor._should_execute = lambda value: True
    functor(None, Value(True), [])
    functor._release_temporary_mode()


def test_cycling_through_no_modes_does_nothing() -> None:
    from gremlin import mode_manager

    # Returns before it touches the manager (a Qt object).
    mode_manager.ModeManager.klass.cycle(
        SimpleNamespace(), mode_manager.ModeSequence([])
    )


# DEV13 ----------------------------------------------------------------------


def test_calibrations_with_no_range_do_not_divide_by_zero() -> None:
    assert util.no_center_calibration(7, 3, 3) == -1.0  # was ZeroDivisionError
    assert util.with_center_calibration(5, 0, 0, 0, 0) == 0.0


@pytest.mark.parametrize(("kind", "low", "high"), [
    ("center", "centerLow", "centerHigh"), ("extrema", "low", "high"),
])
# ACT13, ACT14 -----------------------------------------------------------------


def _points(curve: object) -> list[tuple[float, float]]:
    from action_plugins.response_curve import _curve_points

    return [(round(x, 3), round(y, 3)) for x, y in _curve_points(curve)]


_TYPES = ["PiecewiseLinear", "CubicSpline", "CubicBezierSpline"]


@pytest.mark.parametrize("source", _TYPES)
@pytest.mark.parametrize("target", _TYPES)
def test_changing_the_curve_type_keeps_the_points(source: str, target: str) -> None:
    from action_plugins.response_curve import converted_curve
    from gremlin import spline

    shape = [(-1.0, -1.0), (-0.3, -0.6), (0.4, 0.1), (1.0, 1.0)]
    if source == "CubicBezierSpline":
        flat = [shape[0], (-0.95, -1.0)]
        for x, y in shape[1:-1]:
            flat += [(x - 0.05, y), (x, y), (x + 0.05, y)]
        flat += [(0.95, 1.0), shape[-1]]
        curve = spline.CubicBezierSpline(flat)
    else:
        curve = getattr(spline, source)(shape)
    new = converted_curve(curve, getattr(spline, target))
    assert type(new) is getattr(spline, target)
    assert _points(new) == shape


def test_symmetric_is_saved_and_read_back() -> None:
    from action_plugins.response_curve import ResponseCurveData

    data = ResponseCurveData()
    data.curve.is_symmetric = True
    node = data._to_xml()
    again = ResponseCurveData()
    again._from_xml(node, None)
    assert again.curve.is_symmetric is True


def test_a_curve_saved_before_symmetric_was_saved_reads_as_not_symmetric() -> None:
    from action_plugins.response_curve import ResponseCurveData

    node = ResponseCurveData()._to_xml()
    for prop in list(node.findall("property")):
        if prop.findtext("name") == "symmetric":
            node.remove(prop)
    again = ResponseCurveData()
    again._from_xml(node, None)
    assert again.curve.is_symmetric is False


# ACT15 ----------------------------------------------------------------------


def test_a_profile_of_another_version_raises(tmp_path: pathlib.Path) -> None:
    from gremlin.profile import Profile

    path = tmp_path / "old.xml"
    # 14 and 15 are read (04 S25); 13 is the newest one refused.
    root = ElementTree.Element("profile", version="13")
    ElementTree.ElementTree(root).write(path)
    with pytest.raises(error.ProfileError, match="version"):
        Profile().from_xml(path)
